<script setup lang="ts">
import { computed, onActivated, onMounted, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type { Adjunto, Contacto, Cuenta, Grupo, Plantilla } from "../types";
import type { DestinatarioBorrador } from "../utils/borrador";
import {
  reconciliarGruposBorrador,
  reconciliarPlantillaBorrador,
} from "../utils/borrador";
import {
  extraerVariables,
  reemplazarVariables,
  variablesSinValor,
} from "../utils/marcadores";

// Estructura del componente:
// - Recibe por props las cuentas conectadas (para el select "Desde").
// - Habla con Rust para cargar contactos, grupos y plantillas.
// - "Enviar" valida, muestra una confirmación en pantalla y llama a
//   enviar_correo. La vista se mantiene viva con KeepAlive en App.vue para que
//   un envío en curso termine y muestre su resultado al volver.

// Props: cuentas conectadas y versión de recarga que vienen de App.vue.
const props = defineProps<{
  cuentas: Cuenta[];
  versionRecarga: number;
}>();

const emit = defineEmits<{
  recargarCuentas: [];
}>();

// Destinatario en forma de chip: o es un email directo o es un grupo
// que se resolverá con contactos_de_grupo al pulsar "Enviar".
type Destinatario = DestinatarioBorrador;

// Datos congelados del correo que se muestran en la confirmación.
interface Confirmacion {
  origen: Cuenta;
  emails: string[];
  asunto: string;
  cuerpo: string;
  adjuntos: Adjunto[];
}

// Trozo de la vista fija de la plantilla: texto normal o valor ya rellenado.
interface SegmentoPlantilla {
  texto: string;
  rellenado: boolean;
}

// Confirmación en pantalla pendiente del formulario de plantilla.
type ConfirmacionPlantilla =
  | { tipo: "aplicar" }
  | { tipo: "cambiar"; plantillaId: string };

// Límite habitual de Gmail: solo avisamos, no bloqueamos el envío.
const LIMITE_ADJUNTOS = 25 * 1024 * 1024;

// --- Datos que se cargan de Rust ---
const contactos = ref<Contacto[]>([]);
const grupos = ref<Grupo[]>([]);
const plantillas = ref<Plantilla[]>([]);

// --- Campos del formulario ---
const cuentaOrigenId = ref("");

// Las cuentas llegan del padre de forma asíncrona: si no hay una seleccionada
// válida, elegimos la primera disponible; si no hay cuentas, queda vacío.
watch(
  () => props.cuentas,
  (cuentas) => {
    const sigueExistiendo = cuentas.some(
      (c) => String(c.id) === cuentaOrigenId.value,
    );
    if (!sigueExistiendo) {
      cuentaOrigenId.value = String(cuentas[0]?.id ?? "");
    }
  },
  { immediate: true },
);
const destinatarios = ref<Destinatario[]>([]);
// Miembros de cada grupo ya resueltos con contactos_de_grupo.
// Clave: id del grupo, valor: lista de contactos.
const contactosPorGrupo = ref<Map<number, Contacto[]>>(new Map());
const contactoSeleccionadoId = ref("");
const grupoSeleccionadoId = ref("");
const emailManual = ref("");

const plantillaSeleccionadaId = ref("");
// Copia de la plantilla elegida para detectar si cambia o se elimina al recargar.
const plantillaEnBorrador = ref<Plantilla | null>(null);
// Valores del formulario de variables de la plantilla seleccionada.
const valoresPlantilla = ref<Record<string, string>>({});
// Único estado del formulario de plantilla: "rellenando" o "aplicada".
const estadoPlantilla = ref<"rellenando" | "aplicada">("rellenando");
const confirmacionPendiente = ref<ConfirmacionPlantilla | null>(null);
const asunto = ref("");
const cuerpo = ref("");
const aviso = ref("");

// Adjuntos elegidos: por ahora solo guardamos nombre, ruta y tamaño.
const adjuntos = ref<Adjunto[]>([]);

const error = ref("");
const exito = ref("");
const confirmacion = ref<Confirmacion | null>(null);
const ocultarDestinatarios = ref(true);
// Impide entrar dos veces en confirmarYEnviar aunque se pulse varias veces.
const enviando = ref(false);
// Marcas para evitar recargas dobles y descartar respuestas atrasadas.
let versionCarga = 0;
let ultimaVersionRecarga = -1;
let recargaPendiente = false;

// Tamaño total de los adjuntos en bytes.
const tamanoTotalAdjuntos = computed(() =>
  adjuntos.value.reduce((total, adjunto) => total + adjunto.tamano, 0),
);

// Tamaño total de los adjuntos guardados en la confirmación actual.
const tamanoTotalConfirmacion = computed(() =>
  (confirmacion.value?.adjuntos ?? []).reduce(
    (total, adjunto) => total + adjunto.tamano,
    0,
  ),
);

// Convierte bytes a un texto legible en B, KB o MB.
function formatearTamano(bytes: number): string {
  if (bytes < 1024) {
    return `${bytes} B`;
  }
  if (bytes < 1024 * 1024) {
    return `${(bytes / 1024).toFixed(1)} KB`;
  }
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

// Plantilla elegida en el selector (null con "Sin plantilla").
const plantillaSeleccionada = computed(
  () =>
    plantillas.value.find(
      (p) => String(p.id) === plantillaSeleccionadaId.value,
    ) ?? null,
);

// Clave para comparar variables ignorando mayúsculas y espacios de más.
function claveVariable(nombre: string): string {
  return nombre.trim().replace(/\s+/g, " ").toLowerCase();
}

// Variables únicas de la plantilla (asunto y cuerpo) en orden de aparición.
const variablesPlantilla = computed(() => {
  const plantilla = plantillaSeleccionada.value;
  if (!plantilla) {
    return [];
  }
  const resultado: string[] = [];
  const vistas = new Set<string>();
  const nombres = [
    ...extraerVariables(plantilla.asunto),
    ...extraerVariables(plantilla.cuerpo),
  ];
  for (const nombre of nombres) {
    const clave = claveVariable(nombre);
    if (!vistas.has(clave)) {
      vistas.add(clave);
      resultado.push(nombre);
    }
  }
  return resultado;
});

// Variables que aún no tienen texto en el formulario de la plantilla.
const variablesFaltantes = computed(() =>
  variablesSinValor(variablesPlantilla.value, valoresPlantilla.value),
);

// Se puede aplicar cuando hay plantilla y no falta ninguna variable.
const puedeAplicar = computed(
  () =>
    plantillaSeleccionada.value !== null &&
    variablesFaltantes.value.length === 0,
);

// Valores del formulario indexados por el nombre normalizado de la variable.
const valoresNormalizadosPlantilla = computed(() => {
  const mapa = new Map<string, string>();
  for (const [nombre, valor] of Object.entries(valoresPlantilla.value)) {
    mapa.set(claveVariable(nombre), valor);
  }
  return mapa;
});

// Parte el texto de la plantilla en segmentos: los valores encontrados se
// marcan como rellenados y las variables vacías se dejan con sus llaves.
function construirSegmentos(
  texto: string,
  valores: Map<string, string>,
): SegmentoPlantilla[] {
  const segmentos: SegmentoPlantilla[] = [];
  const patron = /\{\{([^{}]*)\}\}/g;
  let ultimo = 0;

  for (const coincidencia of texto.matchAll(patron)) {
    const indice = coincidencia.index ?? 0;
    if (indice > ultimo) {
      segmentos.push({
        texto: texto.slice(ultimo, indice),
        rellenado: false,
      });
    }
    const clave = claveVariable(coincidencia[1]);
    const valor = valores.get(clave);
    if (valor !== undefined && valor.trim() !== "") {
      segmentos.push({ texto: valor, rellenado: true });
    } else {
      // Variable vacía: se muestra tal como se escribió, con llaves.
      segmentos.push({ texto: coincidencia[0], rellenado: false });
    }
    ultimo = indice + coincidencia[0].length;
  }

  if (ultimo < texto.length) {
    segmentos.push({ texto: texto.slice(ultimo), rellenado: false });
  }
  return segmentos;
}

// Bloques fijos de asunto y cuerpo recalculados con los valores del formulario.
const segmentosAsuntoPlantilla = computed(() => {
  const plantilla = plantillaSeleccionada.value;
  return plantilla
    ? construirSegmentos(plantilla.asunto, valoresNormalizadosPlantilla.value)
    : [];
});

const segmentosCuerpoPlantilla = computed(() => {
  const plantilla = plantillaSeleccionada.value;
  return plantilla
    ? construirSegmentos(plantilla.cuerpo, valoresNormalizadosPlantilla.value)
    : [];
});

// Cuenta de origen seleccionada en el select "Desde".
const cuentaOrigen = computed(
  () =>
    props.cuentas.find((c) => String(c.id) === cuentaOrigenId.value) ?? null,
);

// Lista de emails únicos calculada en vivo a partir de los chips y de los
// contactos ya cargados de cada grupo. Normaliza con trim y toLowerCase y
// conserva el orden de aparición.
const destinatariosUnicos = computed(() => {
  const porClave = new Map<string, string>();

  const agregar = (email: string) => {
    const limpio = email.trim();
    const clave = limpio.toLowerCase();
    if (limpio !== "" && !porClave.has(clave)) {
      porClave.set(clave, limpio);
    }
  };

  for (const destinatario of destinatarios.value) {
    if (destinatario.tipo === "email") {
      agregar(destinatario.email);
    } else {
      // Los miembros salen del Map; si el grupo aún no se cargó, no aporta.
      const miembros = contactosPorGrupo.value.get(destinatario.grupoId) ?? [];
      for (const contacto of miembros) {
        agregar(contacto.email);
      }
    }
  }

  return [...porClave.values()];
});

// Recarga contactos, grupos, plantillas y cuentas sin borrar el borrador.
// Si hay un envío en curso no recarga y lo deja pendiente para el final.
async function recargarDatosRedactar() {
  if (enviando.value) {
    recargaPendiente = true;
    return;
  }
  const version = props.versionRecarga;
  if (version === ultimaVersionRecarga) {
    return;
  }
  ultimaVersionRecarga = version;
  const solicitud = ++versionCarga;
  aviso.value = "";

  try {
    const [contactosCargados, gruposCargados, plantillasCargadas] =
      await Promise.all([
        invoke<Contacto[]>("listar_contactos"),
        invoke<Grupo[]>("listar_grupos"),
        invoke<Plantilla[]>("listar_plantillas"),
      ]);
    if (solicitud !== versionCarga) {
      return;
    }

    const avisos: string[] = [];

    // Si la plantilla del borrador desapareció o cambió, se cierra el panel.
    const resultadoPlantilla = reconciliarPlantillaBorrador(
      plantillaEnBorrador.value,
      plantillasCargadas,
    );
    if (resultadoPlantilla.estado === "cerrar") {
      const nombrePlantilla = plantillaEnBorrador.value?.nombre ?? "";
      plantillaSeleccionadaId.value = "";
      valoresPlantilla.value = {};
      estadoPlantilla.value = "rellenando";
      confirmacionPendiente.value = null;
      plantillaEnBorrador.value = null;
      avisos.push(
        resultadoPlantilla.motivo === "eliminada"
          ? `La plantilla «${nombrePlantilla}» ya no existe y se cerró.`
          : `La plantilla «${nombrePlantilla}» cambió en Plantillas y se cerró.`,
      );
    }

    // Quita chips de grupos eliminados y vuelve a pedir los miembros de los demás.
    const resultadoGrupos = reconciliarGruposBorrador(
      destinatarios.value,
      gruposCargados,
    );
    if (resultadoGrupos.gruposEliminados.length > 0) {
      avisos.push("Se quitaron del borrador grupos que ya no existen.");
    }

    const miembrosPorGrupo = new Map<number, Contacto[]>();
    for (const grupoId of resultadoGrupos.gruposConservados) {
      const miembros = await invoke<Contacto[]>("contactos_de_grupo", {
        grupoId,
      });
      if (solicitud !== versionCarga) {
        return;
      }
      miembrosPorGrupo.set(grupoId, miembros);
    }

    const miembrosAnteriores = contactosPorGrupo.value;
    contactos.value = contactosCargados;
    grupos.value = gruposCargados;
    plantillas.value = plantillasCargadas;
    destinatarios.value = resultadoGrupos.destinatarios;

    const mapaFinal = new Map<number, Contacto[]>();
    for (const destinatario of destinatarios.value) {
      if (destinatario.tipo === "grupo") {
        const miembros =
          miembrosPorGrupo.get(destinatario.grupoId) ??
          miembrosAnteriores.get(destinatario.grupoId);
        if (miembros !== undefined) {
          mapaFinal.set(destinatario.grupoId, miembros);
        }
      }
    }
    contactosPorGrupo.value = mapaFinal;
    aviso.value = avisos.join(" ");
    emit("recargarCuentas");
  } catch (e) {
    if (solicitud === versionCarga) {
      error.value = String(e);
    }
  }
}

// Al montar/activar (KeepAlive) y al cambiar la versión de recarga.
onMounted(() => {
  void recargarDatosRedactar();
});

onActivated(() => {
  void recargarDatosRedactar();
});

watch(
  () => props.versionRecarga,
  () => {
    void recargarDatosRedactar();
  },
);

// --- Destinatarios ---

// Añade un chip si no existe ya uno con la misma clave.
function agregarDestinatario(nuevo: Destinatario) {
  if (!destinatarios.value.some((d) => d.clave === nuevo.clave)) {
    destinatarios.value.push(nuevo);
  }
}

// Al elegir un contacto en el select se añade como chip de email.
function agregarContactoSeleccionado() {
  error.value = "";
  const contacto = contactos.value.find(
    (c) => String(c.id) === contactoSeleccionadoId.value,
  );
  if (contacto) {
    const email = contacto.email.trim();
    agregarDestinatario({
      tipo: "email",
      clave: email.toLowerCase(),
      email,
      texto: email,
    });
  }
  // Limpiamos el select para poder elegir otro contacto.
  contactoSeleccionadoId.value = "";
}

// Al elegir un grupo en el select, pedimos sus contactos a Rust, los
// guardamos en el Map y añadimos el chip del grupo.
async function agregarGrupoSeleccionado() {
  error.value = "";
  const grupo = grupos.value.find(
    (g) => String(g.id) === grupoSeleccionadoId.value,
  );
  // Limpiamos el select para poder elegir otro grupo.
  grupoSeleccionadoId.value = "";

  if (!grupo) {
    return;
  }

  const clave = `grupo:${grupo.id}`;
  if (destinatarios.value.some((d) => d.clave === clave)) {
    return;
  }

  try {
    const miembros = await invoke<Contacto[]>("contactos_de_grupo", {
      grupoId: grupo.id,
    });

    // Copiamos el Map para que el ref detecte el cambio.
    const nuevoMapa = new Map(contactosPorGrupo.value);
    nuevoMapa.set(grupo.id, miembros);
    contactosPorGrupo.value = nuevoMapa;

    agregarDestinatario({
      tipo: "grupo",
      clave,
      grupoId: grupo.id,
      texto: `Grupo: ${grupo.nombre}`,
    });
  } catch (e) {
    error.value = String(e);
  }
}

// Valida un email escrito a mano y lo añade como chip.
function agregarEmailManual() {
  error.value = "";
  const email = emailManual.value.trim();

  if (email === "") {
    return;
  }

  // Validación sencilla del formato: algo@algo.algo sin espacios.
  if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email)) {
    error.value = `El email "${email}" no tiene un formato válido.`;
    return;
  }

  agregarDestinatario({
    tipo: "email",
    clave: email.toLowerCase(),
    email,
    texto: email,
  });
  emailManual.value = "";
}

