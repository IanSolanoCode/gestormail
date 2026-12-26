<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import type { Correo, Cuenta, Vista } from "./types";
import SidebarCuentas from "./components/SidebarCuentas.vue";
import ListaCorreos from "./components/ListaCorreos.vue";
import VisorCorreo from "./components/VisorCorreo.vue";
import VistaContactos from "./components/VistaContactos.vue";
import VistaGrupos from "./components/VistaGrupos.vue";
import VistaPlantillas from "./components/VistaPlantillas.vue";
import VistaRedactar from "./components/VistaRedactar.vue";
import VistaCuentas from "./components/VistaCuentas.vue";

// Cuentas reales conectadas, cargadas desde SQLite con listar_cuentas.
// App.vue es la única fuente de verdad y las pasa por props a las vistas.
const cuentas = ref<Cuenta[]>([]);

// Cuenta activa para la bandeja: por ahora, la primera cuenta conectada.
const cuentaActiva = computed(() => cuentas.value[0] ?? null);

// Lista reactiva con los correos reales de la bandeja de entrada.
const correos = ref<Correo[]>([]);
const cargandoCorreos = ref(false);
const errorCorreos = ref("");

// Correo seleccionado actualmente; se pasa como prop a ListaCorreos y VisorCorreo.
const correoSeleccionado = ref<Correo | null>(null);

// Vista principal activa: "correos" (tres columnas) o "contactos" (panel único).
const vistaActual = ref<Vista>("correos");

// Carga las cuentas conectadas desde Rust (listar_cuentas).
// Se llama al montar y cuando VistaCuentas avisa de un alta o baja.
async function cargarCuentas() {
  try {
    cuentas.value = await invoke<Cuenta[]>("listar_cuentas");
  } catch (e) {
    console.error("No se pudieron cargar las cuentas:", e);
  }
}

// Pide a Rust las cabeceras de los últimos 50 correos de INBOX de la cuenta activa.
async function cargarCorreos() {
  if (!cuentaActiva.value) {
    correos.value = [];
    correoSeleccionado.value = null;
    errorCorreos.value = "";
    return;
  }

  cargandoCorreos.value = true;
  errorCorreos.value = "";

  try {
    const lista = await invoke<Correo[]>("listar_correos", {
      cuentaId: cuentaActiva.value.id,
      rutaImap: "INBOX",
      limite: 50,
    });
    correos.value = lista;

    // Si el correo seleccionado ya no está en la lista, quitamos la selección.
    if (
      correoSeleccionado.value &&
      !lista.some((c) => c.uid === correoSeleccionado.value?.uid)
    ) {
      correoSeleccionado.value = null;
    }
  } catch (e) {
    correos.value = [];
    correoSeleccionado.value = null;
    errorCorreos.value = String(e);
  } finally {
    cargandoCorreos.value = false;
  }
}

// Carga la bandeja cuando se entra en la vista de correos o cambia la cuenta activa.
watch(
  [() => cuentaActiva.value?.id ?? null, vistaActual],
  ([, vista]) => {
    if (vista === "correos") {
      cargarCorreos();
    }
  },
  { immediate: true },
);

// onMounted: se ejecuta cuando el componente ya está montado.
onMounted(() => {
  cargarCuentas();
});

// Emits: ListaCorreos avisa con "seleccionar" cuando el usuario hace clic
// en una fila; aquí guardamos ese correo para mostrarlo en VisorCorreo.
function seleccionarCorreo(correo: Correo) {
  correoSeleccionado.value = correo;
}

// Emits: SidebarCuentas avisa con "cambiarVista" al pulsar una carpeta u opción.
function cambiarVista(vista: Vista) {
  vistaActual.value = vista;
}
</script>

<template>
  <!-- Diseño de tres columnas: cuentas/carpetas, lista de correos y visor.
       En contactos, VistaContactos ocupa las columnas central y derecha. -->
  <main class="app">
    <!-- Props hacia abajo: vista actual.
         Emits hacia arriba: @cambiar-vista actualiza la vista principal -->
    <SidebarCuentas
      :vista-actual="vistaActual"
      @cambiar-vista="cambiarVista"
    />

    <template v-if="vistaActual === 'correos'">
      <!-- Props hacia abajo: correos y correo seleccionado.
           Emits hacia arriba: @seleccionar actualiza el correo seleccionado -->
      <ListaCorreos
        :correos="correos"
        :correo-seleccionado-uid="correoSeleccionado?.uid ?? null"
        :cargando="cargandoCorreos"
        :error="errorCorreos"
        :hay-cuenta="cuentaActiva !== null"
        @seleccionar="seleccionarCorreo"
        @actualizar="cargarCorreos"
      />

      <!-- Props hacia abajo: el correo seleccionado y la cuenta activa -->
      <VisorCorreo
        :correo="correoSeleccionado"
        :cuenta-id="cuentaActiva?.id ?? null"
      />
    </template>

    <!-- Vista de contactos: ocupa la columna central y la derecha -->
    <VistaContactos v-else-if="vistaActual === 'contactos'" />

    <!-- Vista de grupos: también ocupa las columnas central y derecha -->
    <VistaGrupos v-else-if="vistaActual === 'grupos'" />

    <!-- Vista de plantillas: ocupa las columnas central y derecha -->
    <VistaPlantillas v-else-if="vistaActual === 'plantillas'" />

    <!-- Vista de cuentas: recibe las cuentas y avisa para recargarlas -->
    <VistaCuentas
      v-else-if="vistaActual === 'cuentas'"
      :cuentas="cuentas"
      @cuentas-cambiadas="cargarCuentas"
    />

    <!-- Vista de redactar: recibe las cuentas reales por props -->
    <VistaRedactar v-else :cuentas="cuentas" />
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
  .separador,
  .contacto {
    border-color: #4a4a4a !important;
  }

  .formulario input {
    border-color: #5a5a5a !important;
  }
}
</style>
