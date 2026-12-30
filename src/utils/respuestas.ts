// Funciones puras para preparar respuestas y reenvíos sin tocar la interfaz.

import type { CorreoCompleto } from "../types";
import { sanearHtmlCorreo } from "./correoHtml";
import { formatearFechaLarga } from "./correoFormato";

export type PrefijoAsunto = "Re" | "Fwd";
export type ModoCita = "responder" | "reenviar";

// Quita espacios sobrantes y compara emails en minúsculas.
function normalizarEmail(email: string): string {
  return email.trim().toLowerCase();
}

// Añade "Re: " o "Fwd: " solo si el asunto no empieza ya por un prefijo conocido.
export function prefijarAsunto(
  asunto: string,
  prefijo: PrefijoAsunto,
): string {
  const texto = asunto.trim();
  if (texto === "") {
    return `${prefijo}: (sin asunto)`;
  }
  if (/^(?:re|fwd|fw|rv):/i.test(asunto.trimStart())) {
    return asunto;
  }
  return `${prefijo}: ${texto}`;
}

// Limpia una lista de emails conservando el orden y descartando vacíos.
function limpiarEmails(emails: string[]): string[] {
  return emails.map((email) => email.trim()).filter((email) => email !== "");
}

// Destinatarios para "Responder": Reply-To si existe, si no el remitente;
// si el remitente soy yo, se usan los destinatarios Para originales.
export function destinatariosResponder(
  correo: CorreoCompleto,
  miEmail: string,
): string[] {
  const remitente = normalizarEmail(correo.remitenteEmail);
  const yo = normalizarEmail(miEmail);

  if (remitente !== "" && remitente === yo) {
    return limpiarEmails(correo.para);
  }
  const replyTo = limpiarEmails(correo.replyTo);
  if (replyTo.length > 0) {
    return replyTo;
  }
  return remitente !== "" ? [correo.remitenteEmail.trim()] : [];
}

// Destinatarios para "Responder a todos": lo anterior más Para y Cc originales,
// sin mi dirección, sin repetidos y normalizados a minúsculas.
export function destinatariosResponderATodos(
  correo: CorreoCompleto,
  miEmail: string,
): string[] {
  const yo = normalizarEmail(miEmail);
  const candidatos = [
    ...destinatariosResponder(correo, miEmail),
    ...correo.para,
    ...correo.cc,
  ];
  const vistos = new Set<string>();
  const resultado: string[] = [];

  for (const candidato of candidatos) {
    const email = normalizarEmail(candidato);
    if (email === "" || email === yo || vistos.has(email)) {
      continue;
    }
    vistos.add(email);
    resultado.push(email);
  }
  return resultado;
}

// Recorta una lista de identificadores a máximo 20 conservando el primero y
// los 19 últimos, igual que el backend.
function recortarReferencias(ids: string[]): string[] {
  if (ids.length <= 20) {
    return ids;
  }
  return [ids[0], ...ids.slice(ids.length - 19)];
}

// References original más el Message-ID original, sin repetir y máximo 20.
export function construirReferencias(correo: CorreoCompleto): string | null {
  const messageId = (correo.messageId ?? "").trim();
  if (messageId === "") {
    return null;
  }

  const originales = (correo.references ?? "")
    .split(/\s+/)
    .map((id) => id.trim())
    .filter((id) => id !== "");
  const vistas = new Set<string>();
  const ids: string[] = [];
  for (const id of [...originales, messageId]) {
    if (!vistas.has(id)) {
      vistas.add(id);
      ids.push(id);
    }
  }
  return recortarReferencias(ids).join(" ");
}

// Prepara el texto citado de una respuesta o un reenvío, con dos líneas en
// blanco arriba para que el usuario escriba su mensaje.
export function citarMensaje(
  correo: CorreoCompleto,
  textoPlano: string | null,
  modo: ModoCita,
): string {
  const texto = (textoPlano ?? "").replace(/\r\n?/g, "\n");
  const fecha = formatearFechaLarga(correo.fecha);
  const remitente = `${correo.remitente} <${correo.remitenteEmail}>`;

  if (modo === "responder") {
    const cabecera = `El ${fecha}, ${remitente} escribió:`;
    if (texto === "") {
      return `\n\n${cabecera}`;
    }
    const citado = texto
      .split("\n")
      .map((linea) => `> ${linea}`)
      .join("\n");
    return `\n\n${cabecera}\n${citado}`;
  }

  const cabecera = [
    "---------- Mensaje reenviado ----------",
    `De: ${remitente}`,
    `Fecha: ${fecha}`,
    `Asunto: ${correo.asunto}`,
    `Para: ${correo.para.join(", ")}`,
  ].join("\n");
  return texto === ""
    ? `\n\n${cabecera}`
    : `\n\n${cabecera}\n\n${texto}`;
}

// Convierte HTML ya saneado a texto usando un DOMParser sobre la cadena,
// sin insertar nada en el documento real.
export function htmlATexto(htmlSaneado: string): string {
  try {
    if (!htmlSaneado || typeof DOMParser === "undefined") {
      return "";
    }
    const limpio = sanearHtmlCorreo(htmlSaneado);
    if (!limpio) {
      return "";
    }
    const doc = new DOMParser().parseFromString(limpio, "text/html");
    if (!doc.body) {
      return "";
    }

    const partes: string[] = [];
    const bloques = new Set([
      "p",
      "div",
      "li",
      "tr",
      "h1",
      "h2",
      "h3",
      "h4",
      "h5",
      "h6",
      "blockquote",
      "pre",
      "section",
      "article",
      "header",
      "footer",
      "ul",
      "ol",
      "table",
    ]);

    const agregarSalto = () => {
      if (partes.length > 0 && partes[partes.length - 1] !== "\n") {
        partes.push("\n");
      }
    };

    const recorrer = (nodo: Node) => {
      if (nodo.nodeType === Node.TEXT_NODE) {
        partes.push(nodo.textContent ?? "");
        return;
      }
      if (nodo.nodeType !== Node.ELEMENT_NODE) {
        return;
      }
      const elemento = nodo as Element;
      const etiqueta = elemento.tagName.toLowerCase();
      if (
        etiqueta === "script" ||
        etiqueta === "style" ||
        etiqueta === "noscript"
      ) {
        return;
      }
      if (etiqueta === "br") {
        partes.push("\n");
        return;
      }
      const esBloque = bloques.has(etiqueta);
      if (esBloque) {
        agregarSalto();
      }
      for (const hijo of Array.from(elemento.childNodes)) {
        recorrer(hijo);
      }
      if (esBloque) {
        agregarSalto();
      }
    };

    for (const hijo of Array.from(doc.body.childNodes)) {
      recorrer(hijo);
    }

    return partes
      .join("")
      .replace(/\r\n?/g, "\n")
      .replace(/[ \t\f\v]+/g, " ")
      .replace(/ *\n */g, "\n")
      .split("\n")
      .map((linea) => linea.trim())
      .join("\n")
      .replace(/\n{3,}/g, "\n\n")
      .trim();
  } catch {
    return "";
  }
}
