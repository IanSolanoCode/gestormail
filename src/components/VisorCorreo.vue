<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import DOMPurify from "dompurify";
import type { Correo, CorreoCompleto } from "../types";

// Estructura del componente:
// - Recibe el correo seleccionado (cabecera de la lista) y la cuenta activa.
// - Pide el contenido completo con obtener_correo y lo muestra de forma segura:
//   nunca usa v-html; el HTML se limpia con DOMPurify y se pinta en un
//   <iframe sandbox="allow-same-origin" srcdoc="..."> con CSP restrictiva.

const props = defineProps<{
  correo: Correo | null;
  cuentaId: number | null;
  // Ruta IMAP original de la carpeta activa (no siempre es INBOX).
  rutaImap: string;
  // Ajuste global: si es true, la CSP permite https: desde el inicio.
  cargarImagenesRemotas: boolean;
  // Ajuste global: marcar como leído al cargar bien el contenido.
  marcarLeidoAlAbrir: boolean;
}>();

// Emits hacia App.vue: volver a la lista, acciones optimistas y aviso de leído.
const emit = defineEmits<{
  volver: [];
  alternarFavorito: [];
  marcarNoLeido: [];
  correoLeido: [info: { cuentaId: number; rutaImap: string; uid: number }];
}>();

const completo = ref<CorreoCompleto | null>(null);
const cargando = ref(false);
const error = ref("");
const errorEnlace = ref("");
const errorLeido = ref("");

// Si el usuario permite imágenes remotas SOLO para este correo (no se recuerda).
const permitirImagenesRemotas = ref(false);

// Altura del iframe ajustada al contenido para que el scroll sea el del visor.
const altoIframe = ref(120);
const iframeRef = ref<HTMLIFrameElement | null>(null);
let observadorTamano: ResizeObserver | null = null;

// Limpia el estado al cambiar de correo o quedarse sin selección.
function limpiar() {
  completo.value = null;
  cargando.value = false;
  error.value = "";
  errorEnlace.value = "";
  errorLeido.value = "";
  permitirImagenesRemotas.value = false;
  altoIframe.value = 120;
  observadorTamano?.disconnect();
  observadorTamano = null;
}

// Pide el correo a Rust usando la ruta de la carpeta activa e ignora
// respuestas atrasadas comparando uid, cuenta y carpeta.
async function cargarCorreo(uid: number, cuentaId: number, rutaImap: string) {
  completo.value = null;
  cargando.value = true;
  error.value = "";
  errorEnlace.value = "";
  errorLeido.value = "";
  permitirImagenesRemotas.value = false;
  altoIframe.value = 120;

  try {
    const datos = await invoke<CorreoCompleto>("obtener_correo", {
      cuentaId,
      rutaImap,
      uid,
    });

    // Si mientras tanto cambió el correo, la cuenta o la carpeta, ignoramos.
    if (
      props.correo?.uid !== uid ||
      props.cuentaId !== cuentaId ||
      props.rutaImap !== rutaImap
    ) {
      return;
    }
    completo.value = datos;

    // Solo si el contenido cargó bien, el ajuste está activo, el correo no
    // estaba leído y sigue siendo el seleccionado, lo marcamos como leído.
    if (
      props.marcarLeidoAlAbrir &&
      props.correo &&
      !props.correo.leido &&
      props.correo.uid === uid &&
      props.cuentaId === cuentaId &&
      props.rutaImap === rutaImap
    ) {
      void marcarLeidoAutomatico(uid, cuentaId, rutaImap);
    }
  } catch (e) {
    if (
      props.correo?.uid !== uid ||
      props.cuentaId !== cuentaId ||
      props.rutaImap !== rutaImap
    ) {
      return;
    }
    error.value = String(e);
  } finally {
    if (
      props.correo?.uid === uid &&
      props.cuentaId === cuentaId &&
      props.rutaImap === rutaImap
    ) {
      cargando.value = false;
    }
  }
}

// Marca el correo como leído en Gmail tras cargar el contenido y avisa al
// padre para actualizar la lista y los contadores. No hace nada si falla la
// carga (se llama solo tras éxito) y muestra un error discreto si Gmail rechaza.
async function marcarLeidoAutomatico(
  uid: number,
  cuentaId: number,
  rutaImap: string,
) {
  try {
    await invoke("marcar_leido", { cuentaId, rutaImap, uid, leido: true });
    emit("correoLeido", { cuentaId, rutaImap, uid });
  } catch (e) {
    if (
      props.correo?.uid === uid &&
      props.cuentaId === cuentaId &&
      props.rutaImap === rutaImap
    ) {
      errorLeido.value = String(e);
    }
  }
}