// Quita un chip de la lista de destinatarios.
function quitarDestinatario(clave: string) {
  destinatarios.value = destinatarios.value.filter((d) => d.clave !== clave);
}

// --- Plantilla ---

// Indica si el usuario ya escribió o aplicó valores en el formulario actual.
function hayDatosPlantillaEscritos(): boolean {
  return (
    estadoPlantilla.value === "aplicada" ||
    Object.values(valoresPlantilla.value).some((valor) => valor.trim() !== "")
  );
}

// Cambia de plantilla o elige "Sin plantilla" reiniciando el formulario.
function aplicarSeleccionPlantilla(nuevoId: string) {
  plantillaSeleccionadaId.value = nuevoId;
  estadoPlantilla.value = "rellenando";
  valoresPlantilla.value = {};
  confirmacionPendiente.value = null;
  error.value = "";
  aviso.value = "";
  const plantilla =
    plantillas.value.find((p) => String(p.id) === nuevoId) ?? null;
  plantillaEnBorrador.value = plantilla ? { ...plantilla } : null;
}

// Al cambiar el selector, pide confirmación si había valores escritos.
function solicitarCambioPlantilla(evento: Event) {
  const select = evento.target as HTMLSelectElement;
  if (enviando.value) {
    select.value = plantillaSeleccionadaId.value;
    return;
  }
  const nuevoId = select.value;
  if (nuevoId === plantillaSeleccionadaId.value) {
    return;
  }
  if (hayDatosPlantillaEscritos()) {
    // Dejamos el selector en la plantilla actual hasta confirmar.
    select.value = plantillaSeleccionadaId.value;
    confirmacionPendiente.value = { tipo: "cambiar", plantillaId: nuevoId };
    return;
  }
  aplicarSeleccionPlantilla(nuevoId);
}

