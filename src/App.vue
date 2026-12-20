<script setup lang="ts">
import { onMounted, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";

// Interface que coincide con la struct Correo de Rust.
// Tauri convierte el JSON que devuelve Rust a objetos con esta forma.
interface Correo {
  id: number;
  remitente: string;
  asunto: string;
  leido: boolean;
}

// Lista reactiva donde guardaremos los correos que lleguen desde Rust.
const correos = ref<Correo[]>([]);

// invoke llama al comando "correos_de_prueba" registrado en lib.rs
// y espera a que Rust devuelva la lista de correos.
async function cargarCorreos() {
  correos.value = await invoke<Correo[]>("correos_de_prueba");
}

// onMounted se ejecuta una vez que el componente ya está en pantalla,
// así que pedimos los correos al arrancar la aplicación.
onMounted(() => {
  cargarCorreos();
});
</script>

<template>
  <main class="bandeja">
    <h1>Bandeja de entrada</h1>

    <!-- v-for recorre cada correo de la lista y crea una fila por cada uno.
         :key ayuda a Vue a identificar cada elemento de forma única. -->
    <ul class="lista">
      <li
        v-for="correo in correos"
        :key="correo.id"
        class="correo"
        :class="{ 'no-leido': !correo.leido }"
      >
        <span class="remitente">{{ correo.remitente }}</span>
        <span class="asunto">{{ correo.asunto }}</span>
      </li>
    </ul>
  </main>
</template>

<style scoped>
.bandeja {
  max-width: 640px;
  margin: 0 auto;
  padding: 2rem 1rem;
}

.lista {
  list-style: none;
  padding: 0;
  margin: 0;
}

.correo {
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
  padding: 0.75rem 1rem;
  border-bottom: 1px solid #d0d0d0;
}

/* Los correos no leídos se muestran en negrita */
.no-leido {
  font-weight: 700;
}

.remitente {
  font-size: 0.95rem;
}

.asunto {
  font-size: 0.85rem;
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

@media (prefers-color-scheme: dark) {
  :root {
    color: #f6f6f6;
    background-color: #2f2f2f;
  }

  .correo {
    border-bottom-color: #4a4a4a;
  }
}
</style>
