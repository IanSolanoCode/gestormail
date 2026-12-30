<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import type { Cuenta, Vista } from "./types";
import { useAjustes } from "./composables/useAjustes";
import { useAvisoError } from "./composables/useAvisoError";
import { useBandeja, type ListaCorreosRef } from "./composables/useBandeja";
import { useAccionesCorreo } from "./composables/useAccionesCorreo";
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
// Secuencia para descartar respuestas atrasadas de listar_cuentas.
let secuenciaCuentas = 0;

// Ajustes de privacidad/comportamiento (por defecto true si no existen).
const {
  cargarImagenesRemotas,
  marcarLeidoAlAbrir,
  cargarAjustes,
  actualizarAjusteImagenes,
  actualizarAjusteMarcarLeido,
} = useAjustes();

// Aviso discreto para errores de acciones optimistas.
const { avisoError, mostrarAvisoError, limpiarAvisoError } = useAvisoError();

// Vista principal activa: "correos" u otra vista de la app.
const vistaActual = ref<Vista>("correos");

// Contador de recarga por vista: se incrementa al pulsar su opción en la barra
// lateral (también si ya estaba activa) y cada vista lo observa con watch.
const versionesRecarga = ref<Record<Vista, number>>({
  correos: 0,
  contactos: 0,
  grupos: 0,
  plantillas: 0,
  redactar: 0,
  cuentas: 0,
  ajustes: 0,
});

// Referencia a ListaCorreos para guardar/restaurar su scroll al ocultarla.
const listaRef = ref<ListaCorreosRef | null>(null);

// Bandeja: cuenta activa, carpetas, contadores, paginación, selección y modo.
const {
  cuentaActiva,
  carpetas,
  estadosCarpetas,
  errorCarpetas,
  carpetaActiva,
  correos,
  totalCorreos,
  hayMas,
  cargandoCorreos,
  cargandoMas,
  errorCorreos,
  errorCargarMas,
  correoSeleccionado,
  modoCorreos,
  nombreCarpetaActiva,
  cargarEstadosCarpetas,
  cargarMasCorreos,
  actualizarBandeja,
  seleccionarCarpeta,
  seleccionarCorreo,
  volverALista,
  manejarTeclaGlobal,
} = useBandeja(cuentas, vistaActual, listaRef);

// Interfaz optimista de leído y favorito; recibe por parámetro el estado y las
// acciones de la bandeja para no acoplar los composables entre sí.
const {
  alternarFavoritoCorreo,
  alternarFavoritoSeleccionado,
  marcarSeleccionadoComoNoLeido,
  correoMarcadoLeido,
} = useAccionesCorreo({
  cuentaActiva,
  carpetaActiva,
  correos,
  correoSeleccionado,
  estadosCarpetas,
  cargarEstadosCarpetas,
  mostrarAvisoError,
  volverALista,
});

// Carga las cuentas conectadas desde Rust (listar_cuentas).
// Se llama al montar y cuando VistaCuentas avisa de un alta o baja.
async function cargarCuentas() {
  const solicitud = ++secuenciaCuentas;
  try {
    const lista = await invoke<Cuenta[]>("listar_cuentas");
    if (solicitud !== secuenciaCuentas) {
      return;
    }
    cuentas.value = lista;
  } catch (e) {
    if (solicitud === secuenciaCuentas) {
      console.error("No se pudieron cargar las cuentas:", e);
    }
  }
}

// onMounted: se ejecuta cuando el componente ya está montado.
onMounted(() => {
  cargarCuentas();
  cargarAjustes();
  window.addEventListener("keydown", manejarTeclaGlobal);
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", manejarTeclaGlobal);
  limpiarAvisoError();
});

