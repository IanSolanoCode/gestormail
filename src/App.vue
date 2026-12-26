<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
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
import VistaAjustes from "./components/VistaAjustes.vue";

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

// Modo de la vista de correos: "lista" (bandeja a todo el ancho) o "leyendo".
const modoCorreos = ref<"lista" | "leyendo">("lista");

// Referencia a ListaCorreos para guardar/restaurar su scroll al ocultarla.
const listaRef = ref<{
  guardarScroll: () => void;
  restaurarScroll: () => void;
} | null>(null);

// Ajuste de privacidad: cargar imágenes remotas (por defecto true si no existe).
const cargarImagenesRemotas = ref(true);

// Vista principal activa: "correos" u otra vista de la app.
const vistaActual = ref<Vista>("correos");

// Carga el ajuste desde SQLite al montar; si no existe, queda true.
async function cargarAjusteImagenesRemotas() {
  try {
    const valor = await invoke<string | null>("obtener_ajuste", {
      clave: "cargar_imagenes_remotas",
    });
    if (valor === "true" || valor === "false") {
      cargarImagenesRemotas.value = valor === "true";
    } else {
      cargarImagenesRemotas.value = true;
    }
  } catch (e) {
    console.error("No se pudo cargar el ajuste de imágenes remotas:", e);
  }
}

// Emits: VistaAjustes avisa cuando guardó un nuevo valor del interruptor.
function actualizarAjusteImagenes(valor: boolean) {
  cargarImagenesRemotas.value = valor;
}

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

// Al cambiar la cuenta activa o la vista: volver siempre a "lista" sin selección.
// Además recarga la bandeja cuando se entra en la vista de correos.
watch(
  [() => cuentaActiva.value?.id ?? null, vistaActual],
  ([, vista]) => {
    modoCorreos.value = "lista";
    correoSeleccionado.value = null;
    if (vista === "correos") {
      cargarCorreos();
    }
  },
  { immediate: true },
);

// Emits: ListaCorreos avisa con "seleccionar" al hacer clic en una fila.
// Guardamos el scroll de la lista y pasamos a modo "leyendo".
function seleccionarCorreo(correo: Correo) {
  listaRef.value?.guardarScroll();
  correoSeleccionado.value = correo;
  modoCorreos.value = "leyendo";
}

// Vuelve a la lista sin recargar y restaura su posición de scroll.
function volverALista() {
  modoCorreos.value = "lista";
  nextTick(() => {
    listaRef.value?.restaurarScroll();
  });
}

// La tecla Esc también vuelve a la lista cuando se está leyendo un correo.
function manejarTeclaGlobal(evento: KeyboardEvent) {
  if (
    evento.key === "Escape" &&
    vistaActual.value === "correos" &&
    modoCorreos.value === "leyendo"
  ) {
    volverALista();
  }
}

// onMounted: se ejecuta cuando el componente ya está montado.
onMounted(() => {
  cargarCuentas();
  cargarAjusteImagenesRemotas();
  window.addEventListener("keydown", manejarTeclaGlobal);
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", manejarTeclaGlobal);
});

// Emits: SidebarCuentas avisa con "cambiarVista" al pulsar una carpeta u opción.
function cambiarVista(vista: Vista) {
  vistaActual.value = vista;
}
</script>

<template>
  <!-- Diseño de dos columnas: barra lateral fija y área principal.
       En correos, el área principal muestra la lista o el visor (nunca ambos). -->
  <main class="app">
    <!-- Props hacia abajo: vista actual.
         Emits hacia arriba: @cambiar-vista actualiza la vista principal -->
    <SidebarCuentas
      :vista-actual="vistaActual"
      @cambiar-vista="cambiarVista"
    />

    <template v-if="vistaActual === 'correos'">
      <!-- La lista se mantiene montada y oculta con v-show mientras se lee,
           para no recargarla ni perder su estado; el scroll se guarda/restaura. -->
      <ListaCorreos
        v-show="modoCorreos === 'lista'"
        ref="listaRef"
        :correos="correos"
        :correo-seleccionado-uid="correoSeleccionado?.uid ?? null"
        :cargando="cargandoCorreos"
        :error="errorCorreos"
        :hay-cuenta="cuentaActiva !== null"
        @seleccionar="seleccionarCorreo"
        @actualizar="cargarCorreos"
      />

      <!-- Modo "leyendo": el visor ocupa todo el ancho disponible -->
      <VisorCorreo
        v-if="modoCorreos === 'leyendo'"
        :correo="correoSeleccionado"
        :cuenta-id="cuentaActiva?.id ?? null"
        :cargar-imagenes-remotas="cargarImagenesRemotas"
        @volver="volverALista"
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

    <!-- Vista de ajustes: recibe el ajuste de imágenes remotas y avisa al cambiarlo -->
    <VistaAjustes
      v-else-if="vistaActual === 'ajustes'"
      :cargar-imagenes-remotas="cargarImagenesRemotas"
      @actualizar="actualizarAjusteImagenes"
    />

    <!-- Vista de redactar: recibe las cuentas reales por props -->
    <VistaRedactar v-else :cuentas="cuentas" />
  </main>
</template>

<style scoped>
.app {
  display: grid;
  grid-template-columns: 220px 1fr;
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

  .sidebar {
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
