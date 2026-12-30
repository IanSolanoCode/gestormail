<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import type { Correo, CorreoCompleto } from "../types";
import { obtenerUrlEnlacePermitido, sanearHtmlCorreo } from "../utils/correoHtml";
import CabeceraCorreo from "./visor/CabeceraCorreo.vue";
import AdjuntosLista from "./visor/AdjuntosLista.vue";
import CuerpoCorreoHtml from "./visor/CuerpoCorreoHtml.vue";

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

// Limpia el estado al cambiar de correo o quedarse sin selección.
function limpiar() {
  completo.value = null;
  cargando.value = false;
  error.value = "";
  errorEnlace.value = "";
  errorLeido.value = "";
  permitirImagenesRemotas.value = false;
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

// --- HTML seguro ---

// Limpia el HTML del correo con la configuración restrictiva de correoHtml.ts.
const htmlLimpiado = computed(() =>
  sanearHtmlCorreo(completo.value?.html ?? ""),
);

// Permite imágenes https solo para este correo mientras el visor siga abierto.
function mostrarImagenesRemotas() {
  permitirImagenesRemotas.value = true;
}

// Abre un enlace externo solo si es http, https o mailto.
async function abrirEnlaceSeguro(href: string) {
  const url = obtenerUrlEnlacePermitido(href);
  if (!url) {
    return;
  }

  try {
    await openUrl(url);
  } catch {
    errorEnlace.value = "No se pudo abrir el enlace en el navegador.";
  }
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
      <CabeceraCorreo
        :correo="correo"
        :para="completo?.para ?? []"
        :cc="completo?.cc ?? []"
      />

      <hr class="separador" />

      <p v-if="cargando" class="vacio">Cargando…</p>
      <p v-else-if="error" class="error">{{ error }}</p>

      <template v-else-if="completo">
        <p v-if="errorEnlace" class="error">{{ errorEnlace }}</p>

        <!-- Cuerpo: HTML saneado en iframe o texto plano como texto -->
        <template v-if="completo.html">
          <CuerpoCorreoHtml
            :html-saneado="htmlLimpiado"
            :cargar-imagenes-remotas="cargarImagenesRemotas"
            :permitir-imagenes-remotas="permitirImagenesRemotas"
            @abrir-enlace="abrirEnlaceSeguro"
            @volver="emit('volver')"
            @mostrar-imagenes="mostrarImagenesRemotas"
          />
        </template>

        <pre v-else class="texto-plano">{{ completo.textoPlano ?? "" }}</pre>

        <!-- Adjuntos: solo metadatos, sin descarga todavía -->
        <AdjuntosLista :adjuntos="completo.adjuntos" />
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

.separador {
  border: none;
  border-top: 1px solid #d0d0d0;
  margin: 1rem 0;
}

.texto-plano {
  margin: 0;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  font: inherit;
  line-height: 1.6;
}

.error {
  color: #d33a3a;
  font-weight: 600;
}

.vacio {
  opacity: 0.6;
}
</style>