// Al cambiar la selección, la cuenta o la carpeta activa, cargamos o limpiamos.
watch(
  [() => props.correo?.uid ?? null, () => props.cuentaId, () => props.rutaImap],
  ([uid, cuentaId, rutaImap]) => {
    if (uid === null || cuentaId === null) {
      limpiar();
      return;
    }
    cargarCorreo(uid, cuentaId, rutaImap);
  },
  { immediate: true },
);

onBeforeUnmount(() => {
  observadorTamano?.disconnect();
});

// --- HTML seguro ---

// Limpia el HTML del correo: sin scripts, formularios, iframes ni objetos y
// solo permite enlaces/recursos http, https, mailto y data:image.
const htmlLimpiado = computed(() => {
  const html = completo.value?.html;
  if (!html) {
    return "";
  }

  return DOMPurify.sanitize(html, {
    FORBID_TAGS: [
      "script",
      "form",
      "iframe",
      "object",
      "embed",
      "applet",
      "input",
      "button",
      "select",
      "textarea",
      "option",
      "base",
      "meta",
      "link",
    ],
    FORBID_ATTR: ["srcset"],
    ALLOWED_URI_REGEXP: /^(?:(?:https?|mailto):|data:image\/)/i,
    ALLOW_DATA_ATTR: false,
  }) as string;
});

// Detecta imágenes remotas (http, https o //) en el HTML ya saneado.
function esUrlRemota(valor: string): boolean {
  const url = valor.trim();
  return /^(https?:)?\/\//i.test(url);
}

const hayImagenesRemotas = computed(() => {
  if (!htmlLimpiado.value) {
    return false;
  }
  // DOMParser no ejecuta scripts ni carga recursos del HTML parseado.
  const doc = new DOMParser().parseFromString(htmlLimpiado.value, "text/html");
  const imagenes = Array.from(doc.querySelectorAll("img"));
  return imagenes.some((img) => esUrlRemota(img.getAttribute("src") ?? ""));
});

// Solo se avisa/bloquea cuando el ajuste global está desactivado y el usuario
// no ha pulsado "Mostrar imágenes de este correo".
const imagenesRemotasBloqueadas = computed(
  () =>
    !props.cargarImagenesRemotas &&
    hayImagenesRemotas.value &&
    !permitirImagenesRemotas.value,
);

// Permite imágenes https solo para este correo mientras el visor siga abierto.
function mostrarImagenesRemotas() {
  permitirImagenesRemotas.value = true;
}

// CSP dentro del iframe: default-src 'none' siempre; si el ajuste global está
// activo o se permitió para este correo, img-src admite data: y https: (nunca http).
const csp = computed(() =>
  props.cargarImagenesRemotas || permitirImagenesRemotas.value
    ? "default-src 'none'; img-src data: https:; style-src 'unsafe-inline'"
    : "default-src 'none'; img-src data:; style-src 'unsafe-inline'",
);

// Documento que se carga en el iframe con srcdoc.
const srcdoc = computed(
  () =>
    `<!doctype html><html><head><meta charset="utf-8">` +
    `<meta http-equiv="Content-Security-Policy" content="${csp.value}">` +
    `<style>html,body{margin:0;padding:0;}body{font-family:system-ui,sans-serif;line-height:1.5;overflow-wrap:anywhere;}` +
    `img{max-width:100%;height:auto;}a{color:#4f57e8;}table{max-width:100%;}pre{white-space:pre-wrap;}</style>` +
    `</head><body>${htmlLimpiado.value}</body></html>`,
);

// --- Altura del iframe y enlaces ---

function ajustarAltura() {
  const doc = iframeRef.value?.contentDocument;
  if (!doc) {
    return;
  }
  const alto = Math.max(
    doc.documentElement?.scrollHeight ?? 0,
    doc.body?.scrollHeight ?? 0,
  );
  altoIframe.value = Math.max(60, alto);
}

// Abre un enlace externo solo si es http, https o mailto.
async function abrirEnlaceSeguro(href: string) {
  let url: URL;
  try {
    url = new URL(href);
  } catch {
    return;
  }

  const protocolo = url.protocol.toLowerCase();
  if (protocolo !== "http:" && protocolo !== "https:" && protocolo !== "mailto:") {
    return;
  }

  try {
    await openUrl(url.toString());
  } catch {
    errorEnlace.value = "No se pudo abrir el enlace en el navegador.";
  }
}

// Esc dentro del iframe (si el foco está ahí) también vuelve a la lista.
function manejarTeclaEnIframe(evento: KeyboardEvent) {
  if (evento.key === "Escape") {
    evento.preventDefault();
    emit("volver");
  }
}

