// Recarga de contactos, grupos, plantillas y cuentas de Redactar sin borrar el
// borrador. Los refs viven en el padre (useRedactar) y se pasan aquí.

import { onActivated, onMounted, watch } from "vue";
import type { Ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import type { Contacto, Grupo, Plantilla } from "../../types";
import type { DestinatarioBorrador } from "../../utils/borrador";
import {
  reconciliarGruposBorrador,
  reconciliarPlantillaBorrador,
} from "../../utils/borrador";
import type { ConfirmacionPlantilla } from "../../utils/redactar";

export interface EstadoRecargaRedactar {
  contactos: Ref<Contacto[]>;
  grupos: Ref<Grupo[]>;
  plantillas: Ref<Plantilla[]>;
  destinatarios: Ref<DestinatarioBorrador[]>;
  contactosPorGrupo: Ref<Map<number, Contacto[]>>;
  plantillaSeleccionadaId: Ref<string>;
  plantillaEnBorrador: Ref<Plantilla | null>;
  valoresPlantilla: Ref<Record<string, string>>;
  estadoPlantilla: Ref<"rellenando" | "aplicada">;
  confirmacionPendiente: Ref<ConfirmacionPlantilla | null>;
  aviso: Ref<string>;
  error: Ref<string>;
  enviando: Ref<boolean>;
}

export function useRecargaRedactar(
  estado: EstadoRecargaRedactar,
  obtenerVersion: () => number,
  emitirRecargarCuentas: () => void,
) {
  const {
    contactos,
    grupos,
    plantillas,
    destinatarios,
    contactosPorGrupo,
    plantillaSeleccionadaId,
    plantillaEnBorrador,
    valoresPlantilla,
    estadoPlantilla,
    confirmacionPendiente,
    aviso,
    error,
    enviando,
  } = estado;

  let versionCarga = 0;
  let ultimaVersionRecarga = -1;
  let recargaPendiente = false;

  // Recarga datos sin borrar el borrador; si hay envío en curso lo aplaza.
  async function recargarDatosRedactar() {
    if (enviando.value) {
      recargaPendiente = true;
      return;
    }
    if (obtenerVersion() === ultimaVersionRecarga) {
      return;
    }
    ultimaVersionRecarga = obtenerVersion();
    const solicitud = ++versionCarga;
    aviso.value = "";
    try {
      const [contactosCargados, gruposCargados, plantillasCargadas] =
        await Promise.all([
          invoke<Contacto[]>("listar_contactos"),
          invoke<Grupo[]>("listar_grupos"),
          invoke<Plantilla[]>("listar_plantillas"),
        ]);
      if (solicitud !== versionCarga) return;

      const avisos: string[] = [];
      const resultadoPlantilla = reconciliarPlantillaBorrador(
        plantillaEnBorrador.value,
        plantillasCargadas,
      );
      if (resultadoPlantilla.estado === "cerrar") {
        const nombre = plantillaEnBorrador.value?.nombre ?? "";
        plantillaSeleccionadaId.value = "";
        valoresPlantilla.value = {};
        estadoPlantilla.value = "rellenando";
        confirmacionPendiente.value = null;
        plantillaEnBorrador.value = null;
        avisos.push(
          resultadoPlantilla.motivo === "eliminada"
            ? `La plantilla «${nombre}» ya no existe y se cerró.`
            : `La plantilla «${nombre}» cambió en Plantillas y se cerró.`,
        );
      }

      const resultadoGrupos = reconciliarGruposBorrador(
        destinatarios.value,
        gruposCargados,
      );
      if (resultadoGrupos.gruposEliminados.length > 0) {
        avisos.push("Se quitaron del borrador grupos que ya no existen.");
      }

      const miembrosPorGrupo = new Map<number, Contacto[]>();
      for (const grupoId of resultadoGrupos.gruposConservados) {
        const miembros = await invoke<Contacto[]>("contactos_de_grupo", {
          grupoId,
        });
        if (solicitud !== versionCarga) return;
        miembrosPorGrupo.set(grupoId, miembros);
      }

      const miembrosAnteriores = contactosPorGrupo.value;
      contactos.value = contactosCargados;
      grupos.value = gruposCargados;
      plantillas.value = plantillasCargadas;
      destinatarios.value = resultadoGrupos.destinatarios;
      const mapaFinal = new Map<number, Contacto[]>();
      for (const d of destinatarios.value) {
        if (d.tipo === "grupo") {
          const miembros =
            miembrosPorGrupo.get(d.grupoId) ??
            miembrosAnteriores.get(d.grupoId);
          if (miembros !== undefined) mapaFinal.set(d.grupoId, miembros);
        }
      }
      contactosPorGrupo.value = mapaFinal;
      aviso.value = avisos.join(" ");
      emitirRecargarCuentas();
    } catch (e) {
      if (solicitud === versionCarga) error.value = String(e);
    }
  }

  function reintentarRecargaPendiente() {
    if (!recargaPendiente) return;
    recargaPendiente = false;
    void recargarDatosRedactar();
  }

  onMounted(() => void recargarDatosRedactar());
  onActivated(() => void recargarDatosRedactar());
  watch(obtenerVersion, () => void recargarDatosRedactar());

  return { recargarDatosRedactar, reintentarRecargaPendiente };
}
