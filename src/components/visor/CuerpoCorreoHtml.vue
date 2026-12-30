<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from "vue";
import {
  construirSrcdoc,
  detectarImagenesRemotas,
} from "../../utils/correoHtml";

// Cuerpo HTML presentacional: iframe sandbox con srcdoc y CSP restrictiva,
// aviso de imágenes bloqueadas, altura ajustada y listeners internos.
const props = defineProps<{
  htmlSaneado: string;
  cargarImagenesRemotas: boolean;
  permitirImagenesRemotas: boolean;
}>();

const emit = defineEmits<{
  abrirEnlace: [href: string];
  volver: [];
  mostrarImagenes: [];
}>();

// Altura del iframe ajustada al contenido para que el scroll sea el del visor.
const altoIframe = ref(120);
const iframeRef = ref<HTMLIFrameElement | null>(null);
let observadorTamano: ResizeObserver | null = null;

// Solo se avisa/bloquea cuando el ajuste global está desactivado y el usuario
// no ha pulsado "Mostrar imágenes de este correo".
const imagenesRemotasBloqueadas = computed(
  () =>
    !props.cargarImagenesRemotas &&
    detectarImagenesRemotas(props.htmlSaneado) &&
    !props.permitirImagenesRemotas,
);

// Permite imágenes https solo cuando el ajuste global está activo o se permitió
// para este correo; http: nunca se permite.
const srcdoc = computed(() =>
  construirSrcdoc(
    props.htmlSaneado,
    props.cargarImagenesRemotas || props.permitirImagenesRemotas,
  ),
);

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
    emit("abrirEnlace", href);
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

onBeforeUnmount(() => {
  observadorTamano?.disconnect();
});
</script>

<template>
  <div v-if="imagenesRemotasBloqueadas" class="aviso-imagenes">
    <span>Se bloquearon las imágenes remotas para proteger tu privacidad</span>
    <button type="button" @click="emit('mostrarImagenes')">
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

<style scoped>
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
</style>
