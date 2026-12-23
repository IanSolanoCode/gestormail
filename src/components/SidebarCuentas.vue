<script setup lang="ts">
import type { Cuenta, Vista } from "../types";

// Estructura del componente:
// - Recibe por props las cuentas y la vista actual que controla App.vue.
// - Muestra las cuentas, las carpetas y la opción Contactos.
// - Emite "cambiarVista" cuando se hace clic en una opción navegable.

// Props: datos que el componente padre pasa hacia abajo.
const props = defineProps<{
  cuentas: Cuenta[];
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

// Avisamos al padre de que el usuario quiere cambiar de vista.
function seleccionarOpcion(vista?: Vista) {
  if (vista) {
    emit("cambiarVista", vista);
  }
}
</script>

<template>
  <aside class="sidebar">
    <section>
      <h2>Cuentas</h2>
      <!-- v-for recorre las cuentas recibidas por props -->
      <ul class="cuentas">
        <li v-for="cuenta in props.cuentas" :key="cuenta.id" class="cuenta">
          <span class="cuenta-nombre">{{ cuenta.nombre }}</span>
          <span class="cuenta-email">{{ cuenta.email }}</span>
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

        <!-- Contactos abre la vista de contactos en el panel principal -->
        <li
          class="carpeta"
          :class="{ activa: props.vistaActual === 'contactos' }"
          @click="seleccionarOpcion('contactos')"
        >
          Contactos
        </li>

        <!-- Grupos abre la vista de grupos y contactos por grupo -->
        <li
          class="carpeta"
          :class="{ activa: props.vistaActual === 'grupos' }"
          @click="seleccionarOpcion('grupos')"
        >
          Grupos
        </li>

        <!-- Plantillas abre la vista de plantillas de correo -->
        <li
          class="carpeta"
          :class="{ activa: props.vistaActual === 'plantillas' }"
          @click="seleccionarOpcion('plantillas')"
        >
          Plantillas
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
