<script setup lang="ts">
import { ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";

// Estructura del componente:
// - Recibe por props el valor actual de "cargar_imagenes_remotas" desde App.vue.
// - Guarda cada cambio en SQLite con guardar_ajuste y avisa al padre con un emit.

const props = defineProps<{
  cargarImagenesRemotas: boolean;
}>();

// Emits: avisa a App.vue del nuevo valor ya guardado.
const emit = defineEmits<{
  actualizar: [valor: boolean];
}>();

// Copia local del interruptor para reflejar cambios y revertir si falla.
const valor = ref(props.cargarImagenesRemotas);
const guardando = ref(false);
const error = ref("");

// Mantiene el interruptor sincronizado si App.vue cambia el ajuste.
watch(
  () => props.cargarImagenesRemotas,
  (nuevo) => {
    valor.value = nuevo;
  },
);

// Al cambiar el interruptor, guarda en Rust; solo emite si el guardado va bien.
async function alCambiar(evento: Event) {
  const input = evento.target as HTMLInputElement;
  const nuevo = input.checked;
  error.value = "";
  guardando.value = true;

  try {
    await invoke("guardar_ajuste", {
      clave: "cargar_imagenes_remotas",
      valor: nuevo ? "true" : "false",
    });
    valor.value = nuevo;
    emit("actualizar", nuevo);
  } catch (e) {
    error.value = String(e);
    // Si falla, el interruptor vuelve al valor anterior.
    valor.value = props.cargarImagenesRemotas;
  } finally {
    guardando.value = false;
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
          :checked="valor"
          :disabled="guardando"
          @change="alCambiar"
        />
        <span>Cargar imágenes remotas en los correos</span>
      </label>

      <p class="ayuda">
        Algunos remitentes usan imágenes invisibles para saber si abriste un correo,
        cuándo y desde qué conexión. Si lo desactivas, las imágenes se bloquean y
        puedes mostrarlas correo por correo.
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

.error {
  margin: 0.75rem 0 0;
  color: #d33a3a;
  font-weight: 600;
}
</style>
