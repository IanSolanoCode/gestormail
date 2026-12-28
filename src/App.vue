<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import type {
  Carpeta,
  Correo,
  Cuenta,
  EstadoCarpeta,
  PaginaCorreos,
  Vista,
} from "./types";
import { nombreAmigableCarpeta } from "./utils/carpetas";
import SidebarCuentas from "./components/SidebarCuentas.vue";
import ListaCorreos from "./components/ListaCorreos.vue";
import VisorCorreo from "./components/VisorCorreo.vue";
import VistaContactos from "./components/VistaContactos.vue";
import VistaGrupos from "./components/VistaGrupos.vue";
import VistaPlantillas from "./components/VistaPlantillas.vue";
import VistaRedactar from "./components/VistaRedactar.vue";
import VistaCuentas from "./components/VistaCuentas.vue";
import VistaAjustes from "./components/VistaAjustes.vue";

// Cuentas reales conectadas, cargadas desde SQLite con listar_cuentas.
// App.vue es la única fuente de verdad y las pasa por props a las vistas.
const cuentas = ref<Cuenta[]>([]);

// Cuenta activa para la bandeja: por ahora, la primera cuenta conectada.
const cuentaActiva = computed(() => cuentas.value[0] ?? null);

// Carpetas reales de Gmail de la cuenta activa y sus contadores STATUS.
const carpetas = ref<Carpeta[]>([]);
const estadosCarpetas = ref<Record<string, EstadoCarpeta>>({});
const errorCarpetas = ref("");

// Carpeta activa: ruta IMAP original (por defecto INBOX).
const carpetaActiva = ref("INBOX");

// Lista reactiva con los correos reales de la carpeta activa.
const correos = ref<Correo[]>([]);
const totalCorreos = ref(0);
const hayMas = ref(false);
const cargandoCorreos = ref(false);
const cargandoMas = ref(false);
const errorCorreos = ref("");
const errorCargarMas = ref("");

// Secuencia para descartar respuestas atrasadas de listar_correos.
let secuenciaCorreos = 0;
let secuenciaCuentas = 0;
let secuenciaCarpetas = 0;
let secuenciaEstados = 0;
let cuentaIdAnterior: number | null = null;

// Correo seleccionado actualmente; se pasa como prop a ListaCorreos y VisorCorreo.
const correoSeleccionado = ref<Correo | null>(null);

// Modo de la vista de correos: "lista" (bandeja a todo el ancho) o "leyendo".
const modoCorreos = ref<"lista" | "leyendo">("lista");

// Referencia a ListaCorreos para guardar/restaurar su scroll al ocultarla.
const listaRef = ref<{
  guardarScroll: () => void;
  restaurarScroll: () => void;
} | null>(null);

// Ajustes de privacidad/comportamiento (por defecto true si no existen).
const cargarImagenesRemotas = ref(true);
const marcarLeidoAlAbrir = ref(true);

// Aviso discreto para errores de acciones optimistas.
const avisoError = ref("");
let temporizadorAviso: number | undefined;

// Vista principal activa: "correos" u otra vista de la app.
const vistaActual = ref<Vista>("correos");

// Contador de recarga por vista: se incrementa al pulsar su opción en la barra
// lateral (también si ya estaba activa) y cada vista lo observa con watch.
const versionesRecarga = ref<Record<Vista, number>>({
  correos: 0,
  contactos: 0,
  grupos: 0,
  plantillas: 0,
  redactar: 0,
  cuentas: 0,
  ajustes: 0,
});

// Nombre amigable (en español) de la carpeta activa para el encabezado de la lista.
const nombreCarpetaActiva = computed(() => {
  const encontrada = carpetas.value.find(
    (carpeta) => carpeta.rutaImap === carpetaActiva.value,
  );
  if (encontrada) {
    return nombreAmigableCarpeta(encontrada);
  }
  return carpetaActiva.value === "INBOX"
    ? "Bandeja de entrada"
    : carpetaActiva.value;
});

