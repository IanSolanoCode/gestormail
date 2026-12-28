<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import type { Carpeta, Cuenta } from "../types";

// Estructura del componente:
// - Recibe las cuentas conectadas y la versión de recarga desde App.vue.
// - Emite "cuentasCambiadas" al entrar, al pulsar de nuevo Cuentas, o al
//   agregar/eliminar una cuenta para que el padre recargue con listar_cuentas.
// - Columna del medio: botón para agregar cuenta de Gmail y lista de cuentas.
// - Panel derecho: cambia según un único estado "modo".

const props = defineProps<{
  cuentas: Cuenta[];
  versionRecarga: number;
}>();

// Emits: eventos que este componente lanza hacia arriba (al padre).
const emit = defineEmits<{
  cuentasCambiadas: [];
}>();

// Modos excluyentes del panel derecho.
type Modo = "ninguno" | "ver" | "confirmando";

const modo = ref<Modo>("ninguno");
const cuentaSeleccionadaId = ref<number | null>(null);

const conectando = ref(false);
const error = ref("");

// Prueba temporal de IMAP: carpetas reales de la cuenta seleccionada.
const carpetas = ref<Carpeta[]>([]);
const cargandoCarpetas = ref(false);
const errorCarpetas = ref("");

// Cuenta seleccionada actualmente (o null si ya no existe).
const cuentaSeleccionada = computed(
  () => props.cuentas.find((c) => c.id === cuentaSeleccionadaId.value) ?? null,
);

// Al entrar o pulsar de nuevo Cuentas, pedimos a App que recargue la lista.
onMounted(() => {
  emit("cuentasCambiadas");
});

watch(
  () => props.versionRecarga,
  () => {
    emit("cuentasCambiadas");
  },
);

// Si la cuenta seleccionada desaparece tras recargar, volvemos a "ninguno".
watch(
  () => props.cuentas,
  (cuentas) => {
    if (
      cuentaSeleccionadaId.value !== null &&
      !cuentas.some((cuenta) => cuenta.id === cuentaSeleccionadaId.value)
    ) {
      cuentaSeleccionadaId.value = null;
      modo.value = "ninguno";
      error.value = "";
      limpiarCarpetas();
    }
  },
);

// Abre el flujo OAuth de Google en Rust; al terminar, la cuenta queda
// seleccionada y avisamos al padre para que recargue la lista.
async function agregarCuentaGmail() {
  error.value = "";
  conectando.value = true;

  try {
    const cuenta = await invoke<Cuenta>("conectar_cuenta_gmail");
    cuentaSeleccionadaId.value = cuenta.id;
    modo.value = "ver";
    limpiarCarpetas();
    emit("cuentasCambiadas");
  } catch (e) {
    error.value = String(e);
  } finally {
    conectando.value = false;
  }
}

// Al hacer clic en una cuenta de la lista se muestra en el panel derecho.
function seleccionarCuenta(cuenta: Cuenta) {
  error.value = "";
  cuentaSeleccionadaId.value = cuenta.id;
  modo.value = "ver";
  limpiarCarpetas();
}

// Olvida las carpetas cargadas al cambiar de cuenta.
function limpiarCarpetas() {
  carpetas.value = [];
  errorCarpetas.value = "";
}

// Prueba temporal: pide a Rust las carpetas IMAP reales de la cuenta.
async function cargarCarpetas() {
  if (cuentaSeleccionada.value === null) {
    return;
  }

  errorCarpetas.value = "";
  cargandoCarpetas.value = true;

  try {
    carpetas.value = await invoke<Carpeta[]>("listar_carpetas", {
      cuentaId: cuentaSeleccionada.value.id,
    });
  } catch (e) {
    errorCarpetas.value = String(e);
  } finally {
    cargandoCarpetas.value = false;
  }
}

// Pide confirmación en pantalla antes de eliminar la cuenta.
function pedirConfirmacion() {
  error.value = "";
  modo.value = "confirmando";
}

