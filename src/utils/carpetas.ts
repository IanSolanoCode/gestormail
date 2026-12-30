// Utilidades puras para mostrar las carpetas reales de Gmail en español,
// ordenadas y con el nombre amigable según su tipo (nunca por el nombre crudo).
import type { Carpeta } from "../types";

// Orden fijo de las carpetas especiales en la barra lateral.
export const ORDEN_CARPETAS_ESPECIALES = [
  "inbox",
  "flagged",
  "sent",
  "drafts",
  "junk",
  "trash",
  "important",
  "all",
] as const;

// Nombres amigables en español según el tipo detectado en Rust.
export const NOMBRES_CARPETA: Record<string, string> = {
  inbox: "Bandeja de entrada",
  flagged: "Destacados",
  sent: "Enviados",
  drafts: "Borradores",
  junk: "Spam",
  trash: "Papelera",
  important: "Importantes",
  all: "Todos los mensajes",
};

// Carpetas donde tiene sentido mostrar el contador de no leídos.
export const TIPOS_CON_NO_LEIDOS = new Set([
  "inbox",
  "junk",
  "drafts",
  "important",
]);

// Devuelve el nombre amigable de una carpeta a partir de su tipo; si es una
// etiqueta propia (o un tipo desconocido), usa su nombreVisible decodificado.
export function nombreAmigableCarpeta(carpeta: Carpeta): string {
  return NOMBRES_CARPETA[carpeta.tipo] ?? (carpeta.nombreVisible || carpeta.rutaImap);
}

// Nombre visible de la carpeta activa: usa su tipo si está cargada; si aún no
// llegó, Bandeja de entrada para INBOX y la ruta original para las demás.
export function nombreCarpetaSegunRuta(
  carpetas: Carpeta[],
  rutaImap: string,
): string {
  const encontrada = carpetas.find((carpeta) => carpeta.rutaImap === rutaImap);
  if (encontrada) {
    return nombreAmigableCarpeta(encontrada);
  }
  return rutaImap === "INBOX" ? "Bandeja de entrada" : rutaImap;
}
