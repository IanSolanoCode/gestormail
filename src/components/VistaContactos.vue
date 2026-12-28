<script setup lang="ts">
import { onMounted, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import type { Contacto } from "../types";

// Estructura del componente:
// - Recibe la versión de recarga de App para volver a pedir la lista al entrar
//   o al pulsar de nuevo Contactos en la barra lateral.
// - Formulario para agregar contactos y lista de contactos guardados en SQLite.

const props = defineProps<{
  versionRecarga: number;
}>();

const nombre = ref("");
const email = ref("");
const contactos = ref<Contacto[]>([]);
const error = ref("");

// Marca de versión local para ignorar respuestas atrasadas.
let versionCarga = 0;

// invoke llama a "listar_contactos" y recibe el Vec<Contacto> de Rust.
async function cargarContactos() {
  const solicitud = ++versionCarga;
  try {
    const lista = await invoke<Contacto[]>("listar_contactos");
    if (solicitud !== versionCarga) {
      return;
    }
    contactos.value = lista;
  } catch (e) {
    if (solicitud !== versionCarga) {
      return;
    }
    throw e;
  }
}

// Recarga la lista sin tocar lo escrito en el formulario.
async function recargarContactos() {
  error.value = "";
  try {
    await cargarContactos();
  } catch (e) {
    error.value = String(e);
  }
}

// Se ejecuta al montar y cada vez que cambia la versión de recarga.
onMounted(() => {
  void recargarContactos();
});

watch(
  () => props.versionRecarga,
  () => {
    void recargarContactos();
  },
);

// Agrega un contacto en Rust y luego recarga la lista desde la base de datos.
async function agregarContacto() {
  error.value = "";

  try {
    // El nombre de los argumentos debe coincidir con los parámetros del comando.
    await invoke<Contacto>("agregar_contacto", {
      nombre: nombre.value,
      email: email.value,
    });

    // Solo si no hubo error limpiamos el formulario y recargamos la lista.
    nombre.value = "";
    email.value = "";
    await cargarContactos();
  } catch (e) {
    // Errores de Rust (por ejemplo, email duplicado) llegan aquí como string.
    error.value = String(e);
  }
}
</script>

<template>
  <section class="vista-contactos">
    <h2>Contactos</h2>

    <!-- Formulario para agregar un contacto -->
    <form class="formulario" @submit.prevent="agregarContacto">
      <input
        v-model="nombre"
        type="text"
        placeholder="Nombre"
        required
      />
      <input
        v-model="email"
        type="email"
        placeholder="Email"
        required
      />
      <button type="submit">Agregar</button>
    </form>

    <!-- Mensaje de error devuelto por Rust (por ejemplo, email duplicado) -->
    <p v-if="error" class="error">{{ error }}</p>

    <!-- Lista de contactos recibidos desde la base de datos -->
    <ul v-if="contactos.length" class="lista-contactos">
      <li v-for="contacto in contactos" :key="contacto.id" class="contacto">
        <span class="nombre">{{ contacto.nombre }}</span>
        <span class="email">{{ contacto.email }}</span>
      </li>
    </ul>
    <p v-else class="vacio">Todavía no hay contactos.</p>
  </section>
</template>

<style scoped>
.vista-contactos {
  grid-column: 2 / -1;
  padding: 1rem 1.5rem;
  overflow-y: auto;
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

.formulario input {
  flex: 1;
  min-width: 160px;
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

.error {
  margin: 0 0 0.75rem;
  color: #d33a3a;
  font-weight: 600;
}

.lista-contactos {
  list-style: none;
  padding: 0;
  margin: 0;
}

.contacto {
  display: flex;
  flex-direction: column;
  padding: 0.6rem 0;
  border-bottom: 1px solid #d0d0d0;
}

.nombre {
  font-weight: 600;
}

.email {
  font-size: 0.85rem;
  opacity: 0.75;
}

.vacio {
  opacity: 0.6;
}
</style>
