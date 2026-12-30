import { describe, expect, it } from "vitest";
import type { Carpeta } from "../types";
import { nombreAmigableCarpeta, nombreCarpetaSegunRuta } from "./carpetas";

function carpeta(
  rutaImap: string,
  tipo: string,
  nombreVisible = rutaImap,
): Carpeta {
  return { nombre: rutaImap, nombreVisible, rutaImap, tipo };
}

describe("nombreAmigableCarpeta", () => {
  it("usa el nombre en español según el tipo", () => {
    expect(nombreAmigableCarpeta(carpeta("INBOX", "inbox"))).toBe(
      "Bandeja de entrada",
    );
    expect(nombreAmigableCarpeta(carpeta("[Gmail]/Sent Mail", "sent"))).toBe(
      "Enviados",
    );
    expect(nombreAmigableCarpeta(carpeta("[Gmail]/All Mail", "all"))).toBe(
      "Todos los mensajes",
    );
  });

  it("usa nombreVisible para etiquetas y rutaImap si falta", () => {
    expect(
      nombreAmigableCarpeta(carpeta("Label_1", "etiqueta", "Trabajo")),
    ).toBe("Trabajo");
    expect(nombreAmigableCarpeta(carpeta("Label_2", "etiqueta", ""))).toBe(
      "Label_2",
    );
  });
});

describe("nombreCarpetaSegunRuta", () => {
  const carpetas = [
    carpeta("INBOX", "inbox", "Bandeja de entrada"),
    carpeta("Label_1", "etiqueta", "Trabajo"),
  ];

  it("encuentra la carpeta por ruta y devuelve su nombre visible", () => {
    expect(nombreCarpetaSegunRuta(carpetas, "Label_1")).toBe("Trabajo");
    expect(nombreCarpetaSegunRuta(carpetas, "INBOX")).toBe(
      "Bandeja de entrada",
    );
  });

  it("si aún no llegó usa Bandeja de entrada para INBOX o la ruta tal cual", () => {
    expect(nombreCarpetaSegunRuta([], "INBOX")).toBe("Bandeja de entrada");
    expect(nombreCarpetaSegunRuta([], "Label_9")).toBe("Label_9");
  });
});
