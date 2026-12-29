<script setup lang="ts">
import { computed } from "vue";
import type { Adjunto } from "../../types";
import { formatearTamano, LIMITE_ADJUNTOS } from "../../utils/redactar";

// Componente presentacional para listar, añadir y quitar adjuntos del borrador.
const props = defineProps<{
  adjuntos: Adjunto[];
  enviando: boolean;
}>();

const emit = defineEmits<{
  adjuntar: [];
  quitar: [ruta: string];
}>();

// Tamaño total de los adjuntos del borrador en bytes.
const tamanoTotal = computed(() =>
  props.adjuntos.reduce((total, adjunto) => total + adjunto.tamano, 0),
);
</script>

<template>
  <div class="campo adjuntos">
    <div class="cabecera-adjuntos">
      <span>Adjuntos</span>
      <button
        type="button"
        class="btn-adjuntar"
        :disabled="props.enviando"
        @click="emit('adjuntar')"
      >
        Adjuntar archivos
      </button>
    </div>

    <ul v-if="props.adjuntos.length" class="lista-adjuntos">
      <li
        v-for="adjunto in props.adjuntos"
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
          :disabled="props.enviando"
          @click="emit('quitar', adjunto.ruta)"
        >
          x
        </button>
      </li>
    </ul>

    <p class="conteo-adjuntos">
      {{ props.adjuntos.length }} adjuntos · {{ formatearTamano(tamanoTotal) }}
    </p>

    <!-- Aviso si se supera el límite habitual de Gmail (no bloquea) -->
    <p v-if="tamanoTotal > LIMITE_ADJUNTOS" class="aviso-limite">
      Los adjuntos superan los 25 MB (límite habitual de Gmail).
    </p>
  </div>
</template>

<style scoped>
.campo {
  display: flex;
  flex-direction: column;
  gap: 0.3rem;
  font-size: 0.9rem;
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
</style>
