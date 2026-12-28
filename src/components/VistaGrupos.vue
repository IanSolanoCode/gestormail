<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import type { Contacto, Grupo } from "../types";

// Estructura del componente:
// - Recibe la versión de recarga de App para volver a pedir grupos y contactos
//   al entrar o al pulsar de nuevo Grupos en la barra lateral.
// - Panel izquierdo: crear grupos y elegir uno de la lista.
// - Panel derecho: contactos del grupo seleccionado, con opciones para
//   quitar contactos o agregar contactos que aún no pertenecen al grupo.

const props = defineProps<{
  versionRecarga: number;
}>();

const grupos = ref<Grupo[]>([]);
const todosContactos = ref<Contacto[]>([]);
const grupoSeleccionadoId = ref<number | null>(null);
const contactosGrupo = ref<Contacto[]>([]);

const nuevoGrupo = ref("");
// Valor del <select>; se guarda como texto y se convierte a número al agregar.
const contactoParaAgregar = ref("");
const error = ref("");
// Marca de versión local para ignorar respuestas atrasadas.
let versionCarga = 0;

// Contactos que todavía no están en el grupo seleccionado.
// Se comparan los ids de todos los contactos con los del grupo actual.
const contactosDisponibles = computed(() => {
  const idsEnGrupo = new Set(contactosGrupo.value.map((c) => c.id));
  return todosContactos.value.filter((c) => !idsEnGrupo.has(c.id));
});

// Recarga grupos y contactos; conserva el grupo seleccionado si sigue existiendo
// y no toca el texto que se está escribiendo en el formulario.
async function recargarDatos() {
  const solicitud = ++versionCarga;
  const [gruposCargados, contactosCargados] = await Promise.all([
    invoke<Grupo[]>("listar_grupos"),
    invoke<Contacto[]>("listar_contactos"),
  ]);
  if (solicitud !== versionCarga) {
    return;
  }

  grupos.value = gruposCargados;
  todosContactos.value = contactosCargados;

  const idSeleccionado = grupoSeleccionadoId.value;
  if (
    idSeleccionado === null ||
    !gruposCargados.some((grupo) => grupo.id === idSeleccionado)
  ) {
    grupoSeleccionadoId.value = null;
    contactosGrupo.value = [];
    contactoParaAgregar.value = "";
    return;
  }

  const miembros = await invoke<Contacto[]>("contactos_de_grupo", {
    grupoId: idSeleccionado,
  });
  if (solicitud !== versionCarga) {
    return;
  }
  contactosGrupo.value = miembros;

  if (
    contactoParaAgregar.value !== "" &&
    !contactosCargados.some(
      (contacto) => String(contacto.id) === contactoParaAgregar.value,
    )
  ) {
    contactoParaAgregar.value = "";
  }
}

async function recargarVista() {
  error.value = "";
  try {
    await recargarDatos();
  } catch (e) {
    error.value = String(e);
  }
}

// Al montar y al cambiar la versión de recarga se piden de nuevo los datos.
onMounted(() => {
  void recargarVista();
});

watch(
  () => props.versionRecarga,
  () => {
    void recargarVista();
  },
);

// Crea un grupo nuevo y recarga la lista de grupos.
async function crearGrupo() {
  error.value = "";

  try {
    await invoke<Grupo>("crear_grupo", { nombre: nuevoGrupo.value });
    nuevoGrupo.value = "";
    await recargarDatos();
  } catch (e) {
    // Errores de Rust (por ejemplo, nombre duplicado) llegan aquí como string.
    error.value = String(e);
  }
}

// Selecciona un grupo de la lista y carga sus contactos.
async function seleccionarGrupo(grupo: Grupo) {
  error.value = "";
  grupoSeleccionadoId.value = grupo.id;
  contactoParaAgregar.value = "";
  const solicitud = ++versionCarga;

  try {
    const miembros = await invoke<Contacto[]>("contactos_de_grupo", {
      grupoId: grupo.id,
    });
    if (solicitud !== versionCarga) {
      return;
    }
    contactosGrupo.value = miembros;
  } catch (e) {
    if (solicitud === versionCarga) {
      error.value = String(e);
    }
  }
}

// Agrega al grupo seleccionado el contacto elegido en el <select>.
async function agregarAlGrupo() {
  error.value = "";

  if (grupoSeleccionadoId.value === null || contactoParaAgregar.value === "") {
    return;
  }

  try {
    await invoke("agregar_contacto_a_grupo", {
      grupoId: grupoSeleccionadoId.value,
      contactoId: Number(contactoParaAgregar.value),
    });
    contactoParaAgregar.value = "";
    // Recargamos grupos (cambia totalContactos) y contactos del grupo.
    await recargarDatos();
  } catch (e) {
    error.value = String(e);
  }
}

// Quita un contacto del grupo seleccionado.
async function quitarDelGrupo(contacto: Contacto) {
  error.value = "";

  if (grupoSeleccionadoId.value === null) {
    return;
  }

  try {
    await invoke("quitar_contacto_de_grupo", {
      grupoId: grupoSeleccionadoId.value,
      contactoId: contacto.id,
    });
    await recargarDatos();
  } catch (e) {
    error.value = String(e);
  }
}
</script>

