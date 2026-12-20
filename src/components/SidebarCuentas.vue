<script setup lang="ts">
import type { Cuenta } from "../types";

// Estructura del componente:
// - Recibe por props la lista de cuentas que muestra el padre (App.vue).
// - Muestra debajo una lista fija de carpetas de ejemplo.

// Props: datos que el componente padre pasa hacia abajo.
// En la plantilla se usan directamente por su nombre (cuentas).
defineProps<{
  cuentas: Cuenta[];
}>();

// Carpetas de ejemplo; por ahora son estáticas y no navegan a ningún sitio.
const carpetas = ["Bandeja de entrada", "Favoritos", "Spam", "Enviados"];
</script>

<template>
  <aside class="sidebar">
    <section>
      <h2>Cuentas</h2>
      <!-- v-for recorre las cuentas recibidas por props -->
      <ul class="cuentas">
        <li v-for="cuenta in cuentas" :key="cuenta.id" class="cuenta">
          <span class="cuenta-nombre">{{ cuenta.nombre }}</span>
          <span class="cuenta-email">{{ cuenta.email }}</span>
        </li>
      </ul>
    </section>

    <section>
      <h2>Carpetas</h2>
      <ul class="carpetas">
        <li v-for="carpeta in carpetas" :key="carpeta" class="carpeta">
          {{ carpeta }}
        </li>
      </ul>
    </section>
  </aside>
</template>

<style scoped>
.sidebar {
  padding: 1rem;
  border-right: 1px solid #d0d0d0;
  display: flex;
  flex-direction: column;
  gap: 1.5rem;
}

h2 {
  margin: 0 0 0.5rem;
  font-size: 0.8rem;
  text-transform: uppercase;
  letter-spacing: 0.05em;
  opacity: 0.7;
}

ul {
  list-style: none;
  margin: 0;
  padding: 0;
}

.cuenta {
  display: flex;
  flex-direction: column;
  padding: 0.5rem;
  border-radius: 6px;
  margin-bottom: 0.25rem;
}

.cuenta-nombre {
  font-weight: 600;
}

.cuenta-email {
  font-size: 0.8rem;
  opacity: 0.7;
}

.carpeta {
  padding: 0.4rem 0.5rem;
  border-radius: 6px;
  cursor: pointer;
}

.carpeta:hover {
  background-color: rgba(100, 108, 255, 0.12);
}
</style>
