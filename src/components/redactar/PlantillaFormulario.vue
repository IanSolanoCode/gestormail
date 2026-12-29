<script setup lang="ts">
import { computed } from "vue";
import type { Plantilla } from "../../types";
import type { ConfirmacionPlantilla } from "../../utils/redactar";
import {
  construirSegmentosPlantilla,
  variablesUnicasPlantilla,
} from "../../utils/redactar";

// Componente presentacional de la plantilla: selector, bloques fijos y
// formulario/lista de variables. El estado y las transiciones viven en el padre.
const props = defineProps<{
  plantillas: Plantilla[];
  plantillaSeleccionadaId: string;
  plantillaSeleccionada: Plantilla | null;
  valores: Record<string, string>;
  estado: "rellenando" | "aplicada";
  variablesFaltantes: string[];
  puedeAplicar: boolean;
  confirmacionPendiente: ConfirmacionPlantilla | null;
  enviando: boolean;
}>();

const emit = defineEmits<{
  solicitarCambioPlantilla: [nuevoId: string];
  actualizarValor: [variable: string, valor: string];
  accionPrincipal: [];
  confirmar: [];
  cancelar: [];
}>();

const variablesPlantilla = computed(() =>
  variablesUnicasPlantilla(props.plantillaSeleccionada),
);

const segmentosAsunto = computed(() =>
  props.plantillaSeleccionada
    ? construirSegmentosPlantilla(
        props.plantillaSeleccionada.asunto,
        props.valores,
      )
    : [],
);

const segmentosCuerpo = computed(() =>
  props.plantillaSeleccionada
    ? construirSegmentosPlantilla(
        props.plantillaSeleccionada.cuerpo,
        props.valores,
      )
    : [],
);

function alCambiarPlantilla(evento: Event) {
  const select = evento.target as HTMLSelectElement;
  const nuevoId = select.value;
  // Si el padre pide confirmación o ignora el cambio, el selector sigue igual.
  select.value = props.plantillaSeleccionadaId;
  if (nuevoId !== props.plantillaSeleccionadaId) {
    emit("solicitarCambioPlantilla", nuevoId);
  }
}

function alEscribirValor(variable: string, evento: Event) {
  emit(
    "actualizarValor",
    variable,
    (evento.target as HTMLInputElement).value,
  );
}
</script>

<template>
  <label class="campo">
    Plantilla (opcional)
    <select
      :value="props.plantillaSeleccionadaId"
      :disabled="props.enviando"
      @change="alCambiarPlantilla"
    >
      <option value="">Sin plantilla</option>
      <option
        v-for="plantilla in props.plantillas"
        :key="plantilla.id"
        :value="String(plantilla.id)"
      >
        {{ plantilla.nombre }}
      </option>
    </select>
  </label>

  <div v-if="props.plantillaSeleccionada" class="plantilla-fija">
    <p class="etiqueta-plantilla">
      Plantilla «{{ props.plantillaSeleccionada.nombre }}»: se rellena con el
      formulario de abajo
    </p>

    <div class="bloque-fijo">
      <span class="bloque-etiqueta">Asunto</span>
      <p class="bloque-texto"><template v-for="(segmento, indice) in segmentosAsunto" :key="indice"><span :class="{ 'valor-rellenado': segmento.rellenado }">{{ segmento.texto }}</span></template></p>
    </div>

    <div class="bloque-fijo">
      <span class="bloque-etiqueta">Cuerpo</span>
      <p class="bloque-texto"><template v-for="(segmento, indice) in segmentosCuerpo" :key="indice"><span :class="{ 'valor-rellenado': segmento.rellenado }">{{ segmento.texto }}</span></template></p>
    </div>
  </div>

  <div v-if="props.plantillaSeleccionada" class="panel-plantilla">
    <h3>Usar plantilla</h3>

    <template v-if="props.estado === 'rellenando'">
      <p v-if="variablesPlantilla.length === 0" class="sin-variables">
        Esta plantilla no tiene variables.
      </p>
      <div v-else class="variables-plantilla">
        <label
          v-for="variable in variablesPlantilla"
          :key="variable"
          class="campo"
        >
          {{ variable }}
          <input
            :value="props.valores[variable] ?? ''"
            type="text"
            :placeholder="variable"
            :disabled="
              props.enviando || props.confirmacionPendiente !== null
            "
            @input="alEscribirValor(variable, $event)"
          />
        </label>
      </div>
      <p
        v-if="props.variablesFaltantes.length > 0"
        class="aviso-faltan"
        role="status"
      >
        Faltan por rellenar: {{ props.variablesFaltantes.join(", ") }}
      </p>
    </template>

    <template v-else>
      <p v-if="variablesPlantilla.length === 0" class="sin-variables">
        Esta plantilla no tiene variables.
      </p>
      <ul v-else class="lista-valores-aplicados">
        <li v-for="variable in variablesPlantilla" :key="variable">
          <strong>{{ variable }}:</strong>
          {{ props.valores[variable] }}
        </li>
      </ul>
    </template>

    <div class="acciones">
      <button
        type="button"
        class="btn-aplicar"
        :disabled="
          props.enviando ||
          props.confirmacionPendiente !== null ||
          (props.estado === 'rellenando' && !props.puedeAplicar)
        "
        @click="emit('accionPrincipal')"
      >
        {{ props.estado === "rellenando" ? "Aplicar valores" : "Editar valores" }}
      </button>
    </div>

    <div v-if="props.confirmacionPendiente" class="confirmacion-reemplazo">
      <p v-if="props.confirmacionPendiente.tipo === 'aplicar'">
        Esto reemplazará el asunto y el cuerpo actuales
      </p>
      <p v-else>
        Se perderán los valores escritos de la plantilla actual
      </p>
      <div class="acciones">
        <button
          type="button"
          class="btn-confirmar"
          :disabled="props.enviando"
          @click="emit('confirmar')"
        >
          {{
            props.confirmacionPendiente.tipo === "aplicar"
              ? "Reemplazar"
              : "Continuar"
          }}
        </button>
        <button
          type="button"
          class="btn-volver"
          :disabled="props.enviando"
          @click="emit('cancelar')"
        >
          Cancelar
        </button>
      </div>
    </div>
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

