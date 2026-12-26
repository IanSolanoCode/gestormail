<script setup lang="ts">
import { computed, ref } from "vue";
import type { Correo } from "../types";

// Estructura del componente:
// - Recibe los correos de la página actual, el nombre de la carpeta, totales y
//   estados de carga/error/cuenta.
// - Emite "seleccionar", "actualizar" y "cargarMas".

const props = defineProps<{
  nombreCarpeta: string;
  correos: Correo[];
  total: number;
  hayMas: boolean;
  correoSeleccionadoUid: number | null;
  cargando: boolean;
  cargandoMas: boolean;
  error: string;
  errorCargarMas: string;
  hayCuenta: boolean;
}>();

// Emits: eventos que este componente lanza hacia arriba (al padre).
const emit = defineEmits<{
  seleccionar: [correo: Correo];
  actualizar: [];
  cargarMas: [];
  alternarFavorito: [correo: Correo];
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

// Rango visible en el encabezado, por ejemplo "1–50 de 123".
const rangoVisible = computed(() => {
  if (props.total <= 0 || props.correos.length === 0) {
    return "";
  }
  return `1–${props.correos.length} de ${props.total}`;
});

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
      <div class="titulo">
        <h2>{{ props.nombreCarpeta }}</h2>
        <span v-if="rangoVisible" class="rango">{{ rangoVisible }}</span>
      </div>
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

      <template v-else-if="props.correos.length">
        <ul class="lista">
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
              <!-- Estrella clicable: alterna favorito sin abrir el visor -->
              <button
                type="button"
                class="estrella-btn"
                :class="{ llena: correo.favorito }"
                :aria-label="
                  correo.favorito ? 'Quitar de destacados' : 'Añadir a destacados'
                "
                :title="
                  correo.favorito ? 'Quitar de destacados' : 'Añadir a destacados'
                "
                @click.stop="emit('alternarFavorito', correo)"
              >
                {{ correo.favorito ? "★" : "☆" }}
              </button>
              <span class="remitente">{{ correo.remitente }}</span>
            </div>
            <span class="asunto">{{ correo.asunto }}</span>
            <span class="fecha">{{ formatearFecha(correo.fecha) }}</span>
          </li>
        </ul>

        <p v-if="props.errorCargarMas" class="error">{{ props.errorCargarMas }}</p>

        <!-- Botón al final para pedir el siguiente bloque de 50 -->
        <div v-if="props.hayMas" class="mas">
          <button
            type="button"
            class="btn-cargar-mas"
            :disabled="props.cargandoMas"
            @click="emit('cargarMas')"
          >
            {{ props.cargandoMas ? "Cargando…" : "Cargar más" }}
          </button>
        </div>
      </template>

      <p v-else class="aviso">Esta carpeta está vacía</p>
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

.titulo {
  display: flex;
  align-items: baseline;
  gap: 0.6rem;
  min-width: 0;
}

h2 {
  margin: 0;
  font-size: 1rem;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.rango {
  flex-shrink: 0;
  font-size: 0.8rem;
  opacity: 0.7;
  white-space: nowrap;
}

.btn-actualizar,
.btn-cargar-mas {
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

.btn-actualizar:hover:not(:disabled),
.btn-cargar-mas:hover:not(:disabled) {
  background-color: rgba(100, 108, 255, 0.12);
}

.btn-actualizar:disabled,
.btn-cargar-mas:disabled {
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

/* Estrella: llena y siempre visible si es favorito; vacía solo al pasar el cursor */
.estrella-btn {
  flex-shrink: 0;
  padding: 0;
  border: none;
  cursor: pointer;
  font: inherit;
  font-size: 0.95rem;
  line-height: 1;
  color: #b0b0b0;
  background-color: transparent;
  opacity: 0;
  transition: opacity 0.12s ease;
}

.estrella-btn.llena {
  color: #e0a800;
  opacity: 1;
}

.correo:hover .estrella-btn,
.estrella-btn:focus-visible {
  opacity: 1;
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

.mas {
  display: flex;
  justify-content: center;
  padding: 1rem 0 0.5rem;
}

.aviso {
  opacity: 0.6;
}

.error {
  color: #d33a3a;
  font-weight: 600;
}
</style>
