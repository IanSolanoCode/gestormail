<script setup lang="ts">
import type { Correo } from "../types";

// Estructura del componente:
// - Recibe por props el correo seleccionado (o null si no hay ninguno).
// - Solo muestra los datos; no emite eventos ni modifica nada.

// Props: el padre (App.vue) decide qué correo se muestra aquí.
defineProps<{
  correo: Correo | null;
}>();
</script>

<template>
  <section class="visor">
    <!-- Si hay un correo seleccionado mostramos su contenido -->
    <article v-if="correo" class="contenido">
      <header class="cabecera">
        <p class="campo"><strong>De:</strong> {{ correo.remitente }}</p>
        <p class="campo"><strong>Asunto:</strong> {{ correo.asunto }}</p>
      </header>
      <hr class="separador" />
      <p class="cuerpo">{{ correo.cuerpo }}</p>
    </article>

    <!-- Si no hay correo seleccionado mostramos un aviso -->
    <p v-else class="vacio">Selecciona un correo para leerlo.</p>
  </section>
</template>

<style scoped>
.visor {
  padding: 1rem;
  overflow-y: auto;
}

.cabecera {
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
}

.campo {
  margin: 0;
}

.separador {
  border: none;
  border-top: 1px solid #d0d0d0;
  margin: 1rem 0;
}

.cuerpo {
  margin: 0;
  white-space: pre-wrap;
  line-height: 1.6;
}

.vacio {
  opacity: 0.6;
}
</style>