// Lee un ajuste booleano de SQLite; si no existe o falla usa el valor por defecto.
async function cargarAjusteBooleano(clave: string, porDefecto: boolean): Promise<boolean> {
  try {
    const valor = await invoke<string | null>("obtener_ajuste", { clave });
    if (valor === "true") return true;
    if (valor === "false") return false;
    return porDefecto;
  } catch (e) {
    console.error(`No se pudo cargar el ajuste ${clave}:`, e);
    return porDefecto;
  }
}

// Carga ambos ajustes al montar.
async function cargarAjustes() {
  const [imagenes, marcarAlAbrir] = await Promise.all([
    cargarAjusteBooleano("cargar_imagenes_remotas", true),
    cargarAjusteBooleano("marcar_leido_al_abrir", true),
  ]);
  cargarImagenesRemotas.value = imagenes;
  marcarLeidoAlAbrir.value = marcarAlAbrir;
}

// Emits: VistaAjustes avisa cuando guardó un nuevo valor de cada interruptor.
function actualizarAjusteImagenes(valor: boolean) {
  cargarImagenesRemotas.value = valor;
}

function actualizarAjusteMarcarLeido(valor: boolean) {
  marcarLeidoAlAbrir.value = valor;
}

// Muestra un aviso de error discreto durante unos segundos.
function mostrarAvisoError(mensaje: string) {
  avisoError.value = mensaje;
  if (temporizadorAviso !== undefined) {
    window.clearTimeout(temporizadorAviso);
  }
  temporizadorAviso = window.setTimeout(() => {
    avisoError.value = "";
  }, 5000);
}

// --- Interfaz optimista para \Seen y \Flagged ---

function aplicarCambioEnCorreo(
  cuentaId: number,
  rutaImap: string,
  uid: number,
  cambios: Partial<Pick<Correo, "leido" | "favorito">>,
) {
  if (cuentaActiva.value?.id !== cuentaId || carpetaActiva.value !== rutaImap) {
    return;
  }
  correos.value = correos.value.map((correo) =>
    correo.uid === uid ? { ...correo, ...cambios } : correo,
  );
  if (correoSeleccionado.value?.uid === uid) {
    correoSeleccionado.value = { ...correoSeleccionado.value, ...cambios };
  }
}

// Revierte solo el campo intentado si sigue con el valor optimista, y siempre
// identificando el correo por cuenta + carpeta + uid.
function revertirCampoEnCorreo(
  cuentaId: number,
  rutaImap: string,
  uid: number,
  campo: "leido" | "favorito",
  valorIntentado: boolean,
  valorAnterior: boolean,
) {
  if (cuentaActiva.value?.id !== cuentaId || carpetaActiva.value !== rutaImap) {
    return;
  }
  const revertir = (correo: Correo): Correo =>
    correo.uid === uid && correo[campo] === valorIntentado
      ? { ...correo, [campo]: valorAnterior }
      : correo;
  correos.value = correos.value.map(revertir);
  if (
    correoSeleccionado.value?.uid === uid &&
    correoSeleccionado.value[campo] === valorIntentado
  ) {
    correoSeleccionado.value = {
      ...correoSeleccionado.value,
      [campo]: valorAnterior,
    };
  }
}

// Ajusta el contador de no leídos de una carpeta (delta -1 o +1), sin bajar de 0.
function ajustarNoLeidos(cuentaId: number, rutaImap: string, delta: number) {
  if (cuentaActiva.value?.id !== cuentaId) {
    return;
  }
  const actual = estadosCarpetas.value[rutaImap];
  if (!actual) {
    return;
  }
  estadosCarpetas.value = {
    ...estadosCarpetas.value,
    [rutaImap]: {
      ...actual,
      noLeidos: Math.max(0, actual.noLeidos + delta),
    },
  };
}

