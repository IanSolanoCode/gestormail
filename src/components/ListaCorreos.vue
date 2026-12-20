<script setup lang="ts">
import type { Correo } from "../types";

// Estructura del componente:
// - Recibe por props la lista de correos y el id del correo seleccionado.
// - Emite "seleccionar" cuando el usuario hace clic en una fila, para que
//   App.vue se entere y actualice el correo que se muestra en el visor.

const props = defineProps<{
  correos: Correo[];
  correoSeleccionadoId: number | null;
}>();

// Emits: eventos que este componente lanza hacia arriba (al padre).
// El padre los escucha con @seleccionar="..."
const emit = defineEmits<{
  seleccionar: [correo: Correo];
}>();

// Al hacer clic en una fila avisamos al padre con el correo elegido.
function seleccionar(correo: Correo) {
  emit("seleccionar", correo);
}
</script>

<template>
  <section class="lista-correos">
    <h2>Bandeja de entrada</h2>

    <ul class="lista">
      <!-- v-for crea una fila por cada correo recibido por props -->
      <li
        v-for="correo in props.correos"
        :key="correo.id"
        class="correo"
        :class="{
          'no-leido': !correo.leido,
          seleccionado: correo.id === props.correoSeleccionadoId,
        }"
        @click="seleccionar(correo)"
      >
        <span class="remitente">{{ correo.remitente }}</span>
        <span class="asunto">{{ correo.asunto }}</span>
      </li>
    </ul>
  </section>
</template>

<style scoped>
.lista-correos {
  padding: 1rem;
  border-right: 1px solid #d0d0d0;
  overflow-y: auto;
}

h2 {
  margin: 0 0 0.75rem;
  font-size: 1rem;
}

.lista {
  list-style: none;
  padding: 0;
  margin: 0;
}

.correo {
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
  padding: 0.75rem;
  border-bottom: 1px solid #d0d0d0;
  border-radius: 6px;
  cursor: pointer;
}

.correo:hover {
  background-color: rgba(100, 108, 255, 0.08);
}

/* Los correos no leídos se muestran en negrita */
.no-leido {
  font-weight: 700;
}

/* El correo seleccionado se resalta */
.seleccionado {
  background-color: rgba(100, 108, 255, 0.18);
}

.remitente {
  font-size: 0.95rem;
}

.asunto {
  font-size: 0.85rem;
}
</style>