// Escribe el texto final resuelto en Asunto y Cuerpo y pasa a "aplicada".
function aplicarValoresPlantilla() {
  const plantilla = plantillaSeleccionada.value;
  if (!plantilla) {
    return;
  }
  asunto.value = reemplazarVariables(plantilla.asunto, valoresPlantilla.value);
  cuerpo.value = reemplazarVariables(plantilla.cuerpo, valoresPlantilla.value);
  estadoPlantilla.value = "aplicada";
  confirmacionPendiente.value = null;
}

// Botón "Aplicar valores": pide confirmación si ya había texto en el correo.
function solicitarAplicarValores() {
  if (enviando.value || !puedeAplicar.value) {
    return;
  }
  if (asunto.value.trim() !== "" || cuerpo.value.trim() !== "") {
    confirmacionPendiente.value = { tipo: "aplicar" };
    return;
  }
  aplicarValoresPlantilla();
}

// Botón "Editar valores": vuelve a "rellenando" conservando lo escrito.
function editarValoresPlantilla() {
  if (enviando.value) {
    return;
  }
  estadoPlantilla.value = "rellenando";
  confirmacionPendiente.value = null;
}

// Único botón del formulario: "Aplicar valores" o "Editar valores".
function accionBotonPlantilla() {
  if (estadoPlantilla.value === "rellenando") {
    solicitarAplicarValores();
  } else {
    editarValoresPlantilla();
  }
}

