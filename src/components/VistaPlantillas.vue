<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import type { Plantilla } from "../types";
import { extraerVariables, llavesInvalidas } from "../utils/marcadores";

// Estructura del componente:
// - Recibe la versión de recarga de App para volver a pedir las plantillas al
//   entrar o al pulsar de nuevo Plantillas en la barra lateral.
// - Panel izquierdo: lista de plantillas y botón "Nueva plantilla".
// - Panel derecho: cambia según el modo ("ninguno", "ver" o "editar").

const props = defineProps<{
  versionRecarga: number;
}>();

type Modo = "ninguno" | "ver" | "editar";

const plantillas = ref<Plantilla[]>([]);
// null significa que no hay plantilla seleccionada (o que se está creando una).
const plantillaSeleccionadaId = ref<number | null>(null);

// Modo actual del panel derecho.
const modo = ref<Modo>("ninguno");

const nombre = ref("");
const asunto = ref("");
const cuerpo = ref("");
const error = ref("");

// Confirmación de borrado dentro de la propia pantalla (sin confirm()).
const confirmandoEliminar = ref(false);

// Textos de ejemplo para los placeholders. Van en el script para no dejar
// llaves dobles literales dentro del template.
const placeholderAsunto = "Asunto con {{ campo }}";
const placeholderCuerpo = "Cuerpo con {{ campo }}";

// Variables únicas detectadas en asunto y cuerpo, en orden de aparición.
const variablesVistaPrevia = computed(() => {
  const resultado: string[] = [];
  const vistas = new Set<string>();
  const nombres = [
    ...extraerVariables(asunto.value),
    ...extraerVariables(cuerpo.value),
  ];
  for (const nombre of nombres) {
    const clave = nombre.trim().replace(/\s+/g, " ").toLowerCase();
    if (!vistas.has(clave)) {
      vistas.add(clave);
      resultado.push(nombre);
    }
  }
  return resultado;
});

// Marca en la lista las plantillas guardadas que tienen llaves inválidas.
function tieneLlavesInvalidas(plantilla: Plantilla): boolean {
  return (
    llavesInvalidas(plantilla.asunto) || llavesInvalidas(plantilla.cuerpo)
  );
}

// Marca de versión local para ignorar respuestas atrasadas.
let versionCarga = 0;

// Carga la lista de plantillas desde la base de datos (ordenada por nombre).
async function cargarPlantillas() {
  const solicitud = ++versionCarga;
  const lista = await invoke<Plantilla[]>("listar_plantillas");
  if (solicitud !== versionCarga) {
    return;
  }
  plantillas.value = lista;
}

// Recarga la lista y reconcilia la selección sin borrar lo que se está editando.
async function recargarPlantillas() {
  error.value = "";
  try {
    const solicitud = ++versionCarga;
    const lista = await invoke<Plantilla[]>("listar_plantillas");
    if (solicitud !== versionCarga) {
      return;
    }
    plantillas.value = lista;

    // En medio de una edición (o creando una nueva) no se tocan los campos.
    if (modo.value === "editar") {
      return;
    }

    if (plantillaSeleccionadaId.value === null) {
      return;
    }

    const actual = lista.find(
      (plantilla) => plantilla.id === plantillaSeleccionadaId.value,
    );
    if (!actual) {
      plantillaSeleccionadaId.value = null;
      nombre.value = "";
      asunto.value = "";
      cuerpo.value = "";
      confirmandoEliminar.value = false;
      modo.value = "ninguno";
      return;
    }

    if (modo.value === "ver") {
      cargarEnFormulario(actual);
    }
  } catch (e) {
    error.value = String(e);
  }
}

// Al montar y al cambiar la versión de recarga se piden de nuevo las plantillas.
onMounted(() => {
  void recargarPlantillas();
});

watch(
  () => props.versionRecarga,
  () => {
    void recargarPlantillas();
  },
);

// Vuelca una plantilla en los campos del editor.
function cargarEnFormulario(plantilla: Plantilla) {
  nombre.value = plantilla.nombre;
  asunto.value = plantilla.asunto;
  cuerpo.value = plantilla.cuerpo;
}

// Botón "Nueva plantilla": limpia el editor y pasa a modo "editar".
function nuevaPlantilla() {
  plantillaSeleccionadaId.value = null;
  nombre.value = "";
  asunto.value = "";
  cuerpo.value = "";
  confirmandoEliminar.value = false;
  error.value = "";
  modo.value = "editar";
}

// Clic en una plantilla de la lista: la muestra en modo "ver".
function seleccionarPlantilla(plantilla: Plantilla) {
  plantillaSeleccionadaId.value = plantilla.id;
  cargarEnFormulario(plantilla);
  confirmandoEliminar.value = false;
  error.value = "";
  modo.value = "ver";
}

// Botón "Editar": pasa a modo "editar" con los datos ya cargados.
function editarPlantilla() {
  confirmandoEliminar.value = false;
  error.value = "";
  modo.value = "editar";
}

