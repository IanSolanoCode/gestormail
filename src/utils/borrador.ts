// Funciones puras para reconciliar el borrador de Redactar con datos recargados.

import type { Grupo, Plantilla } from "../types";

export type DestinatarioBorrador =
  | { tipo: "email"; clave: string; email: string; texto: string }
  | { tipo: "grupo"; clave: string; grupoId: number; texto: string };

export interface ResultadoPlantillaBorrador {
  estado: "mantener" | "cerrar";
  motivo: "eliminada" | "cambiada" | null;
}

// Decide si la plantilla elegida en el borrador sigue igual tras recargarla.
export function reconciliarPlantillaBorrador(
  plantillaEnBorrador: Plantilla | null,
  plantillas: Plantilla[],
): ResultadoPlantillaBorrador {
  if (plantillaEnBorrador === null) {
    return { estado: "mantener", motivo: null };
  }

  const actual = plantillas.find((p) => p.id === plantillaEnBorrador.id);
  if (!actual) {
    return { estado: "cerrar", motivo: "eliminada" };
  }
  if (
    actual.nombre !== plantillaEnBorrador.nombre ||
    actual.asunto !== plantillaEnBorrador.asunto ||
    actual.cuerpo !== plantillaEnBorrador.cuerpo
  ) {
    return { estado: "cerrar", motivo: "cambiada" };
  }
  return { estado: "mantener", motivo: null };
}

export interface ResultadoGruposBorrador {
  destinatarios: DestinatarioBorrador[];
  gruposEliminados: number[];
  gruposConservados: number[];
}

// Quita los chips de grupos que ya no existen, actualiza su nombre si cambió y
// devuelve los ids de los grupos que siguen en el borrador para refrescar miembros.
export function reconciliarGruposBorrador(
  destinatarios: DestinatarioBorrador[],
  grupos: Grupo[],
): ResultadoGruposBorrador {
  const porId = new Map(grupos.map((grupo) => [grupo.id, grupo]));
  const resultado: DestinatarioBorrador[] = [];
  const gruposEliminados: number[] = [];
  const gruposConservados: number[] = [];
  const vistos = new Set<number>();

  for (const destinatario of destinatarios) {
    if (destinatario.tipo === "email") {
      resultado.push(destinatario);
      continue;
    }

    const grupo = porId.get(destinatario.grupoId);
    if (!grupo) {
      gruposEliminados.push(destinatario.grupoId);
      continue;
    }

    if (!vistos.has(destinatario.grupoId)) {
      vistos.add(destinatario.grupoId);
      gruposConservados.push(destinatario.grupoId);
    }
    resultado.push({
      ...destinatario,
      texto: `Grupo: ${grupo.nombre}`,
    });
  }

  return { destinatarios: resultado, gruposEliminados, gruposConservados };
}
