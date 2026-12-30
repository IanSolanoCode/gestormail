// Funciones puras para la bandeja, sus contadores y la interfaz optimista.

import type { Correo, EstadoCarpeta } from "../types";

export type CampoCorreo = "leido" | "favorito";
export type CambiosCorreo = Partial<Pick<Correo, CampoCorreo>>;

export interface ContextoCorreo {
  cuentaId: number | null;
  rutaImap: string;
  uid: number;
}

export interface IdentificadorCorreo {
  cuentaId: number;
  rutaImap: string;
  uid: number;
}

// Indica si el contexto actual (cuenta, carpeta y uid) coincide con el objetivo.
export function esMismoCorreo(
  actual: ContextoCorreo,
  objetivo: IdentificadorCorreo,
): boolean {
  return (
    actual.cuentaId === objetivo.cuentaId &&
    actual.rutaImap === objetivo.rutaImap &&
    actual.uid === objetivo.uid
  );
}

// Aplica cambios (leído/favorito) al correo con ese uid en una lista nueva.
export function aplicarCambioEnLista(
  correos: Correo[],
  uid: number,
  cambios: CambiosCorreo,
): Correo[] {
  return correos.map((correo) =>
    correo.uid === uid ? { ...correo, ...cambios } : correo,
  );
}

// Aplica los mismos cambios al correo seleccionado si coincide con el uid.
export function aplicarCambioEnSeleccionado(
  seleccionado: Correo | null,
  uid: number,
  cambios: CambiosCorreo,
): Correo | null {
  if (seleccionado?.uid !== uid) {
    return seleccionado;
  }
  return { ...seleccionado, ...cambios };
}

// Revierte solo el campo intentado si el correo sigue con el valor optimista.
export function revertirCampoEnLista(
  correos: Correo[],
  uid: number,
  campo: CampoCorreo,
  valorIntentado: boolean,
  valorAnterior: boolean,
): Correo[] {
  const revertir = (correo: Correo): Correo =>
    correo.uid === uid && correo[campo] === valorIntentado
      ? { ...correo, [campo]: valorAnterior }
      : correo;
  return correos.map(revertir);
}

// Revierte solo el campo intentado en el correo seleccionado si coincide.
export function revertirCampoEnSeleccionado(
  seleccionado: Correo | null,
  uid: number,
  campo: CampoCorreo,
  valorIntentado: boolean,
  valorAnterior: boolean,
): Correo | null {
  if (
    seleccionado?.uid !== uid ||
    seleccionado[campo] !== valorIntentado
  ) {
    return seleccionado;
  }
  return { ...seleccionado, [campo]: valorAnterior };
}

// Ajusta el contador de no leídos de una carpeta (delta -1 o +1), sin bajar de 0.
export function ajustarContadorNoLeidos(
  estados: Record<string, EstadoCarpeta>,
  rutaImap: string,
  delta: number,
): Record<string, EstadoCarpeta> {
  const actual = estados[rutaImap];
  if (!actual) {
    return estados;
  }
  return {
    ...estados,
    [rutaImap]: {
      ...actual,
      noLeidos: Math.max(0, actual.noLeidos + delta),
    },
  };
}

// Combina una página nueva de correos con los ya cargados sin duplicar UIDs.
export function combinarPaginaCorreos(
  existentes: Correo[],
  nuevos: Correo[],
): Correo[] {
  const vistos = new Set(existentes.map((correo) => correo.uid));
  return [...existentes, ...nuevos.filter((correo) => !vistos.has(correo.uid))];
}

// Rango visible del encabezado, por ejemplo "1–50 de 123".
export function formatearRangoCorreos(
  total: number,
  cantidadVisible: number,
): string {
  if (total <= 0 || cantidadVisible <= 0) {
    return "";
  }
  return `1–${cantidadVisible} de ${total}`;
}
