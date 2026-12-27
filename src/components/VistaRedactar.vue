<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type { Adjunto, Contacto, Cuenta, Grupo, Plantilla } from "../types";
import {
  extraerMarcadores,
  marcadoresPendientes,
  rellenarMarcadores,
  tieneMarcadoresVacios,
} from "../utils/marcadores";

// Estructura del componente:
// - Recibe por props las cuentas conectadas (para el select "Desde").
// - Habla con Rust para cargar contactos, grupos y plantillas.
// - "Enviar" valida, pide confirmación en pantalla y envía por SMTP real.

// Props: cuentas conectadas que vienen de App.vue.
const props = defineProps<{
  cuentas: Cuenta[];
}>();

// Destinatario en forma de chip: o es un email directo o es un grupo
// que se resolverá con contactos_de_grupo al confirmar el envío.
type Destinatario =
  | { tipo: "email"; clave: string; email: string; texto: string }
  | { tipo: "grupo"; clave: string; grupoId: number; texto: string };

// Fases del envío: editar -> confirmar -> enviando -> éxito.
type FaseEnvio = "editando" | "confirmando" | "enviando" | "exito";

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
// Texto original de la plantilla elegida, para poder volver a rellenar los
// campos cada vez que cambian los valores de los marcadores.
const asuntoBase = ref<string | null>(null);
const cuerpoBase = ref<string | null>(null);
const valores = ref<Record<string, string>>({});
const asunto = ref("");
const cuerpo = ref("");

// Adjuntos elegidos: por ahora solo guardamos nombre, ruta y tamaño.
const adjuntos = ref<Adjunto[]>([]);

const error = ref("");
const faseEnvio = ref<FaseEnvio>("editando");
// Más de un destinatario: por defecto se ocultan entre sí (CCO).
const ocultarDestinatarios = ref(true);
// Panel de diagnóstico temporal: visible solo en desarrollo.
const esDesarrollo = import.meta.env.DEV;

// Mientras se confirma o se envía, el formulario queda bloqueado.
const formularioBloqueado = computed(
  () => faseEnvio.value === "confirmando" || faseEnvio.value === "enviando",
);

