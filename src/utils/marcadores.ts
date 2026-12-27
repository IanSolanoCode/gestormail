// Funciones puras (sin estado ni acceso a Vue/Tauri) para trabajar con
// marcadores del tipo {{campo}} en asuntos y cuerpos de plantillas.

// extraerMarcadores devuelve los nombres únicos de los marcadores de un texto,
// en el mismo orden en que aparecen. Tolera espacios dentro de las llaves,
// por ejemplo {{ nombre }}.
export function extraerMarcadores(texto: string): string[] {
  // Explicación del patrón:
  //   \{\{        -> dos llaves literales de apertura
  //   \s*         -> espacios opcionales después de abrir
  //   ([^{}]+?)   -> grupo 1: el nombre, cualquier carácter que no sea llave
  //   \s*         -> espacios opcionales antes de cerrar
  //   \}\}        -> dos llaves literales de cierre
  // La bandera g permite encontrar todas las coincidencias del texto.
  const patron = /\{\{\s*([^{}]+?)\s*\}\}/g;
  const encontrados = new Set<string>();

  for (const coincidencia of texto.matchAll(patron)) {
    const nombre = coincidencia[1].trim();
    if (nombre !== "") {
      encontrados.add(nombre);
    }
  }

  // Set conserva el orden de inserción, así que respetamos el orden de aparición.
  return [...encontrados];
}

// marcadoresPendientes devuelve los nombres únicos de los marcadores que TODAVÍA
// quedan en el texto ({{campo}} sin rellenar), en el orden en que aparecen.
// Se usa sobre el asunto y el cuerpo FINALES, no sobre el texto base de la
// plantilla: solo debe avisarse de lo que el usuario va a enviar.
export function marcadoresPendientes(texto: string): string[] {
  return extraerMarcadores(texto);
}

// Detecta marcadores sin nombre: "{{}}" o "{{   }}" (llaves sin campo).
export function tieneMarcadoresVacios(texto: string): boolean {
  return /\{\{\s*\}\}/.test(texto);
}

// rellenarMarcadores reemplaza cada marcador {{campo}} por su valor.
// Si el valor no existe o está vacío, deja el marcador tal cual.
export function rellenarMarcadores(
  texto: string,
  valores: Record<string, string>,
): string {
  const patron = /\{\{\s*([^{}]+?)\s*\}\}/g;

  return texto.replace(patron, (coincidencia, nombre: string) => {
    const clave = nombre.trim();
    const valor = valores[clave];

    // Valor vacío o inexistente: conservamos el marcador original.
    if (!valor) {
      return coincidencia;
    }

    return valor;
  });
}