function confirmarAccionPendiente() {
  if (enviando.value) {
    return;
  }
  const pendiente = confirmacionPendiente.value;
  if (!pendiente) {
    return;
  }
  if (pendiente.tipo === "aplicar") {
    aplicarValoresPlantilla();
  } else {
    aplicarSeleccionPlantilla(pendiente.plantillaId);
  }
}

function cancelarAccionPendiente() {
  confirmacionPendiente.value = null;
}

// --- Adjuntos ---

// Abre el selector del sistema y añade a la lista las rutas elegidas.
// Solo pedimos los metadatos a Rust (info_archivo); no leemos el archivo.
async function adjuntarArchivos() {
  error.value = "";

  try {
    const seleccion = await open({
      multiple: true,
      title: "Seleccionar archivos",
    });

    // Si el usuario cancela, open() devuelve null y no hacemos nada.
    if (!seleccion) {
      return;
    }

    const rutas = Array.isArray(seleccion) ? seleccion : [seleccion];

    for (const ruta of rutas) {
      // Evitamos repetir rutas que ya están en la lista.
      if (adjuntos.value.some((a) => a.ruta === ruta)) {
        continue;
      }

      try {
        const info = await invoke<Adjunto>("info_archivo", { ruta });
        if (!adjuntos.value.some((a) => a.ruta === info.ruta)) {
          adjuntos.value.push(info);
        }
      } catch (e) {
        // Si un archivo falla, mostramos el error y seguimos con los demás.
        error.value = String(e);
      }
    }
  } catch (e) {
    error.value = String(e);
  }
}

// Quita un adjunto de la lista (solo de la lista, no del disco).
function quitarAdjunto(ruta: string) {
  adjuntos.value = adjuntos.value.filter((a) => a.ruta !== ruta);
}

// --- Envío real ---

// Botón "Enviar": valida en orden y, si todo está bien, abre la confirmación.
function enviar() {
  if (enviando.value) {
    return;
  }
  error.value = "";
  exito.value = "";
  confirmacion.value = null;

  if (!cuentaOrigen.value) {
    error.value = "Selecciona una cuenta de origen.";
    return;
  }

  const emails = destinatariosUnicos.value;

  if (emails.length === 0) {
    error.value = "Agrega al menos un destinatario.";
    return;
  }

  if (emails.length > 100) {
    error.value = "No se pueden enviar a más de 100 destinatarios.";
    return;
  }

  if (
    plantillaSeleccionada.value !== null &&
    estadoPlantilla.value === "rellenando"
  ) {
    if (variablesFaltantes.value.length > 0) {
      error.value = `Faltan por rellenar: ${variablesFaltantes.value.join(", ")}`;
    } else {
      error.value =
        "Pulsa «Aplicar valores» para confirmar los datos de la plantilla.";
    }
    return;
  }

  if (asunto.value.trim() === "") {
    error.value = "El asunto no puede estar vacío.";
    return;
  }

  // No se envía si quedan llaves dobles en los textos finales.
  if (
    asunto.value.includes("{{") ||
    asunto.value.includes("}}") ||
    cuerpo.value.includes("{{") ||
    cuerpo.value.includes("}}")
  ) {
    error.value =
      "Quedan llaves {{ }} en el asunto o el cuerpo. Rellénalas o bórralas.";
    return;
  }

  // Por defecto, con varios destinatarios se ocultan entre sí.
  ocultarDestinatarios.value = emails.length > 1;
  confirmacion.value = {
    origen: cuentaOrigen.value,
    emails: [...emails],
    asunto: asunto.value,
    cuerpo: cuerpo.value,
    adjuntos: adjuntos.value.map((adjunto) => ({ ...adjunto })),
  };
}