// Tamaño total de los adjuntos en bytes.
const tamanoTotalAdjuntos = computed(() =>
  adjuntos.value.reduce((total, adjunto) => total + adjunto.tamano, 0),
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

// Marcadores de la plantilla elegida (se leen del texto base, no de los
// campos ya rellenados).
const marcadores = computed(() => {
  if (asuntoBase.value === null) {
    return [];
  }
  const todos = new Set<string>([
    ...extraerMarcadores(asuntoBase.value),
    ...extraerMarcadores(cuerpoBase.value ?? ""),
  ]);
  return [...todos];
});

// Datos solo para el panel de diagnóstico de desarrollo.
const tipoPlantillaSeleccionadaId = computed(
  () => typeof plantillaSeleccionadaId.value,
);
const idsPlantillas = computed(() =>
  plantillas.value.map((plantilla) => plantilla.id),
);
// Mismo valor booleano que decide el v-if="marcadores.length" de las casillas.
const casillasVisibles = computed(() => marcadores.value.length > 0);

// Carga contactos, grupos y plantillas desde la base de datos.
onMounted(async () => {
  try {
    contactos.value = await invoke<Contacto[]>("listar_contactos");
    grupos.value = await invoke<Grupo[]>("listar_grupos");
    plantillas.value = await invoke<Plantilla[]>("listar_plantillas");
  } catch (e) {
    error.value = String(e);
  }
});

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

// Aplica la plantilla elegida: copia asunto y cuerpo, reinicia los valores
// de los marcadores y vuelve a rellenar los campos.
function alSeleccionarPlantilla() {
  error.value = "";
  valores.value = {};

  // Comparamos como texto: el select siempre guarda strings, pero el id de
  // la plantilla puede llegar como número desde Rust.
  const plantilla = plantillas.value.find(
    (p) => String(p.id) === String(plantillaSeleccionadaId.value),
  );

  if (!plantilla) {
    // "Sin plantilla": limpiamos los campos y los marcadores.
    asuntoBase.value = null;
    cuerpoBase.value = null;
    asunto.value = "";
    cuerpo.value = "";
    tramosAsunto = [];
    tramosCuerpo = [];
    if (esDesarrollo) {
      console.log("[Redactar] plantilla aplicada:", {
        id: null,
        nombre: null,
        marcadores: [],
      });
    }
    return;
  }

  asuntoBase.value = plantilla.asunto;
  cuerpoBase.value = plantilla.cuerpo;
  actualizarCamposDesdeMarcadores();

  if (esDesarrollo) {
    const marcadoresDetectados = [
      ...new Set([
        ...extraerMarcadores(plantilla.asunto),
        ...extraerMarcadores(plantilla.cuerpo),
      ]),
    ];
    console.log("[Redactar] plantilla aplicada:", {
      id: plantilla.id,
      nombre: plantilla.nombre,
      marcadores: marcadoresDetectados,
    });
  }
}

// Reaccionamos al valor del select con un watch (no con @change) para no
// depender del orden entre el v-model y el handler del evento change.
watch(plantillaSeleccionadaId, () => {
  alSeleccionarPlantilla();
});

// Rellena asunto y cuerpo a partir del texto base de la plantilla y de los
// valores actuales de los marcadores.
function actualizarCamposDesdeMarcadores() {
  if (asuntoBase.value === null) {
    return;
  }
  asunto.value = rellenarMarcadores(asuntoBase.value, valores.value);
  cuerpo.value = rellenarMarcadores(cuerpoBase.value ?? "", valores.value);
  tramosAsunto = [];
  tramosCuerpo = [];
}

// Cada valor de marcador insertado en asunto o cuerpo ocupa un tramo
// [inicio, fin). Así, al seguir escribiendo letra a letra en el input del
// marcador, actualizamos solo ese tramo y no letras iguales de otras palabras.
interface TramoValor {
  marcador: string;
  inicio: number;
  fin: number;
  // Texto original del marcador ({{ campo }}), para restaurarlo si se vacía.
  literal: string;
}

let tramosAsunto: TramoValor[] = [];
let tramosCuerpo: TramoValor[] = [];

// Devuelve las apariciones literales de {{marcador}} en un texto, con posiciones.
function buscarMarcadorLiteral(
  texto: string,
  marcador: string,
): { inicio: number; fin: number; literal: string }[] {
  const patron = /\{\{\s*([^{}]+?)\s*\}\}/g;
  const encontrados: { inicio: number; fin: number; literal: string }[] = [];
  for (const coincidencia of texto.matchAll(patron)) {
    if (coincidencia[1].trim() === marcador && coincidencia.index !== undefined) {
      encontrados.push({
        inicio: coincidencia.index,
        fin: coincidencia.index + coincidencia[0].length,
        literal: coincidencia[0],
      });
    }
  }
  return encontrados;
}

// Reemplaza en un campo las apariciones del marcador (literales o ya
// insertadas) por su nuevo valor y recalcula las posiciones de todos los tramos.
function aplicarValorEnCampo(
  texto: string,
  tramos: TramoValor[],
  marcador: string,
  nuevoValor: string,
): { texto: string; tramos: TramoValor[] } {
  const existentes = tramos.filter((t) => t.marcador === marcador);
  // Si el usuario ya escribió el marcador a mano, evitamos duplicarlo.
  const literales = buscarMarcadorLiteral(texto, marcador).filter(
    (c) =>
      !existentes.some((t) => c.inicio < t.fin && c.fin > t.inicio),
  );

  const objetivos = [
    ...existentes.map((t) => ({
      inicio: t.inicio,
      fin: t.fin,
      literal: t.literal,
    })),
    ...literales,
  ].sort((a, b) => a.inicio - b.inicio);

  if (objetivos.length === 0) {
    return { texto, tramos };
  }

  let salida = "";
  let cursor = 0;
  const nuevosTramos: TramoValor[] = [];
  const cambios: { inicioViejo: number; finViejo: number }[] = [];

  for (const objetivo of objetivos) {
    salida += texto.slice(cursor, objetivo.inicio);
    const inicioNuevo = salida.length;
    // Si el valor queda vacío, se restauran las llaves literales para que la
    // validación avise de que el campo sigue pendiente.
    salida += nuevoValor === "" ? objetivo.literal : nuevoValor;
    const finNuevo = salida.length;
    if (nuevoValor !== "") {
      nuevosTramos.push({
        marcador,
        inicio: inicioNuevo,
        fin: finNuevo,
        literal: objetivo.literal,
      });
    }
    cambios.push({ inicioViejo: objetivo.inicio, finViejo: objetivo.fin });
    cursor = objetivo.fin;
  }
  salida += texto.slice(cursor);

  // Reposiciona los tramos de los demás marcadores según los cambios de longitud.
  for (const tramo of tramos) {
    if (tramo.marcador === marcador) {
      continue;
    }
    const seSolapa = cambios.some(
      (c) => tramo.inicio < c.finViejo && tramo.fin > c.inicioViejo,
    );
    if (seSolapa) {
      continue;
    }
    let desplazamiento = 0;
    for (const objetivo of objetivos) {
      if (objetivo.fin <= tramo.inicio) {
        desplazamiento +=
          (nuevoValor === "" ? objetivo.literal.length : nuevoValor.length) -
          (objetivo.fin - objetivo.inicio);
      }
    }
    nuevosTramos.push({
      ...tramo,
      inicio: tramo.inicio + desplazamiento,
      fin: tramo.fin + desplazamiento,
    });
  }

  return { texto: salida, tramos: nuevosTramos };
}

// Ajusta los tramos cuando el usuario edita a mano asunto o cuerpo: los que
// quedan antes o después del cambio se conservan (desplazados si hace falta);
// si la edición toca el valor de un marcador, ese tramo se descarta.
function actualizarTramosTrasEdicion(
  tramos: TramoValor[],
  anterior: string,
  nuevo: string,
): TramoValor[] {
  if (anterior === nuevo) {
    return tramos;
  }

  // Caso frecuente: el texto nuevo añade o quita algo alrededor del anterior.
  const posicionAnterior = nuevo.indexOf(anterior);
  if (anterior !== "" && posicionAnterior !== -1) {
    return tramos.map((t) => ({
      ...t,
      inicio: t.inicio + posicionAnterior,
      fin: t.fin + posicionAnterior,
    }));
  }

  let inicioComun = 0;
  const minimo = Math.min(anterior.length, nuevo.length);
  while (inicioComun < minimo && anterior[inicioComun] === nuevo[inicioComun]) {
    inicioComun++;
  }
  let sufijoComun = 0;
  while (
    sufijoComun < anterior.length - inicioComun &&
    sufijoComun < nuevo.length - inicioComun &&
    anterior[anterior.length - 1 - sufijoComun] ===
      nuevo[nuevo.length - 1 - sufijoComun]
  ) {
    sufijoComun++;
  }
  const finViejo = anterior.length - sufijoComun;
  const delta = nuevo.length - anterior.length;

  const resultado: TramoValor[] = [];
  for (const tramo of tramos) {
    if (tramo.fin <= inicioComun) {
      resultado.push(tramo);
    } else if (tramo.inicio >= finViejo && tramo.inicio >= inicioComun) {
      resultado.push({
        ...tramo,
        inicio: tramo.inicio + delta,
        fin: tramo.fin + delta,
      });
    }
  }
  return resultado;
}

// Edición manual del asunto o del cuerpo: actualiza el texto y los tramos.
function alEditarCampo(campo: "asunto" | "cuerpo", evento: Event) {
  const elemento = evento.target as HTMLInputElement | HTMLTextAreaElement;
  const nuevoTexto = elemento.value;
  if (campo === "asunto") {
    tramosAsunto = actualizarTramosTrasEdicion(
      tramosAsunto,
      asunto.value,
      nuevoTexto,
    );
    asunto.value = nuevoTexto;
  } else {
    tramosCuerpo = actualizarTramosTrasEdicion(
      tramosCuerpo,
      cuerpo.value,
      nuevoTexto,
    );
    cuerpo.value = nuevoTexto;
  }
}

// Al escribir/cambiar el input de un marcador reemplazamos el objeto valores
// (para que Vue detecte siempre el cambio) y actualizamos SOLO ese marcador en
// asunto y cuerpo, conservando las ediciones manuales del resto del texto.
function alEscribirMarcador(marcador: string, evento: Event) {
  const input = evento.target as HTMLInputElement;
  const nuevoValor = input.value;
  const anterior = valores.value[marcador] ?? "";

  if (anterior === nuevoValor) {
    return;
  }

  valores.value = { ...valores.value, [marcador]: nuevoValor };

  const resultadoAsunto = aplicarValorEnCampo(
    asunto.value,
    tramosAsunto,
    marcador,
    nuevoValor,
  );
  asunto.value = resultadoAsunto.texto;
  tramosAsunto = resultadoAsunto.tramos;

  const resultadoCuerpo = aplicarValorEnCampo(
    cuerpo.value,
    tramosCuerpo,
    marcador,
    nuevoValor,
  );
  cuerpo.value = resultadoCuerpo.texto;
  tramosCuerpo = resultadoCuerpo.tramos;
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

// Limpia el borrador solo cuando el envío ha tenido éxito.
function limpiarFormulario() {
  destinatarios.value = [];
  contactosPorGrupo.value = new Map();
  contactoSeleccionadoId.value = "";
  grupoSeleccionadoId.value = "";
  emailManual.value = "";
  plantillaSeleccionadaId.value = "";
  asuntoBase.value = null;
  cuerpoBase.value = null;
  valores.value = {};
  asunto.value = "";
  cuerpo.value = "";
  tramosAsunto = [];
  tramosCuerpo = [];
  adjuntos.value = [];
  ocultarDestinatarios.value = true;
}

// Botón "Enviar": valida el borrador y pasa al panel de confirmación.
function prepararEnvio() {
  error.value = "";
  if (faseEnvio.value === "exito") {
    faseEnvio.value = "editando";
  }

  if (!cuentaOrigen.value) {
    error.value = "Selecciona una cuenta de origen.";
    return;
  }

  const emails = destinatariosUnicos.value;
  if (emails.length === 0) {
    error.value = "Agrega al menos un destinatario.";
    return;
  }

  if (asunto.value.trim() === "") {
    error.value = "El asunto no puede estar vacío.";
    return;
  }

  // Se valida el texto FINAL (asunto y cuerpo actuales), no el de la plantilla:
  // solo se avisa si en lo que se va a enviar todavía queda algún {{campo}}.
  const pendientes = [
    ...new Set([
      ...marcadoresPendientes(asunto.value),
      ...marcadoresPendientes(cuerpo.value),
    ]),
  ];
  if (pendientes.length > 0) {
    error.value = `Campos sin rellenar: ${pendientes.join(", ")}`;
    return;
  }

  // Llaves sin nombre de campo: {{}} o {{   }}.
  if (
    tieneMarcadoresVacios(asunto.value) ||
    tieneMarcadoresVacios(cuerpo.value)
  ) {
    error.value = "Hay llaves {{ }} sin nombre de campo";
    return;
  }

  faseEnvio.value = "confirmando";
}

// Botón "Volver a editar": vuelve al borrador intacto.
function volverAEditar() {
  if (faseEnvio.value === "enviando") {
    return;
  }
  error.value = "";
  faseEnvio.value = "editando";
}

// Botón "Confirmar y enviar": llama a Rust y limpia solo si tiene éxito.
async function confirmarEnvio() {
  if (faseEnvio.value !== "confirmando") {
    return;
  }

  const cuenta = cuentaOrigen.value;
  const emails = [...destinatariosUnicos.value];
  if (!cuenta || emails.length === 0) {
    error.value = "Faltan datos para enviar el correo.";
    faseEnvio.value = "editando";
    return;
  }

  error.value = "";
  faseEnvio.value = "enviando";

  try {
    await invoke("enviar_correo", {
      cuentaId: cuenta.id,
      destinatarios: emails,
      ocultarDestinatarios: ocultarDestinatarios.value,
      asunto: asunto.value,
      cuerpo: cuerpo.value,
      adjuntos: adjuntos.value.map((adjunto) => adjunto.ruta),
    });

    // Solo tras un envío correcto se limpia el formulario.
    limpiarFormulario();
    error.value = "";
    faseEnvio.value = "exito";
  } catch (e) {
    // Si falla, el borrador queda intacto y el error se muestra en pantalla.
    error.value = String(e);
    faseEnvio.value = "confirmando";
  }
}
</script>

<template>
  <section class="vista-redactar">
    <h2>Redactar correo</h2>

    <!-- Panel de diagnóstico temporal: solo visible en desarrollo -->
    <pre v-if="esDesarrollo" class="diagnostico">
plantillaSeleccionadaId: {{ JSON.stringify(plantillaSeleccionadaId) }} · typeof: {{ tipoPlantillaSeleccionadaId }}
plantillas.length: {{ plantillas.length }} · ids: {{ JSON.stringify(idsPlantillas) }}
asuntoBase: {{ JSON.stringify(asuntoBase) }}
cuerpoBase: {{ JSON.stringify(cuerpoBase) }}
marcadores ({{ marcadores.length }}): {{ JSON.stringify(marcadores) }}
valores: {{ JSON.stringify(valores) }}
asunto: {{ JSON.stringify(asunto) }}
cuerpo: {{ JSON.stringify(cuerpo) }}
condición casillas (v-if="marcadores.length") → {{ casillasVisibles }} (marcadores.length = {{ marcadores.length }})
    </pre>

    <!-- Mensaje de éxito visible solo tras un envío correcto -->
    <p v-if="faseEnvio === 'exito'" class="exito" role="status">
      Correo enviado correctamente.
    </p>

    <div class="formulario">
      <!-- Campos bloqueados mientras se confirma/envía para evitar dobles envíos -->
      <fieldset class="campos" :disabled="formularioBloqueado">
      <!-- Cuenta de origen: selector real o aviso si no hay cuentas -->
      <label class="campo">
        Desde
        <select v-if="props.cuentas.length" v-model="cuentaOrigenId">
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
              @click="quitarDestinatario(destinatario.clave)"
            >
              x
            </button>
          </span>
        </div>

        <div class="agregar-destinatarios">
          <!-- Agregar desde un contacto -->
          <select v-model="contactoSeleccionadoId" @change="agregarContactoSeleccionado">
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
          <select v-model="grupoSeleccionadoId" @change="agregarGrupoSeleccionado">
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

      <!-- CCO: solo aparece cuando hay más de un destinatario -->
      <template v-if="destinatariosUnicos.length > 1">
        <label class="cco">
          <input v-model="ocultarDestinatarios" type="checkbox" />
          <span>Ocultar destinatarios entre sí (CCO)</span>
        </label>
        <p class="ayuda">
          Los destinatarios irán en Cco y no verán las direcciones de los demás.
        </p>
      </template>

      <!-- Plantilla opcional -->
      <label class="campo">
        Plantilla (opcional)
        <select v-model="plantillaSeleccionadaId">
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

      <!-- Inputs para cada marcador de la plantilla elegida -->
      <div v-if="marcadores.length" class="marcadores">
        <label v-for="marcador in marcadores" :key="marcador" class="campo">
          {{ marcador }}
          <input
            :value="valores[marcador] ?? ''"
            type="text"
            :placeholder="marcador"
            @input="alEscribirMarcador(marcador, $event)"
            @change="alEscribirMarcador(marcador, $event)"
          />
        </label>
      </div>

      <!-- Asunto y cuerpo editables a mano -->
      <label class="campo">
        Asunto
        <input
          :value="asunto"
          type="text"
          placeholder="Asunto del correo"
          @input="alEditarCampo('asunto', $event)"
        />
      </label>

      <label class="campo">
        Cuerpo
        <textarea
          :value="cuerpo"
          rows="8"
          placeholder="Escribe el cuerpo del correo"
          @input="alEditarCampo('cuerpo', $event)"
        ></textarea>
      </label>

      <!-- Adjuntos: solo guardamos la lista de rutas elegidas -->
      <div class="campo adjuntos">
        <div class="cabecera-adjuntos">
          <span>Adjuntos</span>
          <button type="button" class="btn-adjuntar" @click="adjuntarArchivos">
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
      </fieldset>

      <p v-if="error" class="error">{{ error }}</p>

      <div v-if="faseEnvio === 'editando' || faseEnvio === 'exito'" class="acciones">
        <!-- Sin cuentas conectadas no se puede enviar -->
        <button
          type="button"
          class="btn-enviar"
          :disabled="props.cuentas.length === 0"
          @click="prepararEnvio"
        >
          Enviar
        </button>
      </div>

      <!-- Confirmación en pantalla antes de enviar de verdad -->
      <div
        v-if="faseEnvio === 'confirmando' || faseEnvio === 'enviando'"
        class="confirmacion"
      >
        <h3>Confirmar envío</h3>
        <p>
          <strong>Cuenta de origen:</strong>
          {{ cuentaOrigen?.email }} ({{ cuentaOrigen?.proveedor }})
        </p>
        <div class="resumen-destinatarios">
          <strong>Destinatarios:</strong> {{ destinatariosUnicos.length }}
          <details class="detalle-confirmacion">
            <summary>Ver lista de destinatarios</summary>
            <ul class="lista-emails">
              <li v-for="email in destinatariosUnicos" :key="email">{{ email }}</li>
            </ul>
          </details>
        </div>
        <p v-if="ocultarDestinatarios && destinatariosUnicos.length > 1" class="nota">
          Los destinatarios se enviarán en Cco (ocultos entre sí).
        </p>
        <p><strong>Asunto:</strong> {{ asunto }}</p>
        <p>
          <strong>Adjuntos:</strong> {{ adjuntos.length }}
          ({{ formatearTamano(tamanoTotalAdjuntos) }})
        </p>

        <div class="acciones">
          <button
            type="button"
            class="btn-enviar"
            :disabled="faseEnvio === 'enviando'"
            @click="confirmarEnvio"
          >
            {{ faseEnvio === "enviando" ? "Enviando…" : "Confirmar y enviar" }}
          </button>
          <button
            type="button"
            :disabled="faseEnvio === 'enviando'"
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

.campos {
  display: flex;
  flex-direction: column;
  gap: 0.9rem;
  margin: 0;
  padding: 0;
  border: none;
  min-width: 0;
}

.campos:disabled {
  opacity: 0.7;
}

.cco {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  font-size: 0.9rem;
  font-weight: 600;
  cursor: pointer;
}

.cco input {
  width: 1rem;
  height: 1rem;
  accent-color: #646cff;
}

.ayuda {
  margin: -0.5rem 0 0;
  font-size: 0.8rem;
  opacity: 0.75;
}

.diagnostico {
  margin: 0 0 0.9rem;
  padding: 0.5rem 0.75rem;
  border: 1px dashed #c27a00;
  border-radius: 6px;
  font-family: ui-monospace, SFMono-Regular, Consolas, "Liberation Mono", Menlo,
    monospace;
  font-size: 0.75rem;
  white-space: pre-wrap;
}

.exito {
  margin: 0 0 0.9rem;
  padding: 0.6rem 0.8rem;
  border: 1px solid #1e8e3e;
  border-radius: 6px;
  color: #1e8e3e;
  font-weight: 600;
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

.marcadores {
  display: flex;
  flex-wrap: wrap;
  gap: 0.75rem;
}

.marcadores .campo {
  flex: 1 1 180px;
}

.acciones {
  display: flex;
  gap: 0.5rem;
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

.confirmacion {
  padding: 0.75rem 1rem;
  border: 1px solid #646cff;
  border-radius: 6px;
}

.confirmacion p,
.confirmacion .resumen-destinatarios {
  margin: 0 0 0.5rem;
}

.confirmacion .acciones button:not(.btn-enviar) {
  padding: 0.55rem 1rem;
  border: 1px solid #c0c0c0;
  border-radius: 6px;
  cursor: pointer;
  font: inherit;
  color: inherit;
  background-color: transparent;
}

.confirmacion .acciones button:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.detalle-confirmacion {
  display: inline-block;
  margin-left: 0.35rem;
  font-weight: 400;
}

.detalle-confirmacion summary {
  cursor: pointer;
}

.lista-emails {
  margin: 0.25rem 0 0;
  padding-left: 1.25rem;
}

.nota {
  font-size: 0.85rem;
  opacity: 0.8;
}
</style>