// Cambia leído/no leído con interfaz optimista y revierte si Rust falla.
async function cambiarLeidoCorreo(
  cuentaId: number,
  rutaImap: string,
  uid: number,
  nuevoLeido: boolean,
  correoReferencia: Correo,
) {
  const anterior = correoReferencia.leido;
  if (anterior === nuevoLeido) {
    return;
  }

  aplicarCambioEnCorreo(cuentaId, rutaImap, uid, { leido: nuevoLeido });
  ajustarNoLeidos(cuentaId, rutaImap, nuevoLeido ? -1 : 1);

  try {
    await invoke("marcar_leido", {
      cuentaId,
      rutaImap,
      uid,
      leido: nuevoLeido,
    });
  } catch (e) {
    revertirCampoEnCorreo(
      cuentaId,
      rutaImap,
      uid,
      "leido",
      nuevoLeido,
      anterior,
    );
    ajustarNoLeidos(cuentaId, rutaImap, nuevoLeido ? 1 : -1);
    mostrarAvisoError(`No se pudo actualizar el correo: ${String(e)}`);
  }
}

// Alterna favorito con interfaz optimista; tras éxito refresca contadores.
async function alternarFavoritoCorreo(correo: Correo) {
  const cuentaId = cuentaActiva.value?.id;
  if (cuentaId === undefined) {
    return;
  }
  const rutaImap = carpetaActiva.value;
  const uid = correo.uid;
  const anterior = correo.favorito;
  const nuevo = !anterior;

  aplicarCambioEnCorreo(cuentaId, rutaImap, uid, { favorito: nuevo });

  try {
    await invoke("marcar_favorito", {
      cuentaId,
      rutaImap,
      uid,
      favorito: nuevo,
    });
    // Refresca en segundo plano los contadores (incluye Destacados).
    void cargarEstadosCarpetas();
  } catch (e) {
    revertirCampoEnCorreo(
      cuentaId,
      rutaImap,
      uid,
      "favorito",
      nuevo,
      anterior,
    );
    mostrarAvisoError(`No se pudo actualizar el correo: ${String(e)}`);
  }
}

// Emits: VisorCorreo alterna favorito del correo abierto.
function alternarFavoritoSeleccionado() {
  if (correoSeleccionado.value) {
    void alternarFavoritoCorreo(correoSeleccionado.value);
  }
}

// Emits: VisorCorreo pide marcar como no leído y volver a la lista.
function marcarSeleccionadoComoNoLeido() {
  const correo = correoSeleccionado.value;
  const cuentaId = cuentaActiva.value?.id;
  if (!correo || cuentaId === undefined) {
    return;
  }
  void cambiarLeidoCorreo(
    cuentaId,
    carpetaActiva.value,
    correo.uid,
    false,
    correo,
  );
  volverALista();
}

// Emits: VisorCorreo avisa de que ya marcó el correo como leído en Gmail.
function correoMarcadoLeido(info: {
  cuentaId: number;
  rutaImap: string;
  uid: number;
}) {
  const { cuentaId, rutaImap, uid } = info;
  const mismaCarpeta =
    cuentaActiva.value?.id === cuentaId && carpetaActiva.value === rutaImap;

  if (mismaCarpeta) {
    const actual = correos.value.find((correo) => correo.uid === uid);
    if (actual && !actual.leido) {
      aplicarCambioEnCorreo(cuentaId, rutaImap, uid, { leido: true });
      ajustarNoLeidos(cuentaId, rutaImap, -1);
    } else if (!actual) {
      ajustarNoLeidos(cuentaId, rutaImap, -1);
    }
  } else {
    // El usuario pudo cambiar de carpeta mientras se marcaba: solo contador.
    ajustarNoLeidos(cuentaId, rutaImap, -1);
  }
}

