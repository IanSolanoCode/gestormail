<script setup lang="ts">
import { computed } from "vue";
import type { Carpeta, EstadoCarpeta, Vista } from "../types";
import {
  NOMBRES_CARPETA,
  ORDEN_CARPETAS_ESPECIALES,
  TIPOS_CON_NO_LEIDOS,
  nombreAmigableCarpeta,
} from "../utils/carpetas";

// Estructura del componente:
// - Recibe por props la vista actual, las carpetas reales de Gmail, sus
//   contadores, la carpeta activa y el posible error de carga.
// - Muestra el botón Redactar, las carpetas reales ordenadas en español,
//   las opciones de la app y Ajustes.
// - Emite "cambiarVista" y "seleccionarCarpeta".

// Props: datos que el componente padre pasa hacia abajo.
const props = defineProps<{
  vistaActual: Vista;
  carpetas: Carpeta[];
  estadosCarpetas: Record<string, EstadoCarpeta>;
  carpetaActiva: string;
  errorCarpetas: string;
}>();

// Emits: eventos que este componente lanza hacia arriba (al padre).
const emit = defineEmits<{
  cambiarVista: [vista: Vista];
  seleccionarCarpeta: [rutaImap: string];
}>();

interface CarpetaMostrada {
  rutaImap: string;
  nombre: string;
  mostrarNoLeidos: boolean;
}

// Carpetas reales ordenadas: primero las especiales con nombre amigable en
// español y debajo las etiquetas propias del usuario. Si no llegó ninguna
// Bandeja de entrada (por ejemplo falló la carga), se deja visible INBOX.
const carpetasMostradas = computed<CarpetaMostrada[]>(() => {
  const porTipo = new Map<string, Carpeta>();
  for (const carpeta of props.carpetas) {
    if (carpeta.tipo !== "etiqueta" && !porTipo.has(carpeta.tipo)) {
      porTipo.set(carpeta.tipo, carpeta);
    }
  }

  if (!porTipo.has("inbox")) {
    porTipo.set("inbox", {
      nombre: "INBOX",
      nombreVisible: "Bandeja de entrada",
      rutaImap: "INBOX",
      tipo: "inbox",
    });
  }

  const resultado: CarpetaMostrada[] = [];
  for (const tipo of ORDEN_CARPETAS_ESPECIALES) {
    const carpeta = porTipo.get(tipo);
    if (!carpeta) {
      continue;
    }
    resultado.push({
      rutaImap: carpeta.rutaImap,
      nombre: NOMBRES_CARPETA[tipo] ?? nombreAmigableCarpeta(carpeta),
      mostrarNoLeidos: TIPOS_CON_NO_LEIDOS.has(tipo),
    });
  }

  const etiquetas = props.carpetas
    .filter((carpeta) => carpeta.tipo === "etiqueta")
    .slice()
    .sort((a, b) =>
      nombreAmigableCarpeta(a).localeCompare(nombreAmigableCarpeta(b), "es"),
    );

  for (const etiqueta of etiquetas) {
    resultado.push({
      rutaImap: etiqueta.rutaImap,
      nombre: nombreAmigableCarpeta(etiqueta),
      mostrarNoLeidos: true,
    });
  }

  return resultado;
});

// No leídos de una carpeta según los contadores cargados con estado_carpetas.
function contadorNoLeidos(rutaImap: string): number {
  return props.estadosCarpetas[rutaImap]?.noLeidos ?? 0;
}

// Al hacer clic en una carpeta real avisamos al padre con su ruta original.
function seleccionarCarpeta(rutaImap: string) {
  emit("seleccionarCarpeta", rutaImap);
}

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
        <!-- Carpetas reales de Gmail: especiales primero y etiquetas debajo -->
        <li
          v-for="carpeta in carpetasMostradas"
          :key="carpeta.rutaImap"
          class="carpeta carpeta-fila"
          :class="{
            activa:
              props.vistaActual === 'correos' &&
              carpeta.rutaImap === props.carpetaActiva,
          }"
          @click="seleccionarCarpeta(carpeta.rutaImap)"
        >
          <span class="carpeta-nombre">{{ carpeta.nombre }}</span>
          <span
            v-if="
              carpeta.mostrarNoLeidos &&
              contadorNoLeidos(carpeta.rutaImap) > 0
            "
            class="contador"
          >
            {{ contadorNoLeidos(carpeta.rutaImap) }}
          </span>
        </li>
      </ul>

      <p v-if="props.errorCarpetas" class="error-carpetas">
        No se pudieron cargar las carpetas.
      </p>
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

.carpeta-fila {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.5rem;
}

.carpeta-nombre {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.contador {
  flex-shrink: 0;
  font-size: 0.75rem;
  font-weight: 600;
  opacity: 0.8;
}

.error-carpetas {
  margin: 0.5rem 0 0;
  font-size: 0.75rem;
  color: #d33a3a;
  opacity: 0.85;
}

/* Resalta la carpeta u opción que corresponde a la vista actual */
.carpeta.activa {
  background-color: rgba(100, 108, 255, 0.2);
  font-weight: 600;
}
</style>