.plantilla-fija {
  display: flex;
  flex-direction: column;
  gap: 0.6rem;
  padding: 0.75rem 1rem;
  border: 1px dashed #c0c0c0;
  border-radius: 6px;
}

.etiqueta-plantilla {
  margin: 0;
  font-size: 0.85rem;
  opacity: 0.75;
}

.bloque-fijo {
  display: flex;
  flex-direction: column;
  gap: 0.2rem;
}

.bloque-etiqueta {
  font-size: 0.8rem;
  font-weight: 600;
  opacity: 0.7;
}

.bloque-texto {
  margin: 0;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  font-size: 0.9rem;
  line-height: 1.5;
  opacity: 0.78;
}

.valor-rellenado {
  color: #1f7a3d;
  font-weight: 600;
}

.panel-plantilla {
  display: flex;
  flex-direction: column;
  gap: 0.6rem;
  padding: 0.75rem 1rem;
  border: 1px solid #646cff;
  border-radius: 6px;
}

.panel-plantilla h3 {
  margin: 0;
  font-size: 1rem;
}

.variables-plantilla {
  display: flex;
  flex-wrap: wrap;
  gap: 0.75rem;
}

.variables-plantilla .campo {
  flex: 1 1 180px;
}

.sin-variables {
  margin: 0;
  font-size: 0.9rem;
  opacity: 0.8;
}

.aviso-faltan {
  margin: 0;
  color: #c27a00;
  font-size: 0.85rem;
  font-weight: 600;
}

.lista-valores-aplicados {
  margin: 0;
  padding-left: 1.25rem;
  line-height: 1.6;
}

.confirmacion-reemplazo {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
  padding: 0.6rem 0.75rem;
  border: 1px solid #c27a00;
  border-radius: 6px;
}

.confirmacion-reemplazo p {
  margin: 0;
  font-weight: 600;
}

.acciones {
  display: flex;
  gap: 0.5rem;
}

.btn-aplicar {
  padding: 0.55rem 1.1rem;
  border: none;
  border-radius: 6px;
  cursor: pointer;
  font: inherit;
  font-weight: 600;
  color: #ffffff;
  background-color: #646cff;
}

.btn-aplicar:hover:not(:disabled) {
  background-color: #535bf2;
}

.btn-aplicar:disabled {
  opacity: 0.5;
  cursor: not-allowed;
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