// Vuelve al formulario sin perder el borrador.
function volverAEditar() {
  if (enviando.value) {
    return;
  }
  confirmacion.value = null;
  error.value = "";
}

// Limpia todos los campos solo después de un envío aceptado.
function limpiarFormulario() {
  destinatarios.value = [];
  contactosPorGrupo.value = new Map();
  contactoSeleccionadoId.value = "";
  grupoSeleccionadoId.value = "";
  emailManual.value = "";
  plantillaSeleccionadaId.value = "";
  plantillaEnBorrador.value = null;
  valoresPlantilla.value = {};
  estadoPlantilla.value = "rellenando";
  confirmacionPendiente.value = null;
  aviso.value = "";
  asunto.value = "";
  cuerpo.value = "";
  adjuntos.value = [];
  confirmacion.value = null;
  ocultarDestinatarios.value = true;
  error.value = "";
}

// "Confirmar y enviar": llama a Rust con los datos confirmados.
async function confirmarYEnviar() {
  if (enviando.value) {
    return;
  }
  const datos = confirmacion.value;
  if (!datos) {
    return;
  }

  enviando.value = true;
  error.value = "";
  exito.value = "";

  try {
    await invoke("enviar_correo", {
      cuentaId: datos.origen.id,
      destinatarios: datos.emails,
      ocultarDestinatarios:
        datos.emails.length > 1 ? ocultarDestinatarios.value : false,
      asunto: datos.asunto,
      cuerpo: datos.cuerpo,
      adjuntos: datos.adjuntos.map((adjunto) => adjunto.ruta),
    });

    exito.value = `Gmail aceptó el correo para enviarlo a ${datos.emails.length} destinatario(s). Si alguna dirección no existe, recibirás un aviso de rebote (Mail Delivery Subsystem) en tu bandeja de entrada.`;
    limpiarFormulario();
  } catch (e) {
    // El borrador queda intacto si el envío falla.
    error.value = String(e);
  } finally {
    enviando.value = false;
    if (recargaPendiente) {
      recargaPendiente = false;
      void recargarDatosRedactar();
    }
  }
}
</script>

