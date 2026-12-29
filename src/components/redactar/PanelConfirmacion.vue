<script setup lang="ts">
import { computed } from "vue";
import type { ConfirmacionEnvio } from "../../utils/redactar";
import { formatearTamano } from "../../utils/redactar";

// Panel presentacional de confirmación antes de enviar; no llama a invoke.
const props = defineProps<{
  confirmacion: ConfirmacionEnvio;
  ocultarDestinatarios: boolean;
  enviando: boolean;
}>();

const emit = defineEmits<{
  actualizarOcultarDestinatarios: [valor: boolean];
  confirmar: [];
  volver: [];
}>();

const tamanoTotalConfirmacion = computed(() =>
  props.confirmacion.adjuntos.reduce(
    (total, adjunto) => total + adjunto.tamano,
    0,
  ),
);

function alCambiarOcultar(evento: Event) {
  emit(
    "actualizarOcultarDestinatarios",
    (evento.target as HTMLInputElement).checked,
  );
}
</script>

<template>
  <div class="confirmacion">
    <h3>Confirmar envío</h3>
    <p>
      <strong>Desde:</strong>
      {{ props.confirmacion.origen.email }} ({{ props.confirmacion.origen.proveedor }})
    </p>
    <div class="confirmacion-destinatarios">
      <p>
        <strong>Destinatarios:</strong> {{ props.confirmacion.emails.length }}
      </p>
      <details>
        <summary>Ver lista de destinatarios</summary>
        <ul class="lista-emails">
          <li
            v-for="email in props.confirmacion.emails"
            :key="email"
          >
            {{ email }}
          </li>
        </ul>
      </details>
    </div>

    <label
      v-if="props.confirmacion.emails.length > 1"
      class="opcion-ocultar"
    >
      <input
        type="checkbox"
        :checked="props.ocultarDestinatarios"
        :disabled="props.enviando"
        @change="alCambiarOcultar"
      />
      Ocultar destinatarios entre sí (CCO)
    </label>
    <p
      v-if="props.confirmacion.emails.length > 1"
      class="ayuda-ocultar"
    >
      Cada persona recibe el correo sin ver las direcciones de las demás; tú
      recibes una copia.
    </p>

    <p><strong>Asunto:</strong> {{ props.confirmacion.asunto }}</p>
    <div class="confirmacion-cuerpo">
      <p><strong>Cuerpo:</strong></p>
      <pre class="confirmacion-cuerpo-texto">{{ props.confirmacion.cuerpo }}</pre>
    </div>
    <p>
      <strong>Adjuntos:</strong>
      {{ props.confirmacion.adjuntos.length }} ·
      {{ formatearTamano(tamanoTotalConfirmacion) }}
    </p>

    <div class="acciones">
      <button
        type="button"
        class="btn-confirmar"
        :disabled="props.enviando"
        @click="emit('confirmar')"
      >
        {{ props.enviando ? "Enviando…" : "Confirmar y enviar" }}
      </button>
      <button
        type="button"
        class="btn-volver"
        :disabled="props.enviando"
        @click="emit('volver')"
      >
        Volver a editar
      </button>
    </div>
  </div>
</template>

<style scoped>
h3 {
  margin: 0 0 0.75rem;
  font-size: 1rem;
}

.confirmacion {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
  padding: 0.75rem 1rem;
  border: 1px solid #646cff;
  border-radius: 6px;
}

.confirmacion p {
  margin: 0;
}

.confirmacion-destinatarios {
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
}

.confirmacion-destinatarios summary {
  cursor: pointer;
  font-size: 0.85rem;
  opacity: 0.85;
}

.opcion-ocultar {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  font-size: 0.9rem;
  font-weight: 600;
}

.ayuda-ocultar {
  font-size: 0.8rem;
  opacity: 0.75;
}

.confirmacion-cuerpo {
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
}

.confirmacion-cuerpo-texto {
  max-height: 220px;
  margin: 0;
  padding: 0.5rem 0.75rem;
  overflow-y: auto;
  border: 1px solid #c0c0c0;
  border-radius: 6px;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  font: inherit;
  line-height: 1.5;
}

.lista-emails {
  margin: 0.25rem 0 0.5rem;
  padding-left: 1.25rem;
}

.acciones {
  display: flex;
  gap: 0.5rem;
}

.btn-confirmar,
.btn-volver {
  padding: 0.55rem 1.1rem;
  border-radius: 6px;
  cursor: pointer;
  font: inherit;
  font-weight: 600;
}

.btn-confirmar {
  border: none;
  color: #ffffff;
  background-color: #646cff;
}

.btn-confirmar:hover:not(:disabled) {
  background-color: #535bf2;
}

.btn-volver {
  border: 1px solid #646cff;
  color: inherit;
  background-color: transparent;
}

.btn-volver:hover:not(:disabled) {
  background-color: rgba(100, 108, 255, 0.12);
}

.btn-confirmar:disabled,
.btn-volver:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}
</style>