// Carga las cuentas conectadas desde Rust (listar_cuentas).
// Se llama al montar y cuando VistaCuentas avisa de un alta o baja.
async function cargarCuentas() {
  const solicitud = ++secuenciaCuentas;
  try {
    const lista = await invoke<Cuenta[]>("listar_cuentas");
    if (solicitud !== secuenciaCuentas) {
      return;
    }
    cuentas.value = lista;
  } catch (e) {
    if (solicitud === secuenciaCuentas) {
      console.error("No se pudieron cargar las cuentas:", e);
    }
  }
}

// Carga las carpetas reales de la cuenta activa y luego sus contadores.
async function cargarCarpetas() {
  const cuenta = cuentaActiva.value;
  if (!cuenta) {
    carpetas.value = [];
    estadosCarpetas.value = {};
    errorCarpetas.value = "";
    return;
  }

  const solicitud = ++secuenciaCarpetas;
  errorCarpetas.value = "";

  try {
    const lista = await invoke<Carpeta[]>("listar_carpetas", {
      cuentaId: cuenta.id,
    });
    if (solicitud !== secuenciaCarpetas || cuentaActiva.value?.id !== cuenta.id) {
      return;
    }
    carpetas.value = lista;
    await cargarEstadosCarpetas(lista.map((carpeta) => carpeta.rutaImap));
  } catch (e) {
    if (solicitud !== secuenciaCarpetas || cuentaActiva.value?.id !== cuenta.id) {
      return;
    }
    // Si falla la carga se avisa en la barra lateral (que deja Bandeja de entrada visible).
    carpetas.value = [];
    estadosCarpetas.value = {};
    errorCarpetas.value = String(e);
  }
}

// Pide total y no leídos de las carpetas con estado_carpetas (STATUS).
async function cargarEstadosCarpetas(rutas?: string[]) {
  const id = cuentaActiva.value?.id ?? null;
  if (id === null) {
    estadosCarpetas.value = {};
    return;
  }

  const listaRutas = rutas ?? carpetas.value.map((carpeta) => carpeta.rutaImap);
  if (listaRutas.length === 0) {
    estadosCarpetas.value = {};
    return;
  }

  const solicitud = ++secuenciaEstados;
  try {
    const estados = await invoke<EstadoCarpeta[]>("estado_carpetas", {
      cuentaId: id,
      rutas: listaRutas,
    });

    // Ignoramos si la cuenta cambió o llegó una recarga posterior.
    if (solicitud !== secuenciaEstados || cuentaActiva.value?.id !== id) {
      return;
    }

    const mapa: Record<string, EstadoCarpeta> = {};
    for (const estado of estados) {
      mapa[estado.rutaImap] = estado;
    }
    estadosCarpetas.value = mapa;
  } catch (e) {
    if (solicitud !== secuenciaEstados || cuentaActiva.value?.id !== id) {
      return;
    }
    errorCarpetas.value = String(e);
  }
}

// Pide la primera página (50 correos) de la carpeta activa y reinicia totales.
async function cargarCorreos() {
  const id = cuentaActiva.value?.id ?? null;
  const ruta = carpetaActiva.value;
  const solicitud = ++secuenciaCorreos;

  errorCorreos.value = "";
  errorCargarMas.value = "";

  if (id === null) {
    correos.value = [];
    totalCorreos.value = 0;
    hayMas.value = false;
    cargandoCorreos.value = false;
    cargandoMas.value = false;
    return;
  }

  cargandoCorreos.value = true;
  cargandoMas.value = false;

  try {
    const pagina = await invoke<PaginaCorreos>("listar_correos", {
      cuentaId: id,
      rutaImap: ruta,
      desplazamiento: 0,
      limite: 50,
    });

    // Respuesta atrasada: cambió la cuenta, la carpeta o hubo otra recarga.
    if (
      solicitud !== secuenciaCorreos ||
      cuentaActiva.value?.id !== id ||
      carpetaActiva.value !== ruta
    ) {
      return;
    }

    correos.value = pagina.correos;
    totalCorreos.value = pagina.total;
    hayMas.value = pagina.hayMas;

    // Si el correo seleccionado ya no está en la lista, quitamos la selección.
    if (
      correoSeleccionado.value &&
      !pagina.correos.some((c) => c.uid === correoSeleccionado.value?.uid)
    ) {
      correoSeleccionado.value = null;
    }
  } catch (e) {
    if (
      solicitud !== secuenciaCorreos ||
      cuentaActiva.value?.id !== id ||
      carpetaActiva.value !== ruta
    ) {
      return;
    }
    correos.value = [];
    totalCorreos.value = 0;
    hayMas.value = false;
    errorCorreos.value = String(e);
  } finally {
    if (solicitud === secuenciaCorreos) {
      cargandoCorreos.value = false;
    }
  }
}

