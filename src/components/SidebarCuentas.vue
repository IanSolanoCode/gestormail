<script setup lang="ts">
import type { Vista } from "../types";

// Estructura del componente:
// - Recibe por props la vista actual que controla App.vue.
// - Muestra el botón Redactar, las carpetas y las opciones de la app.
// - Emite "cambiarVista" cuando se hace clic en una opción navegable.

// Props: datos que el componente padre pasa hacia abajo.
const props = defineProps<{
  vistaActual: Vista;
}>();

// Emits: eventos que este componente lanza hacia arriba (al padre).
const emit = defineEmits<{
  cambiarVista: [vista: Vista];
}>();

// Opciones de navegación. Solo las que tienen "vista" cambian la vista principal.
const carpetas: { nombre: string; vista?: Vista }[] = [
  { nombre: "Bandeja de entrada", vista: "correos" },
  { nombre: "Favoritos" },
  { nombre: "Spam" },
  { nombre: "Enviados" },
];

// Opciones que abren otras vistas de la app (mismo patrón que las carpetas).
const opciones: { nombre: string; vista: Vista }[] = [
  { nombre: "Contactos", vista: "contactos" },
  { nombre: "Grupos", vista: "grupos" },
  { nombre: "Plantillas", vista: "plantillas" },
];

// Avisamos al padre de que el usuario quiere cambiar de vista.
function seleccionarOpcion(vista?: Vista) {
  if (vista) {
    emit("cambiarVista", vista);
  }
}
</script>

<template>
  <aside class="sidebar">
    <!-- Cuentas va arriba del botón Redactar -->
    <section>
      <h2>Cuentas</h2>
      <ul class="carpetas">
        <li
          class="carpeta"
          :class="{ activa: props.vistaActual === 'cuentas' }"
          @click="seleccionarOpcion('cuentas')"
        >
          Cuentas
        </li>
      </ul>
    </section>

    <section>
      <h2>Carpetas</h2>

      <!-- Botón destacado para abrir la pantalla de redactar -->
      <button
        type="button"
        class="btn-redactar"
        :class="{ activa: props.vistaActual === 'redactar' }"
        @click="seleccionarOpcion('redactar')"
      >
        Redactar
      </button>

      <ul class="carpetas">
        <!-- Bandeja de entrada vuelve a la vista de correos -->
        <li
          v-for="carpeta in carpetas"
          :key="carpeta.nombre"
          class="carpeta"
          :class="{ activa: carpeta.vista === props.vistaActual }"
          @click="seleccionarOpcion(carpeta.vista)"
        >
          {{ carpeta.nombre }}
        </li>
      </ul>
    </section>

    <section>
      <h2>Opciones</h2>
      <ul class="carpetas">
        <!-- Cada opción abre su vista en el panel principal -->
        <li
          v-for="opcion in opciones"
          :key="opcion.vista"
          class="carpeta"
          :class="{ activa: opcion.vista === props.vistaActual }"
          @click="seleccionarOpcion(opcion.vista)"
        >
          {{ opcion.nombre }}
        </li>
      </ul>
    </section>

    <!-- Sección propia al final de la barra lateral para los ajustes -->
    <section>
      <h2>Ajustes</h2>
      <ul class="carpetas">
        <li
          class="carpeta"
          :class="{ activa: props.vistaActual === 'ajustes' }"
          @click="seleccionarOpcion('ajustes')"
        >
          Ajustes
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

.btn-redactar {
  width: 100%;
  margin-bottom: 0.75rem;
  padding: 0.55rem 0.75rem;
  border: none;
  border-radius: 6px;
  cursor: pointer;
  font: inherit;
  font-weight: 600;
  color: #ffffff;
  background-color: #646cff;
}

.btn-redactar:hover {
  background-color: #535bf2;
}

.btn-redactar.activa {
  background-color: #3f46c9;
}

.carpeta {
  padding: 0.4rem 0.5rem;
  border-radius: 6px;
  cursor: pointer;
}

.carpeta:hover {
  background-color: rgba(100, 108, 255, 0.12);
}

/* Resalta la carpeta u opción que corresponde a la vista actual */
.carpeta.activa {
  background-color: rgba(100, 108, 255, 0.2);
  font-weight: 600;
}
</style>
