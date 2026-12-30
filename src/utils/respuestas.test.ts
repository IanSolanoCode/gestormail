import { describe, expect, it } from "vitest";
import type { CorreoCompleto } from "../types";
import { formatearFechaLarga } from "./correoFormato";
import {
  citarMensaje,
  construirReferencias,
  destinatariosResponder,
  destinatariosResponderATodos,
  prefijarAsunto,
} from "./respuestas";

function correo(overrides: Partial<CorreoCompleto> = {}): CorreoCompleto {
  return {
    uid: 1,
    remitente: "Ana",
    remitenteEmail: "ana@ejemplo.com",
    para: ["destino@ejemplo.com"],
    cc: [],
    messageId: "<original@ejemplo.com>",
    references: null,
    replyTo: [],
    asunto: "Asunto",
    fecha: "2026-12-29T10:00:00Z",
    textoPlano: "Hola",
    html: null,
    adjuntos: [],
    ...overrides,
  };
}

describe("prefijarAsunto", () => {
  it("añade Re: y Fwd: cuando no hay prefijo", () => {
    expect(prefijarAsunto("Hola", "Re")).toBe("Re: Hola");
    expect(prefijarAsunto("Hola", "Fwd")).toBe("Fwd: Hola");
    expect(prefijarAsunto("  Hola  ", "Re")).toBe("Re: Hola");
  });

  it("no duplica prefijos Re, RE, Fwd, FW, Fw ni RV sin importar mayúsculas", () => {
    expect(prefijarAsunto("Re: Hola", "Re")).toBe("Re: Hola");
    expect(prefijarAsunto("RE: Hola", "Re")).toBe("RE: Hola");
    expect(prefijarAsunto("Fwd: Hola", "Re")).toBe("Fwd: Hola");
    expect(prefijarAsunto("FW: Hola", "Fwd")).toBe("FW: Hola");
    expect(prefijarAsunto("Fw: Hola", "Fwd")).toBe("Fw: Hola");
    expect(prefijarAsunto("RV: Hola", "Re")).toBe("RV: Hola");
    expect(prefijarAsunto("  re: Hola", "Re")).toBe("  re: Hola");
    expect(prefijarAsunto("  FwD: Hola", "Fwd")).toBe("  FwD: Hola");
  });

  it("usa (sin asunto) si el asunto está vacío o solo tiene espacios", () => {
    expect(prefijarAsunto("", "Re")).toBe("Re: (sin asunto)");
    expect(prefijarAsunto("   ", "Fwd")).toBe("Fwd: (sin asunto)");
  });
});

describe("destinatariosResponder", () => {
  it("usa Reply-To si existe y si no el remitente", () => {
    expect(
      destinatariosResponder(
        correo({ replyTo: ["respuesta@ejemplo.com", "otra@ejemplo.com"] }),
        "yo@ejemplo.com",
      ),
    ).toEqual(["respuesta@ejemplo.com", "otra@ejemplo.com"]);

    expect(
      destinatariosResponder(correo({ replyTo: [] }), "yo@ejemplo.com"),
    ).toEqual(["ana@ejemplo.com"]);
  });

  it("si el remitente soy yo, responde a los destinatarios Para originales", () => {
    const propio = correo({
      remitenteEmail: "YO@EJEMPLO.COM",
      replyTo: ["respuesta@ejemplo.com"],
      para: ["uno@ejemplo.com", "dos@ejemplo.com"],
    });
    expect(destinatariosResponder(propio, " yo@ejemplo.com ")).toEqual([
      "uno@ejemplo.com",
      "dos@ejemplo.com",
    ]);
  });

  it("devuelve una lista vacía si no hay remitente ni Reply-To", () => {
    expect(
      destinatariosResponder(
        correo({ remitenteEmail: "", replyTo: [], para: [] }),
        "yo@ejemplo.com",
      ),
    ).toEqual([]);
  });
});

