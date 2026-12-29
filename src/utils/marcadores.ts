// Funciones puras (sin estado ni acceso a Vue/Tauri) para las plantillas con
// variables: {{nombre}} representa un hueco que se rellena al usar la plantilla.

// Normaliza un nombre para comparar: recorta y colapsa espacios internos.
function normalizarNombre(nombre: string): string {
  return nombre.trim().replace(/\s+/g, " ");
}

// extraerVariables devuelve los nombres únicos en orden de aparición.
// Para comparar ignora mayúsculas y espacios de más; conserva la primera
// forma escrita (recortada y con espacios internos colapsados) para la etiqueta.
export function extraerVariables(texto: string): string[] {
  const patron = /\{\{([^{}]*)\}\}/g;
  const vistas = new Map<string, string>();

  for (const coincidencia of texto.matchAll(patron)) {
    const etiqueta = normalizarNombre(coincidencia[1]);
    if (etiqueta === "") {
      continue;
    }
    const clave = etiqueta.toLowerCase();
    if (!vistas.has(clave)) {
      vistas.set(clave, etiqueta);
    }
  }

  return [...vistas.values()];
}

// variablesSinValor devuelve, en orden, las variables que no tienen texto.
export function variablesSinValor(
  variables: string[],
  valores: Record<string, string>,
): string[] {
  const porClave = new Map<string, string>();
  for (const [nombre, valor] of Object.entries(valores)) {
    porClave.set(normalizarNombre(nombre).toLowerCase(), valor);
  }
  return variables.filter((variable) => {
    const valor = porClave.get(normalizarNombre(variable).toLowerCase());
    return valor === undefined || valor.trim() === "";
  });
}

// reemplazarVariables reemplaza cada aparición usando la misma normalización.
// Si falta un valor (o está vacío), deja la variable intacta. El valor se
// inserta como texto literal mediante una función de reemplazo.
export function reemplazarVariables(
  texto: string,
  valores: Record<string, string>,
): string {
  const porClave = new Map<string, string>();
  for (const [nombre, valor] of Object.entries(valores)) {
    const clave = normalizarNombre(nombre).toLowerCase();
    if (clave !== "") {
      porClave.set(clave, valor);
    }
  }

  return texto.replace(
    /\{\{([^{}]*)\}\}/g,
    (coincidencia, nombre: string) => {
      const etiqueta = normalizarNombre(nombre);
      const clave = etiqueta.toLowerCase();
      if (etiqueta === "" || !porClave.has(clave)) {
        return coincidencia;
      }
      const valor = porClave.get(clave);
      if (valor === undefined || valor.trim() === "") {
        return coincidencia;
      }
      return valor;
    },
  );
}

// llavesInvalidas devuelve true si hay {{}} o {{ }} vacías, "{{" sin cerrar,
// "}}" suelta o llaves anidadas.
export function llavesInvalidas(texto: string): boolean {
  // Quitamos solo parejas simples con un nombre no vacío; lo que sobre con
  // "{{" o "}}" indica llaves vacías, sin cerrar, sueltas o anidadas.
  const resto = texto.replace(
    /\{\{([^{}]*)\}\}/g,
    (coincidencia, contenido: string) =>
      contenido.trim() === "" ? coincidencia : "",
  );
  return resto.includes("{{") || resto.includes("}}");
}