// Cancela el borrado y vuelve a la vista de la cuenta.
function cancelarEliminar() {
  error.value = "";
  modo.value = "ver";
}

// Elimina la cuenta en Rust (tabla cuentas + credencial del almacén del sistema).
async function eliminarCuenta() {
  error.value = "";

  if (cuentaSeleccionada.value === null) {
    modo.value = "ninguno";
    return;
  }

  try {
    await invoke("eliminar_cuenta", { id: cuentaSeleccionada.value.id });
    cuentaSeleccionadaId.value = null;
    modo.value = "ninguno";
    emit("cuentasCambiadas");
  } catch (e) {
    error.value = String(e);
    modo.value = "ver";
  }
}
</script>

<template>
  <section class="vista-cuentas">
    <!-- Columna del medio: agregar cuenta y lista de cuentas -->
    <div class="panel panel-medio">
      <button
        type="button"
        class="btn-agregar"
        :disabled="conectando"
        @click="agregarCuentaGmail"
      >
        {{ conectando ? "Conectando…" : "Agregar cuenta de Gmail" }}
      </button>

      <ul v-if="props.cuentas.length" class="lista-cuentas">
        <li
          v-for="cuenta in props.cuentas"
          :key="cuenta.id"
          class="cuenta"
          :class="{ seleccionada: cuenta.id === cuentaSeleccionadaId }"
          @click="seleccionarCuenta(cuenta)"
        >
          <span class="cuenta-email">{{ cuenta.email }}</span>
          <span class="cuenta-proveedor">{{ cuenta.proveedor }}</span>
        </li>
      </ul>
      <p v-else class="vacio">Aún no has conectado ninguna cuenta.</p>
    </div>

    <!-- Panel derecho: según el modo -->
    <div class="panel panel-derecho">
      <p v-if="error" class="error">{{ error }}</p>

      <!-- Sin selección -->
      <p v-if="modo === 'ninguno' || !cuentaSeleccionada" class="vacio">
        Selecciona una cuenta o agrega una nueva.
      </p>

      <!-- Modo "ver": datos de la cuenta y acciones -->
      <template v-else-if="modo === 'ver'">
        <h2>Cuenta</h2>

        <div class="lectura">
          <p><strong>Correo:</strong> {{ cuentaSeleccionada.email }}</p>
          <p><strong>Proveedor:</strong> {{ cuentaSeleccionada.proveedor }}</p>
        </div>

        <div class="acciones">
          <button type="button" class="btn-eliminar" @click="pedirConfirmacion">
            Eliminar cuenta
          </button>
        </div>

        <hr class="separador" />

        <h3>Ajustes de la cuenta</h3>
        <p class="vacio">Próximamente</p>

        <hr class="separador" />

        <!-- Prueba temporal de IMAP: lista las carpetas reales de Gmail -->
        <h3>Carpetas de Gmail</h3>
        <button
          type="button"
          :disabled="cargandoCarpetas"
          @click="cargarCarpetas"
        >
          {{ cargandoCarpetas ? "Cargando…" : "Cargar carpetas" }}
        </button>

        <p v-if="errorCarpetas" class="error">{{ errorCarpetas }}</p>

        <ul v-if="carpetas.length" class="lista-carpetas">
          <li v-for="carpeta in carpetas" :key="carpeta.rutaImap" class="carpeta">
            <span class="carpeta-nombre">{{ carpeta.nombreVisible || carpeta.nombre }}</span>
            <span class="carpeta-tipo">{{ carpeta.tipo }}</span>
          </li>
        </ul>
      </template>

      <!-- Modo "confirmando": confirmación de borrado en pantalla -->
      <template v-else>
        <h2>Eliminar cuenta</h2>

        <p>
          ¿Seguro que quieres eliminar la cuenta
          <strong>{{ cuentaSeleccionada.email }}</strong>?
        </p>
        <p class="aviso">
          Se borrará la sesión guardada en este equipo. El acceso también puede
          revocarse desde
          <a
            href="https://myaccount.google.com/permissions"
            target="_blank"
            rel="noopener noreferrer"
          >
            myaccount.google.com/permissions
          </a>.
        </p>

        <div class="acciones">
          <button type="button" class="btn-eliminar" @click="eliminarCuenta">
            Confirmar eliminación
          </button>
          <button type="button" @click="cancelarEliminar">Cancelar</button>
        </div>
      </template>
    </div>
  </section>