// Botón "Cancelar": descarta los cambios y vuelve a "ver" o a "ninguno".
function cancelarEdicion() {
  error.value = "";
  confirmandoEliminar.value = false;

  if (plantillaSeleccionadaId.value === null) {
    // Era una plantilla nueva: no hay nada que ver.
    nombre.value = "";
    asunto.value = "";
    cuerpo.value = "";
    modo.value = "ninguno";
  } else {
    // Restauramos los datos guardados de la plantilla seleccionada.
    const original = plantillas.value.find(
      (p) => p.id === plantillaSeleccionadaId.value,
    );
    if (original) {
      cargarEnFormulario(original);
    }
    modo.value = "ver";
  }
}

// Guarda: crea si no hay plantilla seleccionada, actualiza si ya existe.
// Si todo va bien, pasa a modo "ver".
async function guardarPlantilla() {
  error.value = "";

  if (llavesInvalidas(asunto.value) || llavesInvalidas(cuerpo.value)) {
    error.value =
      "Hay llaves {{ }} vacías o sin cerrar. Pon un nombre dentro de cada par de llaves, por ejemplo {{nombre}}.";
    return;
  }

  try {
    if (plantillaSeleccionadaId.value === null) {
      const creada = await invoke<Plantilla>("crear_plantilla", {
        nombre: nombre.value,
        asunto: asunto.value,
        cuerpo: cuerpo.value,
      });
      plantillaSeleccionadaId.value = creada.id;
    } else {
      await invoke<Plantilla>("actualizar_plantilla", {
        id: plantillaSeleccionadaId.value,
        nombre: nombre.value,
        asunto: asunto.value,
        cuerpo: cuerpo.value,
      });
    }

    // Recargamos la lista para reflejar nombres y orden nuevos.
    await cargarPlantillas();
    modo.value = "ver";
  } catch (e) {
    // Por ejemplo: nombre duplicado o plantilla que ya no existe.
    // Nos quedamos en modo "editar" para no perder lo escrito.
    error.value = String(e);
  }
}

// Elimina la plantilla seleccionada tras confirmar en pantalla.
async function eliminarPlantilla() {
  error.value = "";

  if (plantillaSeleccionadaId.value === null) {
    return;
  }

  try {
    await invoke("eliminar_plantilla", { id: plantillaSeleccionadaId.value });
    plantillaSeleccionadaId.value = null;
    nombre.value = "";
    asunto.value = "";
    cuerpo.value = "";
    confirmandoEliminar.value = false;
    modo.value = "ninguno";
    await cargarPlantillas();
  } catch (e) {
    confirmandoEliminar.value = false;
    error.value = String(e);
  }
}
</script>

<template>
  <section class="vista-plantillas">
    <!-- Panel izquierdo: lista de plantillas -->
    <div class="panel panel-izquierdo">
      <div class="cabecera-izquierda">
        <h2>Plantillas</h2>
        <button type="button" class="btn-nueva" @click="nuevaPlantilla">
          Nueva plantilla
        </button>
      </div>

      <ul v-if="plantillas.length" class="lista-plantillas">
        <li
          v-for="plantilla in plantillas"
          :key="plantilla.id"
          class="plantilla"
          :class="{ seleccionada: plantilla.id === plantillaSeleccionadaId }"
          @click="seleccionarPlantilla(plantilla)"
        >
          <span>{{ plantilla.nombre }}</span>
          <span
            v-if="tieneLlavesInvalidas(plantilla)"
            class="aviso-llaves"
          >
            Revisar llaves
          </span>
        </li>
      </ul>
      <p v-else class="vacio">Todavía no hay plantillas.</p>
    </div>

    <!-- Panel derecho: su contenido depende del modo actual -->
    <div class="panel panel-derecho">
      <p v-if="error" class="error">{{ error }}</p>

      <!-- Modo "ninguno": no hay plantilla seleccionada -->
      <p v-if="modo === 'ninguno'" class="vacio">
        Selecciona una plantilla o crea una nueva.
      </p>

      <!-- Modo "ver": datos de solo lectura y acciones Editar / Eliminar -->
      <template v-else-if="modo === 'ver'">
        <h2>{{ nombre }}</h2>

        <div class="lectura">
          <h3>Asunto</h3>
          <p class="texto-lectura">{{ asunto }}</p>

          <h3>Cuerpo</h3>
          <p class="texto-lectura">{{ cuerpo }}</p>
        </div>

        <!-- Botones disponibles solo en modo "ver" (aquí no hay Guardar) -->
        <div class="acciones">
          <button type="button" class="btn-editar" @click="editarPlantilla">
            Editar
          </button>
          <button
            v-if="!confirmandoEliminar"
            type="button"
            class="btn-eliminar"
            @click="confirmandoEliminar = true"
          >
            Eliminar
          </button>
        </div>

        <!-- Confirmación de borrado dentro de la propia pantalla -->
        <div v-if="confirmandoEliminar" class="confirmacion">
          <p>¿Seguro que quieres eliminar esta plantilla?</p>
          <button type="button" class="btn-eliminar" @click="eliminarPlantilla">
            Confirmar eliminación
          </button>
          <button type="button" @click="confirmandoEliminar = false">
            Cancelar
          </button>
        </div>

        <!-- Variables que se pedirán al usar la plantilla en Redactar -->
        <hr class="separador" />

        <h3>Variables de esta plantilla</h3>
        <div class="vista-previa">
          <ul v-if="variablesVistaPrevia.length" class="lista-variables">
            <li v-for="variable in variablesVistaPrevia" :key="variable">
              {{ variable }}
            </li>
          </ul>
          <p v-else class="sin-variables">Esta plantilla no tiene variables</p>
        </div>
      </template>

      <!-- Modo "editar": formulario para crear o actualizar -->
      <template v-else>
        <h2>
          {{ plantillaSeleccionadaId === null ? "Nueva plantilla" : "Editar plantilla" }}
        </h2>

        <form class="editor" @submit.prevent="guardarPlantilla">
          <label>
            Nombre
            <input
              v-model="nombre"
              type="text"
              placeholder="Nombre de la plantilla"
              required
            />
          </label>

          <p class="ayuda-editor" v-pre>
            Escribe {{nombre}} donde quieras un espacio para rellenar al usar la
            plantilla.
          </p>

          <label>
            Asunto
            <input
              v-model="asunto"
              type="text"
              :placeholder="placeholderAsunto"
              required
            />
          </label>

          <label>
            Cuerpo
            <textarea
              v-model="cuerpo"
              rows="6"
              :placeholder="placeholderCuerpo"
              required
            ></textarea>
          </label>

          <div class="acciones">
            <button type="submit" class="btn-guardar">Guardar</button>
            <button type="button" @click="cancelarEdicion">Cancelar</button>
          </div>
        </form>
      </template>
    </div>
  </section>
