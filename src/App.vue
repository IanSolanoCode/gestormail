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

// Ajuste de privacidad: cargar imágenes remotas (por defecto true si no existe).
const cargarImagenesRemotas = ref(true);

// Vista principal activa: "correos" u otra vista de la app.
const vistaActual = ref<Vista>("correos");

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

// Carga el ajuste desde SQLite al montar; si no existe, queda true.
async function cargarAjusteImagenesRemotas() {
  try {
    const valor = await invoke<string | null>("obtener_ajuste", {
      clave: "cargar_imagenes_remotas",
    });
    if (valor === "true" || valor === "false") {
      cargarImagenesRemotas.value = valor === "true";
    } else {
      cargarImagenesRemotas.value = true;
    }
  } catch (e) {
    console.error("No se pudo cargar el ajuste de imágenes remotas:", e);
  }
}

// Emits: VistaAjustes avisa cuando guardó un nuevo valor del interruptor.
function actualizarAjusteImagenes(valor: boolean) {
  cargarImagenesRemotas.value = valor;
}

// Carga las cuentas conectadas desde Rust (listar_cuentas).
// Se llama al montar y cuando VistaCuentas avisa de un alta o baja.
async function cargarCuentas() {
  try {
    cuentas.value = await invoke<Cuenta[]>("listar_cuentas");
  } catch (e) {
    console.error("No se pudieron cargar las cuentas:", e);
  }
}

// Carga las carpetas reales de la cuenta activa y luego sus contadores.
async function cargarCarpetas() {
  if (!cuentaActiva.value) {
    carpetas.value = [];
    estadosCarpetas.value = {};
    errorCarpetas.value = "";
    return;
  }

  errorCarpetas.value = "";

  try {
    const lista = await invoke<Carpeta[]>("listar_carpetas", {
      cuentaId: cuentaActiva.value.id,
    });
    carpetas.value = lista;
    await cargarEstadosCarpetas(lista.map((carpeta) => carpeta.rutaImap));
  } catch (e) {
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

  try {
    const estados = await invoke<EstadoCarpeta[]>("estado_carpetas", {
      cuentaId: id,
      rutas: listaRutas,
    });

    // Ignoramos si la cuenta cambió mientras se pedían los contadores.
    if (cuentaActiva.value?.id !== id) {
      return;
    }

    const mapa: Record<string, EstadoCarpeta> = {};
    for (const estado of estados) {
      mapa[estado.rutaImap] = estado;
    }
    estadosCarpetas.value = mapa;
  } catch (e) {
    if (cuentaActiva.value?.id !== id) {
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
  if (vistaActual.value === "correos" && carpetaActiva.value === rutaImap) {
    return;
  }
  if (carpetaActiva.value !== rutaImap) {
    carpetaActiva.value = rutaImap;
  }
  if (vistaActual.value !== "correos") {
    vistaActual.value = "correos";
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
  cargarAjusteImagenesRemotas();
  window.addEventListener("keydown", manejarTeclaGlobal);
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", manejarTeclaGlobal);
});

// Emits: SidebarCuentas avisa con "cambiarVista" al pulsar una carpeta u opción.
function cambiarVista(vista: Vista) {
  vistaActual.value = vista;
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
      />

      <!-- Modo "leyendo": el visor ocupa todo el ancho disponible -->
      <VisorCorreo
        v-if="modoCorreos === 'leyendo'"
        :correo="correoSeleccionado"
        :cuenta-id="cuentaActiva?.id ?? null"
        :ruta-imap="carpetaActiva"
        :cargar-imagenes-remotas="cargarImagenesRemotas"
        @volver="volverALista"
      />
    </template>

    <!-- Vista de contactos: ocupa la columna central y la derecha -->
    <VistaContactos v-else-if="vistaActual === 'contactos'" />

    <!-- Vista de grupos: también ocupa las columnas central y derecha -->
    <VistaGrupos v-else-if="vistaActual === 'grupos'" />

    <!-- Vista de plantillas: ocupa las columnas central y derecha -->
    <VistaPlantillas v-else-if="vistaActual === 'plantillas'" />

    <!-- Vista de cuentas: recibe las cuentas y avisa para recargarlas -->
    <VistaCuentas
      v-else-if="vistaActual === 'cuentas'"
      :cuentas="cuentas"
      @cuentas-cambiadas="cargarCuentas"
    />

    <!-- Vista de ajustes: recibe el ajuste de imágenes remotas y avisa al cambiarlo -->
    <VistaAjustes
      v-else-if="vistaActual === 'ajustes'"
      :cargar-imagenes-remotas="cargarImagenesRemotas"
      @actualizar="actualizarAjusteImagenes"
    />

    <!-- Vista de redactar: recibe las cuentas reales por props -->
    <VistaRedactar v-else :cuentas="cuentas" />
  </main>
</template>

<style scoped>
.app {
  display: grid;
  grid-template-columns: 220px 1fr;
  height: 100vh;
  text-align: left;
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
