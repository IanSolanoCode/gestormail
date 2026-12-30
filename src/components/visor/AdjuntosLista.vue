<script setup lang="ts">
import type { AdjuntoInfo } from "../../types";
import { formatearTamano } from "../../utils/redactar";

// Lista presentacional de adjuntos: solo metadatos, sin descarga todavía.
const props = defineProps<{
  adjuntos: AdjuntoInfo[];
}>();
</script>

<template>
  <section v-if="props.adjuntos.length" class="adjuntos">
    <h3>Adjuntos ({{ props.adjuntos.length }})</h3>
    <ul class="lista-adjuntos">
      <li
        v-for="(adjunto, indice) in props.adjuntos"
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

<style scoped>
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
</style>