// Pide el siguiente bloque de 50 correos y lo añade sin duplicar UIDs.
async function cargarMasCorreos() {
  const id = cuentaActiva.value?.id ?? null;
  const ruta = carpetaActiva.value;
  if (
    id === null ||
    cargandoMas.value ||
    cargandoCorreos.value ||
    !hayMas.value
  ) {
    return;
  }

  const solicitud = secuenciaCorreos;
  const desplazamiento = correos.value.length;
  cargandoMas.value = true;
  errorCargarMas.value = "";

  try {
    const pagina = await invoke<PaginaCorreos>("listar_correos", {
      cuentaId: id,
      rutaImap: ruta,
      desplazamiento,
      limite: 50,
    });

    if (
      solicitud !== secuenciaCorreos ||
      cuentaActiva.value?.id !== id ||
      carpetaActiva.value !== ruta
    ) {
      return;
    }

    const existentes = new Set(correos.value.map((correo) => correo.uid));
    const nuevos = pagina.correos.filter(
      (correo) => !existentes.has(correo.uid),
    );
    correos.value = [...correos.value, ...nuevos];
    totalCorreos.value = pagina.total;
    hayMas.value = pagina.hayMas;
  } catch (e) {
    if (
      solicitud !== secuenciaCorreos ||
      cuentaActiva.value?.id !== id ||
      carpetaActiva.value !== ruta
    ) {
      return;
    }
    errorCargarMas.value = String(e);
  } finally {
    if (solicitud === secuenciaCorreos) {
      cargandoMas.value = false;
    }
  }
}

// Botón Actualizar: recarga desde el principio y refresca los contadores.
async function actualizarBandeja() {
  errorCarpetas.value = "";
  await cargarCorreos();
  if (carpetas.value.length > 0) {
    await cargarEstadosCarpetas();
  } else {
    await cargarCarpetas();
  }
}

// Emits: SidebarCuentas avisa con la ruta real de la carpeta elegida.
function seleccionarCarpeta(rutaImap: string) {
  // Pulsar la carpeta ya activa equivale a "Actualizar" y vuelve a la lista.
  if (vistaActual.value === "correos" && carpetaActiva.value === rutaImap) {
    modoCorreos.value = "lista";
    correoSeleccionado.value = null;
    void actualizarBandeja();
    return;
  }

  const cambiaCarpeta = carpetaActiva.value !== rutaImap;
  const entraEnCorreos = vistaActual.value !== "correos";
  if (cambiaCarpeta) {
    carpetaActiva.value = rutaImap;
  }
  if (entraEnCorreos) {
    vistaActual.value = "correos";
  }
  if (cambiaCarpeta || entraEnCorreos) {
    // El watch recarga la lista; aquí refrescamos también los contadores.
    void cargarEstadosCarpetas();
  }
}

