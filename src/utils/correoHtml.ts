// Funciones puras de seguridad y construcción del HTML del correo.
// La configuración de DOMPurify, la CSP y los protocolos permitidos se
// conservan exactamente igual que antes de dividir el visor.

import DOMPurify from "dompurify";

// Limpia el HTML del correo: sin scripts, formularios, iframes ni objetos y
// solo permite enlaces/recursos http, https, mailto y data:image.
export function sanearHtmlCorreo(html: string): string {
  if (!html) {
    return "";
  }

  return DOMPurify.sanitize(html, {
    FORBID_TAGS: [
      "script",
      "form",
      "iframe",
      "object",
      "embed",
      "applet",
      "input",
      "button",
      "select",
      "textarea",
      "option",
      "base",
      "meta",
      "link",
    ],
    FORBID_ATTR: ["srcset"],
    ALLOWED_URI_REGEXP: /^(?:(?:https?|mailto):|data:image\/)/i,
    ALLOW_DATA_ATTR: false,
  }) as string;
}

// Detecta imágenes remotas (http, https o //) en un valor src.
export function esUrlRemota(valor: string): boolean {
  const url = valor.trim();
  return /^(https?:)?\/\//i.test(url);
}

// Detecta imágenes remotas en el HTML ya saneado.
// DOMParser no ejecuta scripts ni carga recursos del HTML parseado.
export function detectarImagenesRemotas(htmlSaneado: string): boolean {
  if (!htmlSaneado) {
    return false;
  }
  const doc = new DOMParser().parseFromString(htmlSaneado, "text/html");
  const imagenes = Array.from(doc.querySelectorAll("img"));
  return imagenes.some((img) => esUrlRemota(img.getAttribute("src") ?? ""));
}

// CSP dentro del iframe: default-src 'none' siempre; si se permiten imágenes
// https, img-src admite data: y https: (nunca http).
export function construirCsp(permitirImagenesHttps: boolean): string {
  return permitirImagenesHttps
    ? "default-src 'none'; img-src data: https:; style-src 'unsafe-inline'"
    : "default-src 'none'; img-src data:; style-src 'unsafe-inline'";
}

// Documento que se carga en el iframe con srcdoc.
export function construirSrcdoc(
  htmlSaneado: string,
  permitirImagenesHttps: boolean,
): string {
  const csp = construirCsp(permitirImagenesHttps);
  return (
    `<!doctype html><html><head><meta charset="utf-8">` +
    `<meta http-equiv="Content-Security-Policy" content="${csp}">` +
    `<style>html,body{margin:0;padding:0;}body{font-family:system-ui,sans-serif;line-height:1.5;overflow-wrap:anywhere;}` +
    `img{max-width:100%;height:auto;}a{color:#4f57e8;}table{max-width:100%;}pre{white-space:pre-wrap;}</style>` +
    `</head><body>${htmlSaneado}</body></html>`
  );
}

// Devuelve la URL normalizada si el enlace es http, https o mailto; si no, null.
export function obtenerUrlEnlacePermitido(href: string): string | null {
  let url: URL;
  try {
    url = new URL(href);
  } catch {
    return null;
  }

  const protocolo = url.protocol.toLowerCase();
  if (
    protocolo !== "http:" &&
    protocolo !== "https:" &&
    protocolo !== "mailto:"
  ) {
    return null;
  }
  return url.toString();
}

// Decide si un enlace se puede abrir (solo http, https o mailto).
export function esEnlacePermitido(href: string): boolean {
  return obtenerUrlEnlacePermitido(href) !== null;
}
