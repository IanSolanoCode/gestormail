<script setup lang="ts">
import { onMounted, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";

// Estructura del componente:
// - Recibe por props los valores actuales de los dos ajustes y la versión de
//   recarga desde App.vue.
// - Al entrar o pulsar de nuevo Ajustes vuelve a leer los ajustes de SQLite.
// - Guarda cada cambio en SQLite con guardar_ajuste y avisa al padre con emits.

const props = defineProps<{
  cargarImagenesRemotas: boolean;
  marcarLeidoAlAbrir: boolean;
  versionRecarga: number;
}>();

// Emits: avisan a App.vue del nuevo valor ya guardado de cada ajuste.
const emit = defineEmits<{
  actualizar: [valor: boolean];
  actualizarMarcarLeido: [valor: boolean];
}>();

// Copias locales de los interruptores para reflejar cambios y revertir si falla.
const valorImagenes = ref(props.cargarImagenesRemotas);
const valorMarcarLeido = ref(props.marcarLeidoAlAbrir);
const guardandoImagenes = ref(false);
const guardandoMarcarLeido = ref(false);
const error = ref("");
// Marca de versión local para ignorar respuestas atrasadas.
let versionCarga = 0;

// Lee de nuevo ambos ajustes desde Rust y sincroniza con App.vue.
async function recargarAjustes() {
  if (guardandoImagenes.value || guardandoMarcarLeido.value) {
    return;
  }
  const solicitud = ++versionCarga;
  try {
    const [imagenes, marcarLeido] = await Promise.all([
      invoke<string | null>("obtener_ajuste", {
        clave: "cargar_imagenes_remotas",
      }),
      invoke<string | null>("obtener_ajuste", {
        clave: "marcar_leido_al_abrir",
      }),
    ]);
    if (solicitud !== versionCarga) {
      return;
    }
    const nuevoImagenes =
      imagenes === "true"
        ? true
        : imagenes === "false"
          ? false
          : props.cargarImagenesRemotas;
    const nuevoMarcar =
      marcarLeido === "true"
        ? true
        : marcarLeido === "false"
          ? false
          : props.marcarLeidoAlAbrir;
    valorImagenes.value = nuevoImagenes;
    valorMarcarLeido.value = nuevoMarcar;
    error.value = "";
    emit("actualizar", nuevoImagenes);
    emit("actualizarMarcarLeido", nuevoMarcar);
  } catch (e) {
    if (solicitud === versionCarga) {
      error.value = String(e);
    }
  }
}

onMounted(() => {
  void recargarAjustes();
});

watch(
  () => props.versionRecarga,
  () => {
    void recargarAjustes();
  },
);

// Mantienen los interruptores sincronizados si App.vue cambia los ajustes.
watch(
  () => props.cargarImagenesRemotas,
  (nuevo) => {
    valorImagenes.value = nuevo;
  },
);
watch(
  () => props.marcarLeidoAlAbrir,
  (nuevo) => {
    valorMarcarLeido.value = nuevo;
  },
);

// Guarda el ajuste de imágenes remotas; si falla revierte el interruptor.
async function alCambiarImagenes(evento: Event) {
  const input = evento.target as HTMLInputElement;
  const nuevo = input.checked;
  versionCarga++;
  error.value = "";
  guardandoImagenes.value = true;

  try {
    await invoke("guardar_ajuste", {
      clave: "cargar_imagenes_remotas",
      valor: nuevo ? "true" : "false",
    });
    valorImagenes.value = nuevo;
    emit("actualizar", nuevo);
  } catch (e) {
    error.value = String(e);
    valorImagenes.value = props.cargarImagenesRemotas;
  } finally {
    guardandoImagenes.value = false;
  }
}

// Guarda el ajuste de marcar como leído al abrir; si falla revierte.
async function alCambiarMarcarLeido(evento: Event) {
  const input = evento.target as HTMLInputElement;
  const nuevo = input.checked;
  versionCarga++;
  error.value = "";
  guardandoMarcarLeido.value = true;

  try {
    await invoke("guardar_ajuste", {
      clave: "marcar_leido_al_abrir",
      valor: nuevo ? "true" : "false",
    });
    valorMarcarLeido.value = nuevo;
    emit("actualizarMarcarLeido", nuevo);
  } catch (e) {
    error.value = String(e);
    valorMarcarLeido.value = props.marcarLeidoAlAbrir;
  } finally {
    guardandoMarcarLeido.value = false;
  }
}
</script>

<template>
  <section class="vista-ajustes">
    <h2>Ajustes</h2>

    <div class="panel">
      <h3>Privacidad</h3>

      <label class="interruptor">
        <input
          type="checkbox"
          :checked="valorImagenes"
          :disabled="guardandoImagenes"
          @change="alCambiarImagenes"
        />
        <span>Cargar imágenes remotas en los correos</span>
      </label>

      <p class="ayuda">
        Algunos remitentes usan imágenes invisibles para saber si abriste un correo,
        cuándo y desde qué conexión. Si lo desactivas, las imágenes se bloquean y
        puedes mostrarlas correo por correo.
      </p>

      <hr class="separador" />

      <label class="interruptor">
        <input
          type="checkbox"
          :checked="valorMarcarLeido"
          :disabled="guardandoMarcarLeido"
          @change="alCambiarMarcarLeido"
        />
        <span>Marcar como leído al abrir un correo</span>
      </label>

      <p class="ayuda">
        Si está activo, al abrir un correo se marcará como leído en Gmail.
        Si lo desactivas, podrás marcarlo tú desde el visor.
      </p>

      <p v-if="error" class="error">{{ error }}</p>
    </div>
  </section>
</template>

<style scoped>
.vista-ajustes {
  grid-column: 2 / -1;
  padding: 1rem 1.5rem;
  overflow-y: auto;
}

h2 {
  margin: 0 0 1rem;
  font-size: 1.1rem;
}

.panel {
  max-width: 640px;
  padding: 1rem 1.25rem;
  border: 1px solid #d0d0d0;
  border-radius: 6px;
}

h3 {
  margin: 0 0 0.75rem;
  font-size: 1rem;
}

.interruptor {
  display: flex;
  align-items: center;
  gap: 0.6rem;
  font-weight: 600;
  cursor: pointer;
}

.interruptor input {
  width: 1.1rem;
  height: 1.1rem;
  accent-color: #646cff;
  cursor: pointer;
}

.interruptor input:disabled {
  cursor: wait;
}

.ayuda {
  margin: 0.6rem 0 0;
  font-size: 0.85rem;
  opacity: 0.8;
  line-height: 1.5;
}

.separador {
  border: none;
  border-top: 1px solid #d0d0d0;
  margin: 1rem 0;
}

.error {
  margin: 0.75rem 0 0;
  color: #d33a3a;
  font-weight: 600;
}
</style>