// Al cambiar la cuenta, la carpeta activa o la vista: volver siempre a "lista"
// sin selección. Si cambia la cuenta se recargan carpetas y contadores; si la
// vista es "correos", se recarga la página de la carpeta activa.
watch(
  [
    () => cuentaActiva.value?.id ?? null,
    () => carpetaActiva.value,
    () => vistaActual.value,
  ],
  ([id, , vista]) => {
    const cambioCuenta = id !== cuentaIdAnterior;
    cuentaIdAnterior = id;

    if (cambioCuenta) {
      cargarCarpetas();
      if (carpetaActiva.value !== "INBOX") {
        carpetaActiva.value = "INBOX";
        return;
      }
    }

    modoCorreos.value = "lista";
    correoSeleccionado.value = null;
    if (vista === "correos") {
      cargarCorreos();
    }
  },
  { immediate: true },
);

// Emits: ListaCorreos avisa con "seleccionar" al hacer clic en una fila.
// Guardamos el scroll de la lista y pasamos a modo "leyendo".
function seleccionarCorreo(correo: Correo) {
  listaRef.value?.guardarScroll();
  correoSeleccionado.value = correo;
  modoCorreos.value = "leyendo";
}

// Vuelve a la lista sin recargar y restaura su posición de scroll.
function volverALista() {
  modoCorreos.value = "lista";
  nextTick(() => {
    listaRef.value?.restaurarScroll();
  });
}

// La tecla Esc también vuelve a la lista cuando se está leyendo un correo.
function manejarTeclaGlobal(evento: KeyboardEvent) {
  if (
    evento.key === "Escape" &&
    vistaActual.value === "correos" &&
    modoCorreos.value === "leyendo"
  ) {
    volverALista();
  }
}

// onMounted: se ejecuta cuando el componente ya está montado.
onMounted(() => {
  cargarCuentas();
  cargarAjustes();
  window.addEventListener("keydown", manejarTeclaGlobal);
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", manejarTeclaGlobal);
  if (temporizadorAviso !== undefined) {
    window.clearTimeout(temporizadorAviso);
  }
});

// Emits: SidebarCuentas avisa con "cambiarVista" al pulsar una carpeta u opción.
function cambiarVista(vista: Vista) {
  vistaActual.value = vista;
  // Siempre incrementa: si ya era la vista activa, fuerza su recarga.
  versionesRecarga.value[vista] += 1;
}
</script>

