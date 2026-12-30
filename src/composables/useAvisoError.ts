// Aviso discreto temporal para errores de acciones optimistas.

import { ref } from "vue";

export function useAvisoError() {
  const avisoError = ref("");
  let temporizadorAviso: number | undefined;

  // Muestra un aviso de error discreto durante unos segundos.
  function mostrarAvisoError(mensaje: string) {
    avisoError.value = mensaje;
    if (temporizadorAviso !== undefined) {
      window.clearTimeout(temporizadorAviso);
    }
    temporizadorAviso = window.setTimeout(() => {
      avisoError.value = "";
    }, 5000);
  }

  // Cancela el temporizador pendiente al desmontar.
  function limpiarAvisoError() {
    if (temporizadorAviso !== undefined) {
      window.clearTimeout(temporizadorAviso);
    }
  }

  return { avisoError, mostrarAvisoError, limpiarAvisoError };
}
