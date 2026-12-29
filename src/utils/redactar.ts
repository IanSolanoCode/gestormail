// Funciones puras (sin estado ni acceso a Vue/Tauri) para la pantalla Redactar.

import type { Adjunto, Contacto, Cuenta, Plantilla } from "../types";
import type { DestinatarioBorrador } from "./borrador";
import { extraerVariables, reemplazarVariables } from "./marcadores";

// Límite habitual de Gmail para adjuntos: solo se usa para avisar.
export const LIMITE_ADJUNTOS = 25 * 1024 * 1024;

// Convierte bytes a un texto legible en B, KB o MB.
export function formatearTamano(bytes: number): string {
  if (bytes < 1024) {
    return `${bytes} B`;
  }
  if (bytes < 1024 * 1024) {
    return `${(bytes / 1024).toFixed(1)} KB`;
  }
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

// Validación sencilla del formato de email escrito a mano.
export function esEmailValido(email: string): boolean {
  return /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email);
}

// Lista de emails únicos a partir de chips directos y grupos ya resueltos.
// Normaliza con trim y minúsculas y conserva el orden de aparición.
export function calcularDestinatariosUnicos(
  destinatarios: DestinatarioBorrador[],
  contactosPorGrupo: Map<number, Contacto[]>,
): string[] {
  const porClave = new Map<string, string>();

  const agregar = (email: string) => {
    const limpio = email.trim();
    const clave = limpio.toLowerCase();
    if (limpio !== "" && !porClave.has(clave)) {
      porClave.set(clave, limpio);
    }
  };

  for (const destinatario of destinatarios) {
    if (destinatario.tipo === "email") {
      agregar(destinatario.email);
    } else {
      const miembros = contactosPorGrupo.get(destinatario.grupoId) ?? [];
      for (const contacto of miembros) {
        agregar(contacto.email);
      }
    }
  }

  return [...porClave.values()];
}

// Clave para comparar variables ignorando mayúsculas y espacios de más.
export function claveVariable(nombre: string): string {
  return nombre.trim().replace(/\s+/g, " ").toLowerCase();
}

// Variables únicas de una plantilla (asunto y cuerpo) en orden de aparición.
export function variablesUnicasPlantilla(
  plantilla: Plantilla | null,
): string[] {
  if (!plantilla) {
    return [];
  }
  const resultado: string[] = [];
  const vistas = new Set<string>();
  const nombres = [
    ...extraerVariables(plantilla.asunto),
    ...extraerVariables(plantilla.cuerpo),
  ];
  for (const nombre of nombres) {
    const clave = claveVariable(nombre);
    if (!vistas.has(clave)) {
      vistas.add(clave);
      resultado.push(nombre);
    }
  }
  return resultado;
}

export interface SegmentoPlantilla {
  texto: string;
  rellenado: boolean;
}

// Parte el texto de la plantilla en segmentos: los valores encontrados se
// marcan como rellenados y las variables vacías conservan sus llaves.
export function construirSegmentosPlantilla(
  texto: string,
  valores: Record<string, string>,
): SegmentoPlantilla[] {
  const porClave = new Map<string, string>();
  for (const [nombre, valor] of Object.entries(valores)) {
    porClave.set(claveVariable(nombre), valor);
  }

  const segmentos: SegmentoPlantilla[] = [];
  const patron = /\{\{([^{}]*)\}\}/g;
  let ultimo = 0;

  for (const coincidencia of texto.matchAll(patron)) {
    const indice = coincidencia.index ?? 0;
    if (indice > ultimo) {
      segmentos.push({ texto: texto.slice(ultimo, indice), rellenado: false });
    }
    const valor = porClave.get(claveVariable(coincidencia[1]));
    if (valor !== undefined && valor.trim() !== "") {
      segmentos.push({ texto: valor, rellenado: true });
    } else {
      segmentos.push({ texto: coincidencia[0], rellenado: false });
    }
    ultimo = indice + coincidencia[0].length;
  }

  if (ultimo < texto.length) {
    segmentos.push({ texto: texto.slice(ultimo), rellenado: false });
  }
  return segmentos;
}

// Indica si el formulario de plantilla ya tiene valores escritos o aplicados.
export function hayDatosPlantillaEscritos(
  estado: "rellenando" | "aplicada",
  valores: Record<string, string>,
): boolean {
  return (
    estado === "aplicada" ||
    Object.values(valores).some((valor) => valor.trim() !== "")
  );
}

// Sustituye las variables de la plantilla por sus valores literales.
export function resolverTextoPlantilla(
  plantilla: Plantilla,
  valores: Record<string, string>,
): { asunto: string; cuerpo: string } {
  return {
    asunto: reemplazarVariables(plantilla.asunto, valores),
    cuerpo: reemplazarVariables(plantilla.cuerpo, valores),
  };
}

export interface ConfirmacionEnvio {
  origen: Cuenta;
  emails: string[];
  asunto: string;
  cuerpo: string;
  adjuntos: Adjunto[];
}

export type ConfirmacionPlantilla =
  | { tipo: "aplicar" }
  | { tipo: "cambiar"; plantillaId: string };

export interface DatosValidacionEnvio {
  tieneCuenta: boolean;
  emails: string[];
  plantillaActiva: boolean;
  estadoPlantilla: "rellenando" | "aplicada";
  variablesFaltantes: string[];
  asunto: string;
  cuerpo: string;
}

// Valida el envío en orden y devuelve el primer error o null si todo está bien.
export function validarEnvioRedactar(
  datos: DatosValidacionEnvio,
): string | null {
  if (!datos.tieneCuenta) {
    return "Selecciona una cuenta de origen.";
  }
  if (datos.emails.length === 0) {
    return "Agrega al menos un destinatario.";
  }
  if (datos.emails.length > 100) {
    return "No se pueden enviar a más de 100 destinatarios.";
  }
  if (datos.plantillaActiva && datos.estadoPlantilla === "rellenando") {
    if (datos.variablesFaltantes.length > 0) {
      return `Faltan por rellenar: ${datos.variablesFaltantes.join(", ")}`;
    }
    return "Pulsa «Aplicar valores» para confirmar los datos de la plantilla.";
  }
  if (datos.asunto.trim() === "") {
    return "El asunto no puede estar vacío.";
  }
  if (
    [datos.asunto, datos.cuerpo].some(
      (texto) => texto.includes("{{") || texto.includes("}}"),
    )
  ) {
    return "Quedan llaves {{ }} en el asunto o el cuerpo. Rellénalas o bórralas.";
  }
  return null;
}
