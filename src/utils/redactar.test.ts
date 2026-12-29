import { describe, expect, it } from "vitest";
import type { Contacto, Plantilla } from "../types";
import type { DestinatarioBorrador } from "./borrador";
import {
  calcularDestinatariosUnicos,
  construirSegmentosPlantilla,
  esEmailValido,
  formatearTamano,
  hayDatosPlantillaEscritos,
  resolverTextoPlantilla,
  validarEnvioRedactar,
  variablesUnicasPlantilla,
} from "./redactar";

describe("formatearTamano", () => {
  it("muestra B, KB y MB", () => {
    expect(formatearTamano(512)).toBe("512 B");
    expect(formatearTamano(2048)).toBe("2.0 KB");
    expect(formatearTamano(2 * 1024 * 1024)).toBe("2.0 MB");
  });
});

describe("esEmailValido", () => {
  it("acepta emails con formato básico y rechaza inválidos", () => {
    expect(esEmailValido("uno@ejemplo.com")).toBe(true);
    expect(esEmailValido("sin-arroba.ejemplo.com")).toBe(false);
    expect(esEmailValido("uno@ejemplo")).toBe(false);
    expect(esEmailValido("uno dos@ejemplo.com")).toBe(false);
  });
});

describe("calcularDestinatariosUnicos", () => {
  const contactos: Contacto[] = [
    { id: 1, nombre: "Uno", email: "uno@ejemplo.com" },
    { id: 2, nombre: "Dos", email: "DOS@ejemplo.com" },
  ];

  it("combina chips directos y de grupo sin duplicar y conserva el orden", () => {
    const destinatarios: DestinatarioBorrador[] = [
      {
        tipo: "email",
        clave: "tres@ejemplo.com",
        email: " tres@ejemplo.com ",
        texto: "tres@ejemplo.com",
      },
      { tipo: "grupo", clave: "grupo:10", grupoId: 10, texto: "Grupo: A" },
      {
        tipo: "email",
        clave: "uno@ejemplo.com",
        email: "UNO@ejemplo.com",
        texto: "UNO@ejemplo.com",
      },
    ];
    expect(
      calcularDestinatariosUnicos(destinatarios, new Map([[10, contactos]])),
    ).toEqual(["tres@ejemplo.com", "uno@ejemplo.com", "DOS@ejemplo.com"]);
  });

  it("ignora un chip de grupo sin miembros cargados", () => {
    const destinatarios: DestinatarioBorrador[] = [
      { tipo: "grupo", clave: "grupo:99", grupoId: 99, texto: "Grupo: B" },
    ];
    expect(calcularDestinatariosUnicos(destinatarios, new Map())).toEqual([]);
  });
});

describe("variablesUnicasPlantilla", () => {
  it("devuelve vacío sin plantilla", () => {
    expect(variablesUnicasPlantilla(null)).toEqual([]);
  });

  it("une asunto y cuerpo, normaliza y conserva el orden", () => {
    const plantilla: Plantilla = {
      id: 1,
      nombre: "Aviso",
      asunto: "Hola {{Nombre}}",
      cuerpo: "{{ nombre }} va a {{ciudad}}",
    };
    expect(variablesUnicasPlantilla(plantilla)).toEqual(["Nombre", "ciudad"]);
  });
});

describe("construirSegmentosPlantilla", () => {
  it("resalta valores y deja las variables vacías con llaves", () => {
    expect(
      construirSegmentosPlantilla("Hola {{nombre}}, ve a {{ciudad}}", {
        nombre: "Ana",
      }),
    ).toEqual([
      { texto: "Hola ", rellenado: false },
      { texto: "Ana", rellenado: true },
      { texto: ", ve a ", rellenado: false },
      { texto: "{{ciudad}}", rellenado: false },
    ]);
  });
});

describe("hayDatosPlantillaEscritos", () => {
  it("detecta estado aplicado o valores con texto", () => {
    expect(hayDatosPlantillaEscritos("aplicada", {})).toBe(true);
    expect(hayDatosPlantillaEscritos("rellenando", { a: "x" })).toBe(true);
    expect(hayDatosPlantillaEscritos("rellenando", { a: "  " })).toBe(false);
  });
});

describe("resolverTextoPlantilla", () => {
  it("resuelve asunto y cuerpo con valores literales", () => {
    const plantilla: Plantilla = {
      id: 1,
      nombre: "Aviso",
      asunto: "Hola {{nombre}}",
      cuerpo: "Paga {{importe}}",
    };
    expect(
      resolverTextoPlantilla(plantilla, { nombre: "$&", importe: "10" }),
    ).toEqual({ asunto: "Hola $&", cuerpo: "Paga 10" });
  });
});

describe("validarEnvioRedactar", () => {
  const base = {
    tieneCuenta: true,
    emails: ["uno@ejemplo.com"],
    plantillaActiva: false,
    estadoPlantilla: "rellenando" as const,
    variablesFaltantes: [],
    asunto: "Asunto",
    cuerpo: "Cuerpo",
  };

  it("devuelve null si los datos son válidos", () => {
    expect(validarEnvioRedactar(base)).toBeNull();
  });

  it("valida en orden cuenta, destinatarios, plantilla, asunto y llaves", () => {
    expect(validarEnvioRedactar({ ...base, tieneCuenta: false })).toBe(
      "Selecciona una cuenta de origen.",
    );
    expect(validarEnvioRedactar({ ...base, emails: [] })).toBe(
      "Agrega al menos un destinatario.",
    );
    expect(
      validarEnvioRedactar({
        ...base,
        emails: Array.from({ length: 101 }, (_, i) => `${i}@ejemplo.com`),
      }),
    ).toBe("No se pueden enviar a más de 100 destinatarios.");
    expect(
      validarEnvioRedactar({
        ...base,
        plantillaActiva: true,
        variablesFaltantes: ["nombre"],
      }),
    ).toBe("Faltan por rellenar: nombre");
    expect(
      validarEnvioRedactar({
        ...base,
        plantillaActiva: true,
        estadoPlantilla: "rellenando",
      }),
    ).toBe("Pulsa «Aplicar valores» para confirmar los datos de la plantilla.");
    expect(validarEnvioRedactar({ ...base, asunto: "  " })).toBe(
      "El asunto no puede estar vacío.",
    );
    expect(validarEnvioRedactar({ ...base, cuerpo: "Hola {{x}}" })).toBe(
      "Quedan llaves {{ }} en el asunto o el cuerpo. Rellénalas o bórralas.",
    );
  });
});