<template>
  <section class="vista-grupos">
    <!-- Panel izquierdo: crear grupo y lista de grupos -->
    <div class="panel panel-izquierdo">
      <h2>Grupos</h2>

      <form class="formulario" @submit.prevent="crearGrupo">
        <input
          v-model="nuevoGrupo"
          type="text"
          placeholder="Nombre del grupo"
          required
        />
        <button type="submit">Crear</button>
      </form>

      <p v-if="error" class="error">{{ error }}</p>

      <ul v-if="grupos.length" class="lista-grupos">
        <li
          v-for="grupo in grupos"
          :key="grupo.id"
          class="grupo"
          :class="{ seleccionado: grupo.id === grupoSeleccionadoId }"
          @click="seleccionarGrupo(grupo)"
        >
          <span class="grupo-nombre">{{ grupo.nombre }}</span>
          <span class="grupo-total">{{ grupo.totalContactos }}</span>
        </li>
      </ul>
      <p v-else class="vacio">Todavía no hay grupos.</p>
    </div>

    <!-- Panel derecho: contactos del grupo seleccionado -->
    <div class="panel panel-derecho">
      <template v-if="grupoSeleccionadoId !== null">
        <h2>Contactos del grupo</h2>

        <ul v-if="contactosGrupo.length" class="lista-contactos">
          <li
            v-for="contacto in contactosGrupo"
            :key="contacto.id"
            class="contacto"
          >
            <div class="datos">
              <span class="nombre">{{ contacto.nombre }}</span>
              <span class="email">{{ contacto.email }}</span>
            </div>
            <button type="button" @click="quitarDelGrupo(contacto)">
              Quitar
            </button>
          </li>
        </ul>
        <p v-else class="vacio">Este grupo no tiene contactos.</p>

        <!-- Selector con los contactos que aún no están en el grupo -->
        <form class="formulario agregar" @submit.prevent="agregarAlGrupo">
          <select v-model="contactoParaAgregar">
            <option value="">Selecciona un contacto...</option>
            <option
              v-for="contacto in contactosDisponibles"
              :key="contacto.id"
              :value="String(contacto.id)"
            >
              {{ contacto.nombre }} ({{ contacto.email }})
            </option>
          </select>
          <button type="submit" :disabled="contactoParaAgregar === ''">
            Agregar al grupo
          </button>
        </form>
      </template>

      <p v-else class="vacio">Selecciona un grupo para ver sus contactos.</p>
    </div>
  </section>
</template>

<style scoped>
.vista-grupos {
  grid-column: 2 / -1;
  display: grid;
  grid-template-columns: 280px 1fr;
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

h2 {
  margin: 0 0 1rem;
  font-size: 1.1rem;
}

.formulario {
  display: flex;
  gap: 0.5rem;
  flex-wrap: wrap;
  margin-bottom: 0.75rem;
}

.formulario input,
.formulario select {
  flex: 1;
  min-width: 150px;
  padding: 0.5rem 0.75rem;
  border: 1px solid #c0c0c0;
  border-radius: 6px;
  font: inherit;
  color: inherit;
  background-color: transparent;
}

.formulario button {
  padding: 0.5rem 1rem;
  border: none;
  border-radius: 6px;
  cursor: pointer;
  font: inherit;
  font-weight: 600;
  color: #ffffff;
  background-color: #646cff;
}

.formulario button:hover {
  background-color: #535bf2;
}

.formulario button:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.error {
  margin: 0 0 0.75rem;
  color: #d33a3a;
  font-weight: 600;
}

.lista-grupos,
.lista-contactos {
  list-style: none;
  padding: 0;
  margin: 0;
}

.grupo {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 0.6rem 0.75rem;
  border-radius: 6px;
  cursor: pointer;
}

.grupo:hover {
  background-color: rgba(100, 108, 255, 0.08);
}

.grupo.seleccionado {
  background-color: rgba(100, 108, 255, 0.18);
  font-weight: 600;
}

.grupo-total {
  font-size: 0.8rem;
  padding: 0.1rem 0.5rem;
  border-radius: 999px;
  background-color: rgba(100, 108, 255, 0.15);
}

.contacto {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 1rem;
  padding: 0.6rem 0;
  border-bottom: 1px solid #d0d0d0;
}

.datos {
  display: flex;
  flex-direction: column;
}

.nombre {
  font-weight: 600;
}

.email {
  font-size: 0.85rem;
  opacity: 0.75;
}

.contacto button {
  padding: 0.35rem 0.75rem;
  border: 1px solid #d33a3a;
  border-radius: 6px;
  cursor: pointer;
  font: inherit;
  color: #d33a3a;
  background-color: transparent;
}

.contacto button:hover {
  background-color: rgba(211, 58, 58, 0.1);
}

.agregar {
  margin-top: 1rem;
}

.vacio {
  opacity: 0.6;
}
</style>