<template>
  <section class="vista-redactar">
    <h2>Redactar correo</h2>

    <div class="formulario">
      <!-- Cuenta de origen: selector real o aviso si no hay cuentas -->
      <label class="campo">
        Desde
        <select
          v-if="props.cuentas.length"
          v-model="cuentaOrigenId"
          :disabled="enviando"
        >
          <option
            v-for="cuenta in props.cuentas"
            :key="cuenta.id"
            :value="String(cuenta.id)"
          >
            {{ cuenta.email }} ({{ cuenta.proveedor }})
          </option>
        </select>
        <p v-else class="aviso-sin-cuentas">
          Conecta una cuenta en la sección Cuentas
        </p>
      </label>

      <!-- Destinatarios en forma de chips -->
      <div class="campo">
        <span>Para</span>
        <div v-if="destinatarios.length" class="chips">
          <span
            v-for="destinatario in destinatarios"
            :key="destinatario.clave"
            class="chip"
          >
            {{ destinatario.texto }}
            <button
              type="button"
              class="chip-quitar"
              title="Quitar"
              :disabled="enviando"
              @click="quitarDestinatario(destinatario.clave)"
            >
              x
            </button>
          </span>
        </div>

        <div class="agregar-destinatarios">
          <!-- Agregar desde un contacto -->
          <select
            v-model="contactoSeleccionadoId"
            :disabled="enviando"
            @change="agregarContactoSeleccionado"
          >
            <option value="">Elegir contacto...</option>
            <option
              v-for="contacto in contactos"
              :key="contacto.id"
              :value="String(contacto.id)"
            >
              {{ contacto.nombre }} ({{ contacto.email }})
            </option>
          </select>

          <!-- Agregar desde un grupo -->
          <select
            v-model="grupoSeleccionadoId"
            :disabled="enviando"
            @change="agregarGrupoSeleccionado"
          >
            <option value="">Elegir grupo...</option>
            <option
              v-for="grupo in grupos"
              :key="grupo.id"
              :value="String(grupo.id)"
            >
              {{ grupo.nombre }} ({{ grupo.totalContactos }})
            </option>
          </select>

          <!-- Agregar un email a mano con Enter -->
          <input
            v-model="emailManual"
            type="email"
            placeholder="Escribe un email y pulsa Enter"
            :disabled="enviando"
            @keydown.enter.prevent="agregarEmailManual"
          />
        </div>

        <!-- Conteo en vivo de destinatarios únicos y detalle desplegable -->
        <p class="conteo">{{ destinatariosUnicos.length }} destinatarios únicos</p>
        <details v-if="destinatariosUnicos.length" class="detalle-destinatarios">
          <summary>Ver emails</summary>
          <ul class="lista-destinatarios">
            <li v-for="email in destinatariosUnicos" :key="email">{{ email }}</li>
          </ul>
        </details>
      </div>

      <!-- Plantilla opcional -->
      <label class="campo">
        Plantilla (opcional)
        <select
          :value="plantillaSeleccionadaId"
          :disabled="enviando"
          @change="solicitarCambioPlantilla"
        >
          <option value="">Sin plantilla</option>
          <option
            v-for="plantilla in plantillas"
            :key="plantilla.id"
            :value="String(plantilla.id)"
          >
            {{ plantilla.nombre }}
          </option>
        </select>
      </label>

      <!-- Con plantilla: texto fijo (no son inputs) y formulario de variables -->
      <template v-if="plantillaSeleccionada">
        <div class="plantilla-fija">
          <p class="etiqueta-plantilla">
            Plantilla «{{ plantillaSeleccionada.nombre }}»: se rellena con el
            formulario de abajo
          </p>

          <div class="bloque-fijo">
            <span class="bloque-etiqueta">Asunto</span>
            <p class="bloque-texto"><template v-for="(segmento, indice) in segmentosAsuntoPlantilla" :key="indice"><span :class="{ 'valor-rellenado': segmento.rellenado }">{{ segmento.texto }}</span></template></p>
          </div>

          <div class="bloque-fijo">
            <span class="bloque-etiqueta">Cuerpo</span>
            <p class="bloque-texto"><template v-for="(segmento, indice) in segmentosCuerpoPlantilla" :key="indice"><span :class="{ 'valor-rellenado': segmento.rellenado }">{{ segmento.texto }}</span></template></p>
          </div>
        </div>

        <!-- Panel "Usar plantilla": formulario o lista según estadoPlantilla -->
        <div class="panel-plantilla">
          <h3>Usar plantilla</h3>

          <template v-if="estadoPlantilla === 'rellenando'">
            <p v-if="variablesPlantilla.length === 0" class="sin-variables">
              Esta plantilla no tiene variables.
            </p>
            <div v-else class="variables-plantilla">
              <label
                v-for="variable in variablesPlantilla"
                :key="variable"
                class="campo"
              >
                {{ variable }}
                <input
                  v-model="valoresPlantilla[variable]"
                  type="text"
                  :placeholder="variable"
                  :disabled="enviando || confirmacionPendiente !== null"
                />
              </label>
            </div>
            <p
              v-if="variablesFaltantes.length > 0"
              class="aviso-faltan"
              role="status"
            >
              Faltan por rellenar: {{ variablesFaltantes.join(", ") }}
            </p>
          </template>

          <template v-else>
            <p v-if="variablesPlantilla.length === 0" class="sin-variables">
              Esta plantilla no tiene variables.
            </p>
            <ul v-else class="lista-valores-aplicados">
              <li v-for="variable in variablesPlantilla" :key="variable">
                <strong>{{ variable }}:</strong>
                {{ valoresPlantilla[variable] }}
              </li>
            </ul>
          </template>

          <div class="acciones">
            <button
              type="button"
              class="btn-aplicar"
              :disabled="
                enviando ||
                confirmacionPendiente !== null ||
                (estadoPlantilla === 'rellenando' && !puedeAplicar)
              "
              @click="accionBotonPlantilla"
            >
              {{
                estadoPlantilla === "rellenando"
                  ? "Aplicar valores"
                  : "Editar valores"
              }}
            </button>
          </div>

          <div v-if="confirmacionPendiente" class="confirmacion-reemplazo">
            <p v-if="confirmacionPendiente.tipo === 'aplicar'">
              Esto reemplazará el asunto y el cuerpo actuales
            </p>
            <p v-else>
              Se perderán los valores escritos de la plantilla actual
            </p>
            <div class="acciones">
              <button
                type="button"
                class="btn-confirmar"
                :disabled="enviando"
                @click="confirmarAccionPendiente"
              >
                {{
                  confirmacionPendiente.tipo === "aplicar"
                    ? "Reemplazar"
                    : "Continuar"
                }}
              </button>
              <button
                type="button"
                class="btn-volver"
                :disabled="enviando"
                @click="cancelarAccionPendiente"
              >
                Cancelar
              </button>
            </div>
          </div>
        </div>
      </template>

      <!-- Sin plantilla: Asunto y Cuerpo normales, editables -->
      <template v-else>
        <label class="campo">
          Asunto
          <input
            v-model="asunto"
            type="text"
            placeholder="Asunto del correo"
            :disabled="enviando"
          />
        </label>

        <label class="campo">
          Cuerpo
          <textarea
            v-model="cuerpo"
            rows="8"
            placeholder="Escribe el cuerpo del correo"
            :disabled="enviando"
          ></textarea>
        </label>
      </template>

      <p v-if="aviso" class="aviso" role="status">{{ aviso }}</p>

      <!-- Adjuntos: guardamos la lista de rutas y metadatos elegidos -->
      <div class="campo adjuntos">
        <div class="cabecera-adjuntos">
          <span>Adjuntos</span>
          <button
            type="button"
            class="btn-adjuntar"
            :disabled="enviando"
            @click="adjuntarArchivos"
          >
            Adjuntar archivos
          </button>
        </div>

        <ul v-if="adjuntos.length" class="lista-adjuntos">
          <li
            v-for="adjunto in adjuntos"
            :key="adjunto.ruta"
            class="adjunto"
          >
            <span class="adjunto-nombre">{{ adjunto.nombre }}</span>
            <span class="adjunto-tamano">
              {{ formatearTamano(adjunto.tamano) }}
            </span>
            <button
              type="button"
              class="adjunto-quitar"
              title="Quitar adjunto"
              :disabled="enviando"
              @click="quitarAdjunto(adjunto.ruta)"
            >
              x
            </button>
          </li>
        </ul>

        <p class="conteo-adjuntos">
          {{ adjuntos.length }} adjuntos · {{ formatearTamano(tamanoTotalAdjuntos) }}
        </p>

        <!-- Aviso si se supera el límite habitual de Gmail (no bloquea) -->
        <p v-if="tamanoTotalAdjuntos > LIMITE_ADJUNTOS" class="aviso-limite">
          Los adjuntos superan los 25 MB (límite habitual de Gmail).
        </p>
      </div>

      <div class="acciones">
        <!-- Sin cuentas conectadas no se puede enviar -->
        <button
          type="button"
          class="btn-enviar"
          :disabled="props.cuentas.length === 0 || enviando"
          @click="enviar"
        >
          Enviar
        </button>
      </div>

      <p v-if="error" class="error" role="alert">{{ error }}</p>
      <p v-if="exito" class="exito" role="status">{{ exito }}</p>

      <!-- Confirmación en pantalla antes de enviar -->
      <div v-if="confirmacion" class="confirmacion">
        <h3>Confirmar envío</h3>
        <p>
          <strong>Desde:</strong>
          {{ confirmacion.origen.email }} ({{ confirmacion.origen.proveedor }})
        </p>
        <div class="confirmacion-destinatarios">
          <p>
            <strong>Destinatarios:</strong> {{ confirmacion.emails.length }}
          </p>
          <details>
            <summary>Ver lista de destinatarios</summary>
            <ul class="lista-emails">
              <li v-for="email in confirmacion.emails" :key="email">
                {{ email }}
              </li>
            </ul>
          </details>
        </div>

        <label
          v-if="confirmacion.emails.length > 1"
          class="opcion-ocultar"
        >
          <input
            v-model="ocultarDestinatarios"
            type="checkbox"
            :disabled="enviando"
          />
          Ocultar destinatarios entre sí (CCO)
        </label>
        <p
          v-if="confirmacion.emails.length > 1"
          class="ayuda-ocultar"
        >
          Cada persona recibe el correo sin ver las direcciones de las demás; tú
          recibes una copia.
        </p>

        <p><strong>Asunto:</strong> {{ confirmacion.asunto }}</p>
        <div class="confirmacion-cuerpo">
          <p><strong>Cuerpo:</strong></p>
          <pre class="confirmacion-cuerpo-texto">{{ confirmacion.cuerpo }}</pre>
        </div>
        <p>
          <strong>Adjuntos:</strong>
          {{ confirmacion.adjuntos.length }} ·
          {{ formatearTamano(tamanoTotalConfirmacion) }}
        </p>

        <div class="acciones">
          <button
            type="button"
            class="btn-confirmar"
            :disabled="enviando"
            @click="confirmarYEnviar"
          >
            {{ enviando ? "Enviando…" : "Confirmar y enviar" }}
          </button>
          <button
            type="button"
            class="btn-volver"
            :disabled="enviando"
            @click="volverAEditar"
          >
            Volver a editar
          </button>
        </div>
      </div>
    </div>
  </section>
