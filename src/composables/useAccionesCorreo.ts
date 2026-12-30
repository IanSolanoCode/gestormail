// Interfaz optimista de leído/favorito con su reversión si Rust falla.
// Recibe por parámetros el estado y las acciones de la bandeja para no
// acoplar los composables entre sí.

import { invoke } from "@tauri-apps/api/core";
import type { ComputedRef, Ref } from "vue";
import type { Correo, Cuenta, EstadoCarpeta } from "../types";
import {
  ajustarContadorNoLeidos,
  aplicarCambioEnLista,
  aplicarCambioEnSeleccionado,
  esMismoCorreo,
  revertirCampoEnLista,
  revertirCampoEnSeleccionado,
  type CampoCorreo,
  type CambiosCorreo,
} from "../utils/correos";

interface DependenciasAccionesCorreo {
  cuentaActiva: ComputedRef<Cuenta | null>;
  carpetaActiva: Ref<string>;
  correos: Ref<Correo[]>;
  correoSeleccionado: Ref<Correo | null>;
  estadosCarpetas: Ref<Record<string, EstadoCarpeta>>;
  cargarEstadosCarpetas: () => Promise<void>;
  mostrarAvisoError: (mensaje: string) => void;
  volverALista: () => void;
}

export function useAccionesCorreo(dependencias: DependenciasAccionesCorreo) {
  const {
    cuentaActiva,
    carpetaActiva,
    correos,
    correoSeleccionado,
    estadosCarpetas,
    cargarEstadosCarpetas,
    mostrarAvisoError,
    volverALista,
  } = dependencias;

  // Identifica el correo por cuenta + carpeta + uid antes de tocarlo.
  function esContextoActual(
    cuentaId: number,
    rutaImap: string,
    uid: number,
  ): boolean {
    return esMismoCorreo(
      {
        cuentaId: cuentaActiva.value?.id ?? null,
        rutaImap: carpetaActiva.value,
        uid,
      },
      { cuentaId, rutaImap, uid },
    );
  }

  function aplicarCambioEnCorreo(
    cuentaId: number,
    rutaImap: string,
    uid: number,
    cambios: CambiosCorreo,
  ) {
    if (!esContextoActual(cuentaId, rutaImap, uid)) {
      return;
    }
    correos.value = aplicarCambioEnLista(correos.value, uid, cambios);
    correoSeleccionado.value = aplicarCambioEnSeleccionado(
      correoSeleccionado.value,
      uid,
      cambios,
    );
  }

  // Revierte solo el campo intentado si sigue con el valor optimista, y siempre
  // identificando el correo por cuenta + carpeta + uid.
  function revertirCampoEnCorreo(
    cuentaId: number,
    rutaImap: string,
    uid: number,
    campo: CampoCorreo,
    valorIntentado: boolean,
    valorAnterior: boolean,
  ) {
    if (!esContextoActual(cuentaId, rutaImap, uid)) {
      return;
    }
    correos.value = revertirCampoEnLista(
      correos.value,
      uid,
      campo,
      valorIntentado,
      valorAnterior,
    );
    correoSeleccionado.value = revertirCampoEnSeleccionado(
      correoSeleccionado.value,
      uid,
      campo,
      valorIntentado,
      valorAnterior,
    );
  }

  // Ajusta el contador de no leídos de una carpeta (delta -1 o +1), sin bajar de 0.
  function ajustarNoLeidos(cuentaId: number, rutaImap: string, delta: number) {
    if (cuentaActiva.value?.id !== cuentaId) {
      return;
    }
    estadosCarpetas.value = ajustarContadorNoLeidos(
      estadosCarpetas.value,
      rutaImap,
      delta,
    );
  }

  // Cambia leído/no leído con interfaz optimista y revierte si Rust falla.
  async function cambiarLeidoCorreo(
    cuentaId: number,
    rutaImap: string,
    uid: number,
    nuevoLeido: boolean,
    correoReferencia: Correo,
  ) {
    const anterior = correoReferencia.leido;
    if (anterior === nuevoLeido) {
      return;
    }

    aplicarCambioEnCorreo(cuentaId, rutaImap, uid, { leido: nuevoLeido });
    ajustarNoLeidos(cuentaId, rutaImap, nuevoLeido ? -1 : 1);

    try {
      await invoke("marcar_leido", {
        cuentaId,
        rutaImap,
        uid,
        leido: nuevoLeido,
      });
    } catch (e) {
      revertirCampoEnCorreo(
        cuentaId,
        rutaImap,
        uid,
        "leido",
        nuevoLeido,
        anterior,
      );
      ajustarNoLeidos(cuentaId, rutaImap, nuevoLeido ? 1 : -1);
      mostrarAvisoError(`No se pudo actualizar el correo: ${String(e)}`);
    }
  }

  // Alterna favorito con interfaz optimista; tras éxito refresca contadores.
  async function alternarFavoritoCorreo(correo: Correo) {
    const cuentaId = cuentaActiva.value?.id;
    if (cuentaId === undefined) {
      return;
    }
    const rutaImap = carpetaActiva.value;
    const uid = correo.uid;
    const anterior = correo.favorito;
    const nuevo = !anterior;

    aplicarCambioEnCorreo(cuentaId, rutaImap, uid, { favorito: nuevo });

    try {
      await invoke("marcar_favorito", {
        cuentaId,
        rutaImap,
        uid,
        favorito: nuevo,
      });
      // Refresca en segundo plano los contadores (incluye Destacados).
      void cargarEstadosCarpetas();
    } catch (e) {
      revertirCampoEnCorreo(
        cuentaId,
        rutaImap,
        uid,
        "favorito",
        nuevo,
        anterior,
      );
      mostrarAvisoError(`No se pudo actualizar el correo: ${String(e)}`);
    }
  }

  // Emits: VisorCorreo alterna favorito del correo abierto.
  function alternarFavoritoSeleccionado() {
    if (correoSeleccionado.value) {
      void alternarFavoritoCorreo(correoSeleccionado.value);
    }
  }

  // Emits: VisorCorreo pide marcar como no leído y volver a la lista.
  function marcarSeleccionadoComoNoLeido() {
    const correo = correoSeleccionado.value;
    const cuentaId = cuentaActiva.value?.id;
    if (!correo || cuentaId === undefined) {
      return;
    }
    void cambiarLeidoCorreo(
      cuentaId,
      carpetaActiva.value,
      correo.uid,
      false,
      correo,
    );
    volverALista();
  }

  // Emits: VisorCorreo avisa de que ya marcó el correo como leído en Gmail.
  function correoMarcadoLeido(info: {
    cuentaId: number;
    rutaImap: string;
    uid: number;
  }) {
    const { cuentaId, rutaImap, uid } = info;
    const mismaCarpeta =
      cuentaActiva.value?.id === cuentaId && carpetaActiva.value === rutaImap;

    if (mismaCarpeta) {
      const actual = correos.value.find((correo) => correo.uid === uid);
      if (actual && !actual.leido) {
        aplicarCambioEnCorreo(cuentaId, rutaImap, uid, { leido: true });
        ajustarNoLeidos(cuentaId, rutaImap, -1);
      } else if (!actual) {
        ajustarNoLeidos(cuentaId, rutaImap, -1);
      }
    } else {
      // El usuario pudo cambiar de carpeta mientras se marcaba: solo contador.
      ajustarNoLeidos(cuentaId, rutaImap, -1);
    }
  }

  return {
    alternarFavoritoCorreo,
    alternarFavoritoSeleccionado,
    marcarSeleccionadoComoNoLeido,
    correoMarcadoLeido,
  };
}