// Listener de clics dentro del iframe (permitido por allow-same-origin).
function manejarClicEnIframe(evento: MouseEvent) {
  const objetivo = evento.target as Element | null;
  const enlace = objetivo?.closest?.("a");
  if (!enlace) {
    return;
  }
  evento.preventDefault();
  evento.stopPropagation();
  const href = enlace.getAttribute("href");
  if (href) {
    abrirEnlaceSeguro(href);
  }
}

// Al cargar el srcdoc: ajustamos altura, observamos cambios y enlazamos clics.
function alCargarIframe() {
  const iframe = iframeRef.value;
  const doc = iframe?.contentDocument;
  if (!iframe || !doc) {
    return;
  }

  ajustarAltura();
  doc.addEventListener("click", manejarClicEnIframe, true);
  doc.addEventListener("keydown", manejarTeclaEnIframe, true);

  // Reajustamos cuando terminen de cargar las imágenes (si se permitieron).
  doc.querySelectorAll("img").forEach((img) => {
    if (!img.complete) {
      img.addEventListener("load", ajustarAltura, { once: true });
    }
  });

  observadorTamano?.disconnect();
  if (typeof ResizeObserver !== "undefined" && doc.body) {
    observadorTamano = new ResizeObserver(() => ajustarAltura());
    observadorTamano.observe(doc.body);
  }
}

// --- Formatos ---

function formatearFechaLarga(fecha: string): string {
  if (!fecha) {
    return "";
  }
  const valor = new Date(fecha);
  if (Number.isNaN(valor.getTime())) {
    return fecha;
  }
  return valor.toLocaleString("es-ES", {
    dateStyle: "long",
    timeStyle: "short",
  });
}

function formatearTamano(bytes: number): string {
  if (bytes < 1024) {
    return `${bytes} B`;
  }
  if (bytes < 1024 * 1024) {
    return `${(bytes / 1024).toFixed(1)} KB`;
  }
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}
</script>

<template>
  <section class="visor">
    <!-- Sin correo seleccionado -->
    <p v-if="!correo" class="vacio">Selecciona un correo para leerlo.</p>

    <template v-else>
      <!-- Barra superior: flecha para volver y asunto del correo -->
      <div class="barra-volver">
        <button
          type="button"
          class="btn-volver"
          aria-label="Volver a la bandeja"
          title="Volver a la bandeja"
          @click="emit('volver')"
        >
          ←
        </button>
        <span class="asunto-barra">{{ correo.asunto }}</span>

        <!-- Acciones del correo abierto -->
        <div class="barra-acciones">
          <button
            type="button"
            class="btn-estrella"
            :class="{ llena: correo.favorito }"
            :aria-label="
              correo.favorito ? 'Quitar de destacados' : 'Añadir a destacados'
            "
            :title="
              correo.favorito ? 'Quitar de destacados' : 'Añadir a destacados'
            "
            @click="emit('alternarFavorito')"
          >
            {{ correo.favorito ? "★" : "☆" }}
          </button>
          <button
            type="button"
            class="btn-no-leido"
            aria-label="Marcar como no leído"
            @click="emit('marcarNoLeido')"
          >
            Marcar como no leído
          </button>
        </div>
      </div>

      <p v-if="errorLeido" class="error">{{ errorLeido }}</p>

    <article class="contenido">
      <header class="cabecera">
        <h2 class="asunto">{{ correo.asunto }}</h2>
        <p class="campo">
          <strong>De:</strong> {{ correo.remitente }}
          <span v-if="correo.remitenteEmail">&lt;{{ correo.remitenteEmail }}&gt;</span>
        </p>
        <p class="campo">
          <strong>Para:</strong>
          {{ completo && completo.para.length ? completo.para.join(", ") : "—" }}
        </p>
        <p class="campo">
          <strong>Cc:</strong>
          {{ completo && completo.cc.length ? completo.cc.join(", ") : "—" }}
        </p>
        <p class="campo">
          <strong>Fecha:</strong> {{ formatearFechaLarga(correo.fecha) }}
        </p>
      </header>

      <hr class="separador" />

      <p v-if="cargando" class="vacio">Cargando…</p>
      <p v-else-if="error" class="error">{{ error }}</p>

      <template v-else-if="completo">
        <p v-if="errorEnlace" class="error">{{ errorEnlace }}</p>

        <!-- Cuerpo: HTML saneado en iframe o texto plano como texto -->
        <template v-if="completo.html">
          <div v-if="imagenesRemotasBloqueadas" class="aviso-imagenes">
            <span>Se bloquearon las imágenes remotas para proteger tu privacidad</span>
            <button type="button" @click="mostrarImagenesRemotas">
              Mostrar imágenes de este correo
            </button>
          </div>

          <iframe
            ref="iframeRef"
            class="cuerpo-html"
            title="Contenido del correo"
            sandbox="allow-same-origin"
            :srcdoc="srcdoc"
            :style="{ height: altoIframe + 'px' }"
            @load="alCargarIframe"
          ></iframe>
        </template>

        <pre v-else class="texto-plano">{{ completo.textoPlano ?? "" }}</pre>

        <!-- Adjuntos: solo metadatos, sin descarga todavía -->
        <section v-if="completo.adjuntos.length" class="adjuntos">
          <h3>Adjuntos ({{ completo.adjuntos.length }})</h3>
          <ul class="lista-adjuntos">
            <li
              v-for="(adjunto, indice) in completo.adjuntos"
              :key="indice"
              class="adjunto"
            >
              <span class="adjunto-nombre">{{ adjunto.nombre }}</span>
              <span class="adjunto-tamano">
                {{ formatearTamano(adjunto.tamano) }}
              </span>
            </li>
          </ul>
          <p class="nota">Descarga disponible próximamente</p>
        </section>
      </template>
    </article>
    </template>
  </section>