</template>

<style scoped>
.vista-redactar {
  grid-column: 2 / -1;
  padding: 1rem 1.5rem;
  overflow-y: auto;
}

h2 {
  margin: 0 0 1rem;
  font-size: 1.1rem;
}

h3 {
  margin: 0 0 0.75rem;
  font-size: 1rem;
}

.formulario {
  display: flex;
  flex-direction: column;
  gap: 0.9rem;
}

.campo {
  display: flex;
  flex-direction: column;
  gap: 0.3rem;
  font-size: 0.9rem;
}

input,
select,
textarea {
  padding: 0.5rem 0.75rem;
  border: 1px solid #c0c0c0;
  border-radius: 6px;
  font: inherit;
  color: inherit;
  background-color: transparent;
}

textarea {
  resize: vertical;
  line-height: 1.5;
}

.chips {
  display: flex;
  flex-wrap: wrap;
  gap: 0.4rem;
  margin-bottom: 0.25rem;
}

.chip {
  display: inline-flex;
  align-items: center;
  gap: 0.35rem;
  padding: 0.2rem 0.3rem 0.2rem 0.6rem;
  border-radius: 999px;
  background-color: rgba(100, 108, 255, 0.16);
  font-size: 0.85rem;
}

.chip-quitar {
  border: none;
  border-radius: 999px;
  width: 1.25rem;
  height: 1.25rem;
  line-height: 1;
  cursor: pointer;
  font: inherit;
  color: inherit;
  background-color: transparent;
}

.chip-quitar:hover {
  background-color: rgba(211, 58, 58, 0.2);
}

.agregar-destinatarios {
  display: flex;
  flex-wrap: wrap;
  gap: 0.5rem;
}

.agregar-destinatarios select,
.agregar-destinatarios input {
  flex: 1 1 180px;
}

.cabecera-adjuntos {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 0.5rem;
}

.btn-adjuntar {
  padding: 0.35rem 0.75rem;
  border: 1px solid #646cff;
  border-radius: 6px;
  cursor: pointer;
  font: inherit;
  font-weight: 600;
  color: inherit;
  background-color: transparent;
}

.btn-adjuntar:hover {
  background-color: rgba(100, 108, 255, 0.12);
}

.lista-adjuntos {
  list-style: none;
  margin: 0;
  padding: 0;
}

.adjunto {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.35rem 0;
  border-bottom: 1px solid #d0d0d0;
}

.adjunto-nombre {
  flex: 1;
  overflow-wrap: anywhere;
}

.adjunto-tamano {
  font-size: 0.8rem;
  opacity: 0.7;
  white-space: nowrap;
}

.adjunto-quitar {
  border: none;
  border-radius: 999px;
  width: 1.4rem;
  height: 1.4rem;
  line-height: 1;
  cursor: pointer;
  font: inherit;
  color: inherit;
  background-color: transparent;
}