</template>

<style scoped>
.vista-plantillas {
  grid-column: 2 / -1;
  display: grid;
  grid-template-columns: 260px 1fr;
  height: 100vh;
  overflow: hidden;
}

.panel {
  padding: 1rem 1.5rem;
  overflow-y: auto;
}

.panel-izquierdo {
  border-right: 1px solid #d0d0d0;
}

.cabecera-izquierda {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 0.5rem;
  margin-bottom: 1rem;
}

.cabecera-izquierda h2 {
  margin: 0;
}

h2 {
  margin: 0 0 1rem;
  font-size: 1.1rem;
}

h3 {
  margin: 0 0 0.5rem;
  font-size: 0.95rem;
}

h4 {
  margin: 0 0 0.5rem;
  font-size: 0.9rem;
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

.btn-nueva,
.btn-guardar,
.btn-editar {
  border-color: #646cff;
  color: #ffffff;
  background-color: #646cff;
  font-weight: 600;
}

.btn-nueva:hover,
.btn-guardar:hover,
.btn-editar:hover {
  background-color: #535bf2;
}

.btn-eliminar {
  border-color: #d33a3a;
  color: #d33a3a;
}

.btn-eliminar:hover {
  background-color: rgba(211, 58, 58, 0.1);
}

.lista-plantillas {
  list-style: none;
  padding: 0;
  margin: 0;
}

.plantilla {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 0.5rem;
  padding: 0.55rem 0.75rem;
  border-radius: 6px;
  cursor: pointer;
}

.aviso-llaves {
  padding: 0.1rem 0.4rem;
  border: 1px solid #c27a00;
  border-radius: 999px;
  color: #c27a00;
  font-size: 0.72rem;
  font-weight: 600;
  white-space: nowrap;
}

.plantilla:hover {
  background-color: rgba(100, 108, 255, 0.08);
}

.plantilla.seleccionada {
  background-color: rgba(100, 108, 255, 0.18);
  font-weight: 600;
}

/* Texto de solo lectura que respeta los saltos de línea */
.texto-lectura {
  margin: 0 0 1rem;
  white-space: pre-wrap;
  line-height: 1.6;
}

.acciones {
  display: flex;
  gap: 0.5rem;
  margin-top: 0.5rem;
}

.editor {
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
}

.editor label {
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
  font-size: 0.9rem;
}

.editor input,
.editor textarea {
  padding: 0.5rem 0.75rem;
  border: 1px solid #c0c0c0;
  border-radius: 6px;
  font: inherit;
  color: inherit;
  background-color: transparent;
  resize: vertical;
}

.ayuda-editor {
  margin: 0;
  font-size: 0.85rem;
  opacity: 0.75;
}

.confirmacion {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  flex-wrap: wrap;
  margin-top: 0.75rem;
  padding: 0.6rem 0.75rem;
  border: 1px solid #d33a3a;
  border-radius: 6px;
}

.confirmacion p {
  margin: 0;
  flex-basis: 100%;
}

.separador {
  border: none;
  border-top: 1px solid #d0d0d0;
  margin: 1.25rem 0;
}

.vista-previa {
  padding: 0.75rem;
  border: 1px solid #d0d0d0;
  border-radius: 6px;
}

.lista-variables {
  margin: 0;
  padding-left: 1.25rem;
  line-height: 1.6;
}

.sin-variables {
  margin: 0;
  opacity: 0.75;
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
