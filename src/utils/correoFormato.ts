// Formato de fechas para el visor de correo.

// Muestra la fecha ISO del correo en formato largo en español.
export function formatearFechaLarga(fecha: string): string {
  if (!fecha) {
    return "";
  }
  const valor = new Date(fecha);
  if (Number.isNaN(valor.getTime())) {
    return fecha;
  }
  return valor.toLocaleString("es-ES", {
    dateStyle: "long",
    timeStyle: "short",
  });
}