describe("destinatariosResponderATodos", () => {
  it("añade Para y Cc sin mi dirección ni repetidos y normaliza mayúsculas", () => {
    const original = correo({
      remitenteEmail: "ana@ejemplo.com",
      replyTo: [],
      para: [
        "Uno@Ejemplo.com",
        "YO@EJEMPLO.COM",
        "dos@ejemplo.com",
      ],
      cc: ["DOS@ejemplo.com", "Tres@Ejemplo.com", "yo@ejemplo.com "],
    });
    expect(destinatariosResponderATodos(original, "yo@ejemplo.com")).toEqual([
      "ana@ejemplo.com",
      "uno@ejemplo.com",
      "dos@ejemplo.com",
      "tres@ejemplo.com",
    ]);
  });

  it("incluye Reply-To, Para y Cc sin duplicar y quita mi dirección", () => {
    const original = correo({
      remitenteEmail: "ana@ejemplo.com",
      replyTo: ["Respuesta@Ejemplo.com"],
      para: ["respuesta@ejemplo.com", "otro@ejemplo.com"],
      cc: ["OTRO@ejemplo.com", "cc@ejemplo.com", "yo@ejemplo.com"],
    });
    expect(destinatariosResponderATodos(original, " yo@ejemplo.com ")).toEqual([
      "respuesta@ejemplo.com",
      "otro@ejemplo.com",
      "cc@ejemplo.com",
    ]);
  });

  it("si el remitente soy yo, usa Para y Cc originales sin incluirme", () => {
    const original = correo({
      remitenteEmail: "yo@ejemplo.com",
      para: ["uno@ejemplo.com", "YO@ejemplo.com"],
      cc: ["uno@ejemplo.com", "cc@ejemplo.com"],
    });
    expect(destinatariosResponderATodos(original, "yo@ejemplo.com")).toEqual([
      "uno@ejemplo.com",
      "cc@ejemplo.com",
    ]);
  });
});

describe("construirReferencias", () => {
  it("devuelve null si no hay messageId", () => {
    expect(
      construirReferencias(
        correo({ messageId: null, references: "<raiz@ejemplo.com>" }),
      ),
    ).toBeNull();
    expect(construirReferencias(correo({ messageId: "   " }))).toBeNull();
  });

  it("añade el messageId a las referencias originales sin repetir", () => {
    expect(
      construirReferencias(
        correo({
          messageId: "<original@ejemplo.com>",
          references: "<raiz@ejemplo.com>",
        }),
      ),
    ).toBe("<raiz@ejemplo.com> <original@ejemplo.com>");
  });

  it("no repite ids existentes ni el messageId original", () => {
    expect(
      construirReferencias(
        correo({
          messageId: "<original@ejemplo.com>",
          references:
            "<raiz@ejemplo.com> <original@ejemplo.com> <raiz@ejemplo.com>",
        }),
      ),
    ).toBe("<raiz@ejemplo.com> <original@ejemplo.com>");
  });

  it("limita a 20 conservando el primero y los 19 últimos", () => {
    const referencias = Array.from(
      { length: 25 },
      (_, i) => `<r${i}@ejemplo.com>`,
    ).join(" ");
    const resultado = construirReferencias(
      correo({
        messageId: "<original@ejemplo.com>",
        references: referencias,
      }),
    );
    const ids = resultado?.split(" ") ?? [];
    expect(ids).toHaveLength(20);
    expect(ids[0]).toBe("<r0@ejemplo.com>");
    expect(ids[1]).toBe("<r7@ejemplo.com>");
    expect(ids[19]).toBe("<original@ejemplo.com>");
  });

  it("solo con messageId devuelve ese identificador", () => {
    expect(
      construirReferencias(
        correo({ messageId: "<original@ejemplo.com>", references: null }),
      ),
    ).toBe("<original@ejemplo.com>");
  });
});

describe("citarMensaje", () => {
  const original = correo({
    remitente: "Ana",
    remitenteEmail: "ana@ejemplo.com",
    asunto: "Reunión",
    para: ["uno@ejemplo.com", "dos@ejemplo.com"],
    fecha: "2026-12-29T10:00:00Z",
  });
  const fecha = formatearFechaLarga(original.fecha);

  it("cita una respuesta con varias líneas y líneas vacías", () => {
    expect(citarMensaje(original, "Hola\n\nMundo", "responder")).toBe(
      `\n\nEl ${fecha}, Ana <ana@ejemplo.com> escribió:\n> Hola\n> \n> Mundo`,
    );
  });

  it("cita una respuesta con texto vacío sin añadir líneas con >", () => {
    expect(citarMensaje(original, "", "responder")).toBe(
      `\n\nEl ${fecha}, Ana <ana@ejemplo.com> escribió:`,
    );
  });

  it("reenvía con el bloque de cabecera y el texto sin >", () => {
    expect(citarMensaje(original, "Hola\nMundo", "reenviar")).toBe(
      `\n\n---------- Mensaje reenviado ----------\n` +
        `De: Ana <ana@ejemplo.com>\n` +
        `Fecha: ${fecha}\n` +
        `Asunto: Reunión\n` +
        `Para: uno@ejemplo.com, dos@ejemplo.com\n\n` +
        `Hola\nMundo`,
    );
  });

  it("reenvía con texto vacío dejando solo el bloque de cabecera", () => {
    expect(citarMensaje(original, "", "reenviar")).toBe(
      `\n\n---------- Mensaje reenviado ----------\n` +
        `De: Ana <ana@ejemplo.com>\n` +
        `Fecha: ${fecha}\n` +
        `Asunto: Reunión\n` +
        `Para: uno@ejemplo.com, dos@ejemplo.com`,
    );
  });
});