<template>
  <!-- Diseño de dos columnas: barra lateral fija y área principal.
       En correos, el área principal muestra la lista o el visor (nunca ambos). -->
  <main class="app">
    <!-- Props hacia abajo: vista actual.
         Emits hacia arriba: @cambiar-vista actualiza la vista principal -->
    <SidebarCuentas
      :vista-actual="vistaActual"
      :carpetas="carpetas"
      :estados-carpetas="estadosCarpetas"
      :carpeta-activa="carpetaActiva"
      :error-carpetas="errorCarpetas"
      @cambiar-vista="cambiarVista"
      @seleccionar-carpeta="seleccionarCarpeta"
    />

    <template v-if="vistaActual === 'correos'">
      <!-- La lista se mantiene montada y oculta con v-show mientras se lee,
           para no recargarla ni perder su estado; el scroll se guarda/restaura. -->
      <ListaCorreos
        v-show="modoCorreos === 'lista'"
        ref="listaRef"
        :nombre-carpeta="nombreCarpetaActiva"
        :correos="correos"
        :total="totalCorreos"
        :hay-mas="hayMas"
        :correo-seleccionado-uid="correoSeleccionado?.uid ?? null"
        :cargando="cargandoCorreos"
        :cargando-mas="cargandoMas"
        :error="errorCorreos"
        :error-cargar-mas="errorCargarMas"
        :hay-cuenta="cuentaActiva !== null"
        @seleccionar="seleccionarCorreo"
        @actualizar="actualizarBandeja"
        @cargar-mas="cargarMasCorreos"
        @alternar-favorito="alternarFavoritoCorreo"
      />

      <!-- Modo "leyendo": el visor ocupa todo el ancho disponible -->
      <VisorCorreo
        v-if="modoCorreos === 'leyendo'"
        :correo="correoSeleccionado"
        :cuenta-id="cuentaActiva?.id ?? null"
        :ruta-imap="carpetaActiva"
        :cargar-imagenes-remotas="cargarImagenesRemotas"
        :marcar-leido-al-abrir="marcarLeidoAlAbrir"
        @volver="volverALista"
        @alternar-favorito="alternarFavoritoSeleccionado"
        @marcar-no-leido="marcarSeleccionadoComoNoLeido"
        @correo-leido="correoMarcadoLeido"
      />
    </template>

    <!-- Vista de contactos: ocupa la columna central y la derecha -->
    <VistaContactos
      v-else-if="vistaActual === 'contactos'"
      :version-recarga="versionesRecarga.contactos"
    />

    <!-- Vista de grupos: también ocupa las columnas central y derecha -->
    <VistaGrupos
      v-else-if="vistaActual === 'grupos'"
      :version-recarga="versionesRecarga.grupos"
    />

    <!-- Vista de plantillas: ocupa las columnas central y derecha -->
    <VistaPlantillas
      v-else-if="vistaActual === 'plantillas'"
      :version-recarga="versionesRecarga.plantillas"
    />

    <!-- Vista de cuentas: recibe las cuentas y avisa para recargarlas -->
    <VistaCuentas
      v-else-if="vistaActual === 'cuentas'"
      :cuentas="cuentas"
      :version-recarga="versionesRecarga.cuentas"
      @cuentas-cambiadas="cargarCuentas"
    />

    <!-- Vista de ajustes: recibe el ajuste de imágenes remotas y avisa al cambiarlo -->
    <VistaAjustes
      v-else-if="vistaActual === 'ajustes'"
      :cargar-imagenes-remotas="cargarImagenesRemotas"
      :marcar-leido-al-abrir="marcarLeidoAlAbrir"
      :version-recarga="versionesRecarga.ajustes"
      @actualizar="actualizarAjusteImagenes"
      @actualizar-marcar-leido="actualizarAjusteMarcarLeido"
    />

    <!-- Vista de redactar: se mantiene viva con KeepAlive para que un envío
         en curso continúe y muestre su resultado al volver a esta vista -->
    <KeepAlive>
      <VistaRedactar
        v-if="vistaActual === 'redactar'"
        :cuentas="cuentas"
        :version-recarga="versionesRecarga.redactar"
        @recargar-cuentas="cargarCuentas"
      />
    </KeepAlive>

    <!-- Aviso discreto de error para acciones optimistas revertidas -->
    <p v-if="avisoError" class="aviso-error" role="status">
      {{ avisoError }}
    </p>
  </main>
</template>

<style scoped>
.app {
  display: grid;
  grid-template-columns: 220px 1fr;
  height: 100vh;
  text-align: left;
}

.aviso-error {
  position: fixed;
  right: 1rem;
  bottom: 1rem;
  z-index: 20;
  max-width: 420px;
  margin: 0;
  padding: 0.6rem 0.85rem;
  border: 1px solid #d33a3a;
  border-radius: 6px;
  color: #ffffff;
  background-color: #b3261e;
  font-size: 0.85rem;
  box-shadow: 0 2px 8px rgba(0, 0, 0, 0.25);
}
</style>

<style>
:root {
  font-family: Inter, Avenir, Helvetica, Arial, sans-serif;
  font-size: 16px;
  line-height: 1.5;
  color: #0f0f0f;
  background-color: #f6f6f6;
  -webkit-font-smoothing: antialiased;
  -moz-osx-font-smoothing: grayscale;
}

* {
  box-sizing: border-box;
}

body {
  margin: 0;
}

@media (prefers-color-scheme: dark) {
  :root {
    color: #f6f6f6;
    background-color: #2f2f2f;
  }

  .sidebar {
    border-color: #4a4a4a !important;
  }

  .correo,
  .separador,
  .contacto {
    border-color: #4a4a4a !important;
  }

  .formulario input {
    border-color: #5a5a5a !important;
  }
}
</style>