.adjunto-quitar:hover {
  background-color: rgba(211, 58, 58, 0.2);
}

.conteo-adjuntos {
  margin: 0.25rem 0 0;
  font-size: 0.8rem;
  opacity: 0.75;
}

.aviso-limite {
  margin: 0.25rem 0 0;
  color: #c27a00;
  font-size: 0.85rem;
  font-weight: 600;
}

.conteo {
  margin: 0.25rem 0 0;
  font-size: 0.85rem;
  font-weight: 600;
}

.detalle-destinatarios {
  font-size: 0.85rem;
}

.detalle-destinatarios summary {
  cursor: pointer;
  opacity: 0.8;
}

.lista-destinatarios {
  margin: 0.25rem 0 0;
  padding-left: 1.25rem;
}

.plantilla-fija {
  display: flex;
  flex-direction: column;
  gap: 0.6rem;
  padding: 0.75rem 1rem;
  border: 1px dashed #c0c0c0;
  border-radius: 6px;
}

.etiqueta-plantilla {
  margin: 0;
  font-size: 0.85rem;
  opacity: 0.75;
}

.bloque-fijo {
  display: flex;
  flex-direction: column;
  gap: 0.2rem;
}

.bloque-etiqueta {
  font-size: 0.8rem;
  font-weight: 600;
  opacity: 0.7;
}

.bloque-texto {
  margin: 0;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  font-size: 0.9rem;
  line-height: 1.5;
  opacity: 0.78;
}

.valor-rellenado {
  color: #1f7a3d;
  font-weight: 600;
}

.panel-plantilla {
  display: flex;
  flex-direction: column;
  gap: 0.6rem;
  padding: 0.75rem 1rem;
  border: 1px solid #646cff;
  border-radius: 6px;
}

.panel-plantilla h3 {
  margin: 0;
}

.variables-plantilla {
  display: flex;
  flex-wrap: wrap;
  gap: 0.75rem;
}

.variables-plantilla .campo {
  flex: 1 1 180px;
}

.sin-variables {
  margin: 0;
  font-size: 0.9rem;
  opacity: 0.8;
}

.aviso-faltan {
  margin: 0;
  color: #c27a00;
  font-size: 0.85rem;
  font-weight: 600;
}

.lista-valores-aplicados {
  margin: 0;
  padding-left: 1.25rem;
  line-height: 1.6;
}

.confirmacion-reemplazo {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
  padding: 0.6rem 0.75rem;
  border: 1px solid #c27a00;
  border-radius: 6px;
}

.confirmacion-reemplazo p {
  margin: 0;
  font-weight: 600;
}

.acciones {
  display: flex;
  gap: 0.5rem;
}

.btn-aplicar {
  padding: 0.55rem 1.1rem;
  border: none;
  border-radius: 6px;
  cursor: pointer;
  font: inherit;
  font-weight: 600;
  color: #ffffff;
  background-color: #646cff;
}

.btn-aplicar:hover:not(:disabled) {
  background-color: #535bf2;
}

.btn-aplicar:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.btn-enviar {
  padding: 0.55rem 1.25rem;
  border: none;
  border-radius: 6px;
  cursor: pointer;
  font: inherit;
  font-weight: 600;
  color: #ffffff;
  background-color: #646cff;
}

.btn-enviar:hover:not(:disabled) {
  background-color: #535bf2;
}

.btn-enviar:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.aviso-sin-cuentas {
  margin: 0;
  padding: 0.5rem 0.75rem;
  border: 1px dashed #c27a00;
  border-radius: 6px;
  color: #c27a00;
  font-size: 0.9rem;
  font-weight: 600;
}

.error {
  margin: 0;
  color: #d33a3a;
  font-weight: 600;
}

.exito {
  margin: 0;
  color: #1f7a3d;
  font-weight: 600;
}

.aviso {
  margin: 0;
  color: #c27a00;
  font-size: 0.85rem;
  font-weight: 600;
}

.confirmacion {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
  padding: 0.75rem 1rem;
  border: 1px solid #646cff;
  border-radius: 6px;
}

.confirmacion p {
  margin: 0;
}

.confirmacion-destinatarios {
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
}

.confirmacion-destinatarios summary {
  cursor: pointer;
  font-size: 0.85rem;
  opacity: 0.85;
}

.opcion-ocultar {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  font-size: 0.9rem;
  font-weight: 600;
}

.ayuda-ocultar {
  font-size: 0.8rem;
  opacity: 0.75;
}

.confirmacion-cuerpo {
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
}

.confirmacion-cuerpo-texto {
  max-height: 220px;
  margin: 0;
  padding: 0.5rem 0.75rem;
  overflow-y: auto;
  border: 1px solid #c0c0c0;
  border-radius: 6px;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  font: inherit;
  line-height: 1.5;
}

.lista-emails {
  margin: 0.25rem 0 0.5rem;
  padding-left: 1.25rem;
}

.btn-confirmar,
.btn-volver {
  padding: 0.55rem 1.1rem;
  border-radius: 6px;
  cursor: pointer;
  font: inherit;
  font-weight: 600;
}

.btn-confirmar {
  border: none;
  color: #ffffff;
  background-color: #646cff;
}

.btn-confirmar:hover:not(:disabled) {
  background-color: #535bf2;
}

.btn-volver {
  border: 1px solid #646cff;
  color: inherit;
  background-color: transparent;
}

.btn-volver:hover:not(:disabled) {
  background-color: rgba(100, 108, 255, 0.12);
}

.btn-confirmar:disabled,
.btn-volver:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}
</style>
