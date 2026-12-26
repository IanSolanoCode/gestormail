<script setup lang="ts">
import { ref } from "vue";
import type { Correo } from "../types";

// Estructura del componente:
// - Recibe por props los correos de la bandeja, el uid seleccionado y los
//   estados de carga/error/cuenta.
// - Emite "seleccionar" al hacer clic en una fila y "actualizar" al pulsar
//   el botón Actualizar.

const props = defineProps<{
  correos: Correo[];
  correoSeleccionadoUid: number | null;
  cargando: boolean;
  error: string;
  hayCuenta: boolean;
}>();

// Emits: eventos que este componente lanza hacia arriba (al padre).
const emit = defineEmits<{
  seleccionar: [correo: Correo];
  actualizar: [];
}>();

// Al hacer clic en una fila avisamos al padre con el correo elegido.
function seleccionar(correo: Correo) {
  emit("seleccionar", correo);
}

// Referencia al contenedor con scroll para guardar/restaurar su posición
// cuando el padre oculta la lista con v-show mientras se lee un correo.
const seccion = ref<HTMLElement | null>(null);
let scrollGuardado = 0;

function guardarScroll() {
  if (seccion.value) {
    scrollGuardado = seccion.value.scrollTop;
  }
}

function restaurarScroll() {
  if (seccion.value) {
    seccion.value.scrollTop = scrollGuardado;
  }
}

defineExpose({ guardarScroll, restaurarScroll });

// Formatea la fecha de forma corta y legible:
// hoy -> hora; este año -> día y mes; antes -> fecha completa.
function formatearFecha(fecha: string): string {
  if (!fecha) {
    return "";
  }
  const valor = new Date(fecha);
  if (Number.isNaN(valor.getTime())) {
    return fecha;
  }

  const ahora = new Date();
  const mismoDia =
    valor.getFullYear() === ahora.getFullYear() &&
    valor.getMonth() === ahora.getMonth() &&
    valor.getDate() === ahora.getDate();

  if (mismoDia) {
    return valor.toLocaleTimeString("es-ES", {
      hour: "2-digit",
      minute: "2-digit",
    });
  }

  if (valor.getFullYear() === ahora.getFullYear()) {
    return valor.toLocaleDateString("es-ES", {
      day: "numeric",
      month: "short",
    });
  }

  return valor.toLocaleDateString("es-ES", {
    day: "numeric",
    month: "short",
    year: "numeric",
  });
}
</script>

<template>
  <section ref="seccion" class="lista-correos">
    <div class="cabecera">
      <h2>Bandeja de entrada</h2>
      <button
        type="button"
        class="btn-actualizar"
        :disabled="!props.hayCuenta || props.cargando"
        @click="emit('actualizar')"
      >
        Actualizar
      </button>
    </div>

    <!-- Sin cuentas conectadas -->
    <p v-if="!props.hayCuenta" class="aviso">
      Conecta una cuenta en Cuentas
    </p>

    <template v-else>
      <p v-if="props.cargando" class="aviso">Cargando…</p>
      <p v-else-if="props.error" class="error">{{ props.error }}</p>

      <ul v-if="props.correos.length" class="lista">
        <!-- v-for crea una fila por cada correo recibido por props -->
        <li
          v-for="correo in props.correos"
          :key="correo.uid"
          class="correo"
          :class="{
            'no-leido': !correo.leido,
            seleccionado: correo.uid === props.correoSeleccionadoUid,
          }"
          @click="seleccionar(correo)"
        >
          <!-- Fila a todo el ancho: remitente, asunto (con ellipsis) y fecha -->
          <div class="remitente-celda">
            <span v-if="correo.favorito" class="estrella" title="Favorito">★</span>
            <span class="remitente">{{ correo.remitente }}</span>
          </div>
          <span class="asunto">{{ correo.asunto }}</span>
          <span class="fecha">{{ formatearFecha(correo.fecha) }}</span>
        </li>
      </ul>

      <p
        v-else-if="!props.cargando && !props.error"
        class="aviso"
      >
        No hay correos en la bandeja de entrada.
      </p>
    </template>
  </section>
</template>

<style scoped>
.lista-correos {
  grid-column: 2 / -1;
  padding: 1rem 1.5rem;
  overflow-y: auto;
}

.cabecera {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 0.5rem;
  margin-bottom: 0.75rem;
}

h2 {
  margin: 0;
  font-size: 1rem;
}

.btn-actualizar {
  padding: 0.3rem 0.65rem;
  border: 1px solid #646cff;
  border-radius: 6px;
  cursor: pointer;
  font: inherit;
  font-size: 0.8rem;
  font-weight: 600;
  color: inherit;
  background-color: transparent;
}

.btn-actualizar:hover:not(:disabled) {
  background-color: rgba(100, 108, 255, 0.12);
}

.btn-actualizar:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.lista {
  list-style: none;
  padding: 0;
  margin: 0;
}

.correo {
  display: grid;
  grid-template-columns: minmax(110px, 220px) minmax(0, 1fr) auto;
  align-items: center;
  gap: 0.75rem;
  padding: 0.65rem 0.75rem;
  border-bottom: 1px solid #d0d0d0;
  border-radius: 6px;
  cursor: pointer;
}

.correo:hover {
  background-color: rgba(100, 108, 255, 0.08);
}

/* Los correos no leídos se muestran en negrita */
.no-leido {
  font-weight: 700;
}

/* El correo seleccionado se resalta */
.seleccionado {
  background-color: rgba(100, 108, 255, 0.18);
}

.remitente-celda {
  display: flex;
  align-items: center;
  gap: 0.35rem;
  min-width: 0;
}

.remitente {
  font-size: 0.95rem;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.estrella {
  color: #e0a800;
  font-size: 0.85rem;
  flex-shrink: 0;
}

.asunto {
  min-width: 0;
  font-size: 0.9rem;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.fecha {
  font-size: 0.75rem;
  opacity: 0.7;
  font-weight: 400;
  white-space: nowrap;
}

.aviso {
  opacity: 0.6;
}

.error {
  color: #d33a3a;
  font-weight: 600;
}
</style>
