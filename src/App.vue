<script setup lang="ts">
import { onMounted, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import type { Correo, Cuenta } from "./types";
import SidebarCuentas from "./components/SidebarCuentas.vue";
import ListaCorreos from "./components/ListaCorreos.vue";
import VisorCorreo from "./components/VisorCorreo.vue";

// Cuentas de ejemplo (datos de prueba, sin conexión real).
// Se pasan como prop a SidebarCuentas.
const cuentas = ref<Cuenta[]>([
  { id: 1, nombre: "Ana García", email: "ana.garcia@ejemplo.com" },
  { id: 2, nombre: "Trabajo", email: "trabajo@ejemplo.com" },
]);

// Lista reactiva con los correos que llegan desde Rust.
const correos = ref<Correo[]>([]);

// Correo seleccionado actualmente; se pasa como prop a ListaCorreos y VisorCorreo.
const correoSeleccionado = ref<Correo | null>(null);

// invoke llama al comando "correos_de_prueba" de Rust y recibe la lista.
async function cargarCorreos() {
  correos.value = await invoke<Correo[]>("correos_de_prueba");
}

// onMounted: se ejecuta cuando el componente ya está montado.
onMounted(() => {
  cargarCorreos();
});

// Emits: ListaCorreos avisa con "seleccionar" cuando el usuario hace clic
// en una fila; aquí guardamos ese correo para mostrarlo en VisorCorreo.
function seleccionarCorreo(correo: Correo) {
  correoSeleccionado.value = correo;
}
</script>

<template>
  <!-- Diseño de tres columnas: cuentas/carpetas, lista de correos y visor -->
  <main class="app">
    <!-- Props hacia abajo: cuentas -->
    <SidebarCuentas :cuentas="cuentas" />

    <!-- Props hacia abajo: correos y correo seleccionado.
         Emits hacia arriba: @seleccionar actualiza el correo seleccionado -->
    <ListaCorreos
      :correos="correos"
      :correo-seleccionado-id="correoSeleccionado?.id ?? null"
      @seleccionar="seleccionarCorreo"
    />

    <!-- Prop hacia abajo: el correo seleccionado (o null) -->
    <VisorCorreo :correo="correoSeleccionado" />
  </main>
</template>

<style scoped>
.app {
  display: grid;
  grid-template-columns: 220px 320px 1fr;
  height: 100vh;
  text-align: left;
}
</style>

<style>
:root {
  font-family: Inter, Avenir, Helvetica, Arial, sans-serif;
  font-size: 16px;
  line-height: 1.5;
  color: #0f0f0f;
  background-color: #f6f6f6;
  -webkit-font-smoothing: antialiased;
  -moz-osx-font-smoothing: grayscale;
}

* {
  box-sizing: border-box;
}

body {
  margin: 0;
}

@media (prefers-color-scheme: dark) {
  :root {
    color: #f6f6f6;
    background-color: #2f2f2f;
  }

  .sidebar,
  .lista-correos {
    border-color: #4a4a4a !important;
  }

  .correo,
  .separador {
    border-color: #4a4a4a !important;
  }
}
</style>