</template>

<style scoped>
.visor {
  grid-column: 2 / -1;
  padding: 1rem 1.5rem;
  overflow-y: auto;
}

.barra-volver {
  display: flex;
  align-items: center;
  gap: 0.6rem;
  margin-bottom: 1rem;
  padding-bottom: 0.6rem;
  border-bottom: 1px solid #d0d0d0;
}

.btn-volver {
  flex-shrink: 0;
  width: 2rem;
  height: 2rem;
  border: 1px solid #c0c0c0;
  border-radius: 6px;
  cursor: pointer;
  font: inherit;
  font-size: 1.1rem;
  line-height: 1;
  color: inherit;
  background-color: transparent;
}

.btn-volver:hover {
  background-color: rgba(100, 108, 255, 0.12);
}

.asunto-barra {
  flex: 1;
  min-width: 0;
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.barra-acciones {
  display: flex;
  align-items: center;
  gap: 0.4rem;
  flex-shrink: 0;
}

.btn-estrella {
  width: 2rem;
  height: 2rem;
  border: 1px solid #c0c0c0;
  border-radius: 6px;
  cursor: pointer;
  font: inherit;
  font-size: 1rem;
  line-height: 1;
  color: #b0b0b0;
  background-color: transparent;
}

.btn-estrella.llena {
  color: #e0a800;
}

.btn-estrella:hover,
.btn-no-leido:hover {
  background-color: rgba(100, 108, 255, 0.12);
}

.btn-no-leido {
  padding: 0.4rem 0.7rem;
  border: 1px solid #c0c0c0;
  border-radius: 6px;
  cursor: pointer;
  font: inherit;
  font-size: 0.8rem;
  font-weight: 600;
  color: inherit;
  background-color: transparent;
  white-space: nowrap;
}

.cabecera {
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
}

.asunto {
  margin: 0 0 0.5rem;
  font-size: 1.15rem;
}

.campo {
  margin: 0;
}

.separador {
  border: none;
  border-top: 1px solid #d0d0d0;
  margin: 1rem 0;
}

.aviso-imagenes {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.75rem;
  flex-wrap: wrap;
  padding: 0.6rem 0.75rem;
  margin-bottom: 0.75rem;
  border: 1px solid #c27a00;
  border-radius: 6px;
  font-size: 0.85rem;
}

.aviso-imagenes button {
  padding: 0.35rem 0.75rem;
  border: 1px solid #646cff;
  border-radius: 6px;
  cursor: pointer;
  font: inherit;
  font-weight: 600;
  color: inherit;
  background-color: transparent;
}

.aviso-imagenes button:hover {
  background-color: rgba(100, 108, 255, 0.12);
}

.cuerpo-html {
  display: block;
  width: 100%;
  border: none;
}

.texto-plano {
  margin: 0;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  font: inherit;
  line-height: 1.6;
}

.adjuntos {
  margin-top: 1.25rem;
  padding-top: 0.75rem;
  border-top: 1px solid #d0d0d0;
}

.adjuntos h3 {
  margin: 0 0 0.5rem;
  font-size: 0.95rem;
}

.lista-adjuntos {
  list-style: none;
  margin: 0;
  padding: 0;
}

.adjunto {
  display: flex;
  justify-content: space-between;
  gap: 0.75rem;
  padding: 0.35rem 0;
  font-size: 0.9rem;
}

.adjunto-nombre {
  overflow-wrap: anywhere;
}

.adjunto-tamano {
  opacity: 0.7;
  white-space: nowrap;
}

.nota {
  margin: 0.5rem 0 0;
  font-size: 0.8rem;
  opacity: 0.7;
}

.error {
  color: #d33a3a;
  font-weight: 600;
}

.vacio {
  opacity: 0.6;
}
</style>