// Emits: SidebarCuentas avisa con "cambiarVista" al pulsar una carpeta u opción.
function cambiarVista(vista: Vista) {
  vistaActual.value = vista;
  // Siempre incrementa: si ya era la vista activa, fuerza su recarga.
  versionesRecarga.value[vista] += 1;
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
      :carpetas="carpetas"
      :estados-carpetas="estadosCarpetas"
      :carpeta-activa="carpetaActiva"
      :error-carpetas="errorCarpetas"
      @cambiar-vista="cambiarVista"
      @seleccionar-carpeta="seleccionarCarpeta"
    />

    <template v-if="vistaActual === 'correos'">
      <!-- La lista se mantiene montada y oculta con v-show mientras se lee,
           para no recargarla ni perder su estado; el scroll se guarda/restaura. -->
      <ListaCorreos
        v-show="modoCorreos === 'lista'"
        ref="listaRef"
        :nombre-carpeta="nombreCarpetaActiva"
        :correos="correos"
        :total="totalCorreos"
        :hay-mas="hayMas"
        :correo-seleccionado-uid="correoSeleccionado?.uid ?? null"
        :cargando="cargandoCorreos"
        :cargando-mas="cargandoMas"
        :error="errorCorreos"
        :error-cargar-mas="errorCargarMas"
        :hay-cuenta="cuentaActiva !== null"
        @seleccionar="seleccionarCorreo"
        @actualizar="actualizarBandeja"
        @cargar-mas="cargarMasCorreos"
        @alternar-favorito="alternarFavoritoCorreo"
      />

      <!-- Modo "leyendo": el visor ocupa todo el ancho disponible -->
      <VisorCorreo
        v-if="modoCorreos === 'leyendo'"
        :correo="correoSeleccionado"
        :cuenta-id="cuentaActiva?.id ?? null"
        :ruta-imap="carpetaActiva"
        :cargar-imagenes-remotas="cargarImagenesRemotas"
        :marcar-leido-al-abrir="marcarLeidoAlAbrir"
        @volver="volverALista"
        @alternar-favorito="alternarFavoritoSeleccionado"
        @marcar-no-leido="marcarSeleccionadoComoNoLeido"
        @correo-leido="correoMarcadoLeido"
      />
    </template>

    <!-- Vista de contactos: ocupa la columna central y la derecha -->
    <VistaContactos
      v-else-if="vistaActual === 'contactos'"
      :version-recarga="versionesRecarga.contactos"
    />

    <!-- Vista de grupos: también ocupa las columnas central y derecha -->
    <VistaGrupos
      v-else-if="vistaActual === 'grupos'"
      :version-recarga="versionesRecarga.grupos"
    />

    <!-- Vista de plantillas: ocupa las columnas central y derecha -->
    <VistaPlantillas
      v-else-if="vistaActual === 'plantillas'"
      :version-recarga="versionesRecarga.plantillas"
    />

    <!-- Vista de cuentas: recibe las cuentas y avisa para recargarlas -->
    <VistaCuentas
      v-else-if="vistaActual === 'cuentas'"
      :cuentas="cuentas"
      :version-recarga="versionesRecarga.cuentas"
      @cuentas-cambiadas="cargarCuentas"
    />

    <!-- Vista de ajustes: recibe el ajuste de imágenes remotas y avisa al cambiarlo -->
    <VistaAjustes
      v-else-if="vistaActual === 'ajustes'"
      :cargar-imagenes-remotas="cargarImagenesRemotas"
      :marcar-leido-al-abrir="marcarLeidoAlAbrir"
      :version-recarga="versionesRecarga.ajustes"
      @actualizar="actualizarAjusteImagenes"
      @actualizar-marcar-leido="actualizarAjusteMarcarLeido"
    />

    <!-- Vista de redactar: se mantiene viva con KeepAlive para que un envío
         en curso continúe y muestre su resultado al volver a esta vista -->
    <KeepAlive>
      <VistaRedactar
        v-if="vistaActual === 'redactar'"
        :cuentas="cuentas"
        :version-recarga="versionesRecarga.redactar"
        @recargar-cuentas="cargarCuentas"
      />
    </KeepAlive>

    <!-- Aviso discreto de error para acciones optimistas revertidas -->
    <p v-if="avisoError" class="aviso-error" role="status">
      {{ avisoError }}
    </p>
  </main>
</template>

<style scoped>
.app {
  display: grid;
  grid-template-columns: 220px 1fr;
  height: 100vh;
  text-align: left;
}

.aviso-error {
  position: fixed;
  right: 1rem;
  bottom: 1rem;
  z-index: 20;
  max-width: 420px;
  margin: 0;
  padding: 0.6rem 0.85rem;
  border: 1px solid #d33a3a;
  border-radius: 6px;
  color: #ffffff;
  background-color: #b3261e;
  font-size: 0.85rem;
  box-shadow: 0 2px 8px rgba(0, 0, 0, 0.25);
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
