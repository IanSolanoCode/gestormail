// Funciones puras (sin estado ni acceso a Vue/Tauri) para las plantillas:
// lo que va entre {{ y }} es texto editable que se conserva sin las llaves.

// quitarLlaves reemplaza cada {{ ... }} por su contenido recortado.
// Los {{}} o {{ }} vacíos desaparecen sin dejar nada.
export function quitarLlaves(texto: string): string {
  return texto.replace(
    /\{\{\s*([\s\S]*?)\s*\}\}/g,
    (_coincidencia, contenido: string) => contenido.trim(),
  );
}

// llavesSinResolver devuelve true si quedan "{{" o "}}" sueltos o sin pareja.
export function llavesSinResolver(texto: string): boolean {
  // Quitamos solo parejas simples (sin llaves dentro) y miramos si sobran.
  const sinParejas = texto.replace(/\{\{[^{}]*\}\}/g, "");
  return sinParejas.includes("{{") || sinParejas.includes("}}");
}
