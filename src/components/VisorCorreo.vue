<script setup lang="ts">
import type { Correo } from "../types";

// Estructura del componente:
// - Recibe por props el correo seleccionado (o null si no hay ninguno).
// - Por ahora solo muestra las cabeceras y un aviso: el cuerpo llegará
//   en el siguiente paso.

// Props: el padre (App.vue) decide qué correo se muestra aquí.
defineProps<{
  correo: Correo | null;
}>();
</script>

<template>
  <section class="visor">
    <!-- Si hay un correo seleccionado mostramos sus cabeceras -->
    <article v-if="correo" class="contenido">
      <header class="cabecera">
        <p class="campo">
          <strong>De:</strong> {{ correo.remitente }}
          <span v-if="correo.remitenteEmail">({{ correo.remitenteEmail }})</span>
        </p>
        <p class="campo"><strong>Asunto:</strong> {{ correo.asunto }}</p>
        <p v-if="correo.fecha" class="campo">
          <strong>Fecha:</strong> {{ correo.fecha }}
        </p>
      </header>
      <hr class="separador" />
      <p class="cuerpo">Contenido disponible en el siguiente paso</p>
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
  opacity: 0.7;
  font-style: italic;
}

.vacio {
  opacity: 0.6;
}
</style>
