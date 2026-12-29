<script setup lang="ts">
import { reactive } from "vue";
import type { Cuenta } from "../types";
import DestinatariosCampo from "./redactar/DestinatariosCampo.vue";
import PlantillaFormulario from "./redactar/PlantillaFormulario.vue";
import AdjuntosCampo from "./redactar/AdjuntosCampo.vue";
import PanelConfirmacion from "./redactar/PanelConfirmacion.vue";
import { useRedactar } from "./redactar/useRedactar";

// Props: cuentas conectadas y versión de recarga que vienen de App.vue.
const props = defineProps<{
  cuentas: Cuenta[];
  versionRecarga: number;
}>();

const emit = defineEmits<{
  recargarCuentas: [];
}>();

// El estado del borrador, la lógica de invoke y las validaciones viven en esta
// composable llamada por el padre; los hijos son presentacionales.
const r = reactive(useRedactar(props, emit));
</script>

<template>
  <section class="vista-redactar">
    <h2>Redactar correo</h2>

    <div class="formulario">
      <!-- Cuenta de origen: selector real o aviso si no hay cuentas -->
      <label class="campo">
        Desde
        <select
          v-if="props.cuentas.length"
          v-model="r.cuentaOrigenId"
          :disabled="r.enviando"
        >
          <option
            v-for="cuenta in props.cuentas"
            :key="cuenta.id"
            :value="String(cuenta.id)"
          >
            {{ cuenta.email }} ({{ cuenta.proveedor }})
          </option>
        </select>
        <p v-else class="aviso-sin-cuentas">
          Conecta una cuenta en la sección Cuentas
        </p>
      </label>

      <!-- Destinatarios en forma de chips -->
      <DestinatariosCampo
        :destinatarios="r.destinatarios"
        :contactos="r.contactos"
        :grupos="r.grupos"
        :destinatarios-unicos="r.destinatariosUnicos"
        :contacto-seleccionado-id="r.contactoSeleccionadoId"
        :grupo-seleccionado-id="r.grupoSeleccionadoId"
        :email-manual="r.emailManual"
        :enviando="r.enviando"
        @actualizar-email-manual="r.emailManual = $event"
        @agregar-contacto="r.agregarContactoSeleccionado"
        @agregar-grupo="r.agregarGrupoSeleccionado"
        @agregar-email-manual="r.agregarEmailManual"
        @quitar-destinatario="r.quitarDestinatario"
      />

      <!-- Plantilla opcional -->
      <PlantillaFormulario
        :plantillas="r.plantillas"
        :plantilla-seleccionada-id="r.plantillaSeleccionadaId"
        :plantilla-seleccionada="r.plantillaSeleccionada"
        :valores="r.valoresPlantilla"
        :estado="r.estadoPlantilla"
        :variables-faltantes="r.variablesFaltantes"
        :puede-aplicar="r.puedeAplicar"
        :confirmacion-pendiente="r.confirmacionPendiente"
        :enviando="r.enviando"
        @solicitar-cambio-plantilla="r.solicitarCambioPlantilla"
        @actualizar-valor="r.actualizarValorPlantilla"
        @accion-principal="r.accionBotonPlantilla"
        @confirmar="r.confirmarAccionPendiente"
        @cancelar="r.cancelarAccionPendiente"
      />

      <!-- Sin plantilla: Asunto y Cuerpo normales, editables -->
      <template v-if="!r.plantillaSeleccionada">
        <label class="campo">
          Asunto
          <input
            v-model="r.asunto"
            type="text"
            placeholder="Asunto del correo"
            :disabled="r.enviando"
          />
        </label>

        <label class="campo">
          Cuerpo
          <textarea
            v-model="r.cuerpo"
            rows="8"
            placeholder="Escribe el cuerpo del correo"
            :disabled="r.enviando"
          ></textarea>
        </label>
      </template>

      <p v-if="r.aviso" class="aviso" role="status">{{ r.aviso }}</p>

      <!-- Adjuntos: guardamos la lista de rutas y metadatos elegidos -->
      <AdjuntosCampo
        :adjuntos="r.adjuntos"
        :enviando="r.enviando"
        @adjuntar="r.adjuntarArchivos"
        @quitar="r.quitarAdjunto"
      />

      <div class="acciones">
        <!-- Sin cuentas conectadas no se puede enviar -->
        <button
          type="button"
          class="btn-enviar"
          :disabled="props.cuentas.length === 0 || r.enviando"
          @click="r.enviar"
        >
          Enviar
        </button>
      </div>

      <p v-if="r.error" class="error" role="alert">{{ r.error }}</p>
      <p v-if="r.exito" class="exito" role="status">{{ r.exito }}</p>

      <!-- Confirmación en pantalla antes de enviar -->
      <PanelConfirmacion
        v-if="r.confirmacion"
        :confirmacion="r.confirmacion"
        :ocultar-destinatarios="r.ocultarDestinatarios"
        :enviando="r.enviando"
        @actualizar-ocultar-destinatarios="r.ocultarDestinatarios = $event"
        @confirmar="r.confirmarYEnviar"
        @volver="r.volverAEditar"
      />
    </div>
  </section>
</template>

<style scoped>
.vista-redactar {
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
  flex-direction: column;
  gap: 0.9rem;
}

.campo {
  display: flex;
  flex-direction: column;
  gap: 0.3rem;
  font-size: 0.9rem;
}

input,
select,
textarea {
  padding: 0.5rem 0.75rem;
  border: 1px solid #c0c0c0;
  border-radius: 6px;
  font: inherit;
  color: inherit;
  background-color: transparent;
}

textarea {
  resize: vertical;
  line-height: 1.5;
}

.acciones {
  display: flex;
  gap: 0.5rem;
}

.btn-enviar {
  padding: 0.55rem 1.25rem;
  border: none;
  border-radius: 6px;
  cursor: pointer;
  font: inherit;
  font-weight: 600;
  color: #ffffff;
  background-color: #646cff;
}

.btn-enviar:hover:not(:disabled) {
  background-color: #535bf2;
}

.btn-enviar:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.aviso-sin-cuentas {
  margin: 0;
  padding: 0.5rem 0.75rem;
  border: 1px dashed #c27a00;
  border-radius: 6px;
  color: #c27a00;
  font-size: 0.9rem;
  font-weight: 600;
}

.error {
  margin: 0;
  color: #d33a3a;
  font-weight: 600;
}

.exito {
  margin: 0;
  color: #1f7a3d;
  font-weight: 600;
}

.aviso {
  margin: 0;
  color: #c27a00;
  font-size: 0.85rem;
  font-weight: 600;
}

</style>
