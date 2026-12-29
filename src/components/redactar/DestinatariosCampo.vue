<script setup lang="ts">
import type { Contacto, Grupo } from "../../types";
import type { DestinatarioBorrador } from "../../utils/borrador";

// Componente presentacional para chips, selectores y conteo de destinatarios.
// Todo el estado del borrador vive en el padre (VistaRedactar.vue).
const props = defineProps<{
  destinatarios: DestinatarioBorrador[];
  contactos: Contacto[];
  grupos: Grupo[];
  destinatariosUnicos: string[];
  contactoSeleccionadoId: string;
  grupoSeleccionadoId: string;
  emailManual: string;
  enviando: boolean;
}>();

const emit = defineEmits<{
  actualizarEmailManual: [valor: string];
  agregarContacto: [id: string];
  agregarGrupo: [id: string];
  agregarEmailManual: [];
  quitarDestinatario: [clave: string];
}>();

function alElegirContacto(evento: Event) {
  emit("agregarContacto", (evento.target as HTMLSelectElement).value);
}

function alElegirGrupo(evento: Event) {
  emit("agregarGrupo", (evento.target as HTMLSelectElement).value);
}

function alEscribirEmail(evento: Event) {
  emit(
    "actualizarEmailManual",
    (evento.target as HTMLInputElement).value,
  );
}
</script>

<template>
  <div class="campo">
    <span>Para</span>
    <div v-if="props.destinatarios.length" class="chips">
      <span
        v-for="destinatario in props.destinatarios"
        :key="destinatario.clave"
        class="chip"
      >
        {{ destinatario.texto }}
        <button
          type="button"
          class="chip-quitar"
          title="Quitar"
          :disabled="props.enviando"
          @click="emit('quitarDestinatario', destinatario.clave)"
        >
          x
        </button>
      </span>
    </div>

    <div class="agregar-destinatarios">
      <!-- Agregar desde un contacto -->
      <select
        :value="props.contactoSeleccionadoId"
        :disabled="props.enviando"
        @change="alElegirContacto"
      >
        <option value="">Elegir contacto...</option>
        <option
          v-for="contacto in props.contactos"
          :key="contacto.id"
          :value="String(contacto.id)"
        >
          {{ contacto.nombre }} ({{ contacto.email }})
        </option>
      </select>

      <!-- Agregar desde un grupo -->
      <select
        :value="props.grupoSeleccionadoId"
        :disabled="props.enviando"
        @change="alElegirGrupo"
      >
        <option value="">Elegir grupo...</option>
        <option
          v-for="grupo in props.grupos"
          :key="grupo.id"
          :value="String(grupo.id)"
        >
          {{ grupo.nombre }} ({{ grupo.totalContactos }})
        </option>
      </select>

      <!-- Agregar un email a mano con Enter -->
      <input
        :value="props.emailManual"
        type="email"
        placeholder="Escribe un email y pulsa Enter"
        :disabled="props.enviando"
        @input="alEscribirEmail"
        @keydown.enter.prevent="emit('agregarEmailManual')"
      />
    </div>

    <!-- Conteo en vivo de destinatarios únicos y detalle desplegable -->
    <p class="conteo">
      {{ props.destinatariosUnicos.length }} destinatarios únicos
    </p>
    <details
      v-if="props.destinatariosUnicos.length"
      class="detalle-destinatarios"
    >
      <summary>Ver emails</summary>
      <ul class="lista-destinatarios">
        <li
          v-for="email in props.destinatariosUnicos"
          :key="email"
        >
          {{ email }}
        </li>
      </ul>
    </details>
  </div>
</template>

<style scoped>
.campo {
  display: flex;
  flex-direction: column;
  gap: 0.3rem;
  font-size: 0.9rem;
}

select,
input {
  padding: 0.5rem 0.75rem;
  border: 1px solid #c0c0c0;
  border-radius: 6px;
  font: inherit;
  color: inherit;
  background-color: transparent;
}

.chips {
  display: flex;
  flex-wrap: wrap;
  gap: 0.4rem;
  margin-bottom: 0.25rem;
}

.chip {
  display: inline-flex;
  align-items: center;
  gap: 0.35rem;
  padding: 0.2rem 0.3rem 0.2rem 0.6rem;
  border-radius: 999px;
  background-color: rgba(100, 108, 255, 0.16);
  font-size: 0.85rem;
}

.chip-quitar {
  border: none;
  border-radius: 999px;
  width: 1.25rem;
  height: 1.25rem;
  line-height: 1;
  cursor: pointer;
  font: inherit;
  color: inherit;
  background-color: transparent;
}

.chip-quitar:hover {
  background-color: rgba(211, 58, 58, 0.2);
}

.agregar-destinatarios {
  display: flex;
  flex-wrap: wrap;
  gap: 0.5rem;
}

.agregar-destinatarios select,
.agregar-destinatarios input {
  flex: 1 1 180px;
}

.conteo {
  margin: 0.25rem 0 0;
  font-size: 0.85rem;
  font-weight: 600;
}

.detalle-destinatarios {
  font-size: 0.85rem;
}

.detalle-destinatarios summary {
  cursor: pointer;
  opacity: 0.8;
}

.lista-destinatarios {
  margin: 0.25rem 0 0;
  padding-left: 1.25rem;
}
</style>