</template>

<style scoped>
.vista-cuentas {
  grid-column: 2 / -1;
  display: grid;
  grid-template-columns: 300px 1fr;
  height: 100vh;
  overflow: hidden;
}

.panel {
  padding: 1rem 1.5rem;
  overflow-y: auto;
}

.panel-medio {
  border-right: 1px solid #d0d0d0;
}

h2 {
  margin: 0 0 1rem;
  font-size: 1.1rem;
}

h3 {
  margin: 0 0 0.5rem;
  font-size: 0.95rem;
}

.btn-agregar {
  width: 100%;
  margin-bottom: 1rem;
  padding: 0.55rem 0.75rem;
  border: none;
  border-radius: 6px;
  cursor: pointer;
  font: inherit;
  font-weight: 600;
  color: #ffffff;
  background-color: #646cff;
}

.btn-agregar:hover:not(:disabled) {
  background-color: #535bf2;
}

.btn-agregar:disabled {
  opacity: 0.6;
  cursor: wait;
}

.lista-cuentas {
  list-style: none;
  padding: 0;
  margin: 0;
}

.cuenta {
  display: flex;
  flex-direction: column;
  gap: 0.15rem;
  padding: 0.6rem 0.75rem;
  border-radius: 6px;
  cursor: pointer;
}

.cuenta:hover {
  background-color: rgba(100, 108, 255, 0.08);
}

.cuenta.seleccionada {
  background-color: rgba(100, 108, 255, 0.18);
  font-weight: 600;
}

.cuenta-email {
  overflow-wrap: anywhere;
}

.cuenta-proveedor {
  font-size: 0.8rem;
  opacity: 0.7;
  font-weight: 400;
}

.lectura p {
  margin: 0 0 0.5rem;
}

.acciones {
  display: flex;
  gap: 0.5rem;
  flex-wrap: wrap;
  margin-top: 0.75rem;
}

button {
  padding: 0.45rem 0.9rem;
  border: 1px solid #c0c0c0;
  border-radius: 6px;
  cursor: pointer;
  font: inherit;
  color: inherit;
  background-color: transparent;
}

.btn-eliminar {
  border-color: #d33a3a;
  color: #d33a3a;
}

.btn-eliminar:hover {
  background-color: rgba(211, 58, 58, 0.1);
}

.separador {
  border: none;
  border-top: 1px solid #d0d0d0;
  margin: 1.25rem 0;
}

.lista-carpetas {
  list-style: none;
  margin: 0.75rem 0 0;
  padding: 0;
}

.carpeta {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 0.75rem;
  padding: 0.4rem 0;
  border-bottom: 1px solid #d0d0d0;
  font-size: 0.9rem;
}

.carpeta-nombre {
  overflow-wrap: anywhere;
}

.carpeta-tipo {
  font-size: 0.75rem;
  padding: 0.1rem 0.5rem;
  border-radius: 999px;
  background-color: rgba(100, 108, 255, 0.15);
  white-space: nowrap;
}

.aviso {
  font-size: 0.9rem;
  opacity: 0.85;
}

a {
  color: #646cff;
}

.error {
  margin: 0 0 0.75rem;
  color: #d33a3a;
  font-weight: 600;
}

.vacio {
  opacity: 0.6;
}
</style>
