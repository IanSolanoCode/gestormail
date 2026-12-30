<script setup lang="ts">
import type { Correo } from "../../types";
import { formatearFechaLarga } from "../../utils/correoFormato";

// Cabecera presentacional del correo: De, Para, Cc, fecha larga y asunto.
const props = defineProps<{
  correo: Correo;
  para: string[];
  cc: string[];
}>();
</script>

<template>
  <header class="cabecera">
    <h2 class="asunto">{{ props.correo.asunto }}</h2>
    <p class="campo">
      <strong>De:</strong> {{ props.correo.remitente }}
      <span v-if="props.correo.remitenteEmail">&lt;{{ props.correo.remitenteEmail }}&gt;</span>
    </p>
    <p class="campo">
      <strong>Para:</strong>
      {{ props.para.length ? props.para.join(", ") : "—" }}
    </p>
    <p class="campo">
      <strong>Cc:</strong>
      {{ props.cc.length ? props.cc.join(", ") : "—" }}
    </p>
    <p class="campo">
      <strong>Fecha:</strong> {{ formatearFechaLarga(props.correo.fecha) }}
    </p>
  </header>
</template>

<style scoped>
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
</style>
