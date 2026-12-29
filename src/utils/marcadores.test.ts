import { describe, expect, it } from "vitest";
import {
  extraerVariables,
  llavesInvalidas,
  reemplazarVariables,
  variablesSinValor,
} from "./marcadores";

describe("extraerVariables", () => {
  it("devuelve una lista vacía si no hay variables", () => {
    expect(extraerVariables("Hola, este texto no tiene variables.")).toEqual(
      [],
    );
  });

  it("detecta {{nombre}} y {{ nombre }}", () => {
    expect(extraerVariables("Hola {{nombre}}")).toEqual(["nombre"]);
    expect(extraerVariables("Hola {{ nombre }}")).toEqual(["nombre"]);
  });

  it("recorta varios espacios alrededor del nombre", () => {
    expect(extraerVariables("Te toca {{  caminar  }} hoy")).toEqual([
      "caminar",
    ]);
  });

  it("devuelve una sola vez la misma variable repetida", () => {
    expect(extraerVariables("{{nombre}} y de nuevo {{ nombre }}")).toEqual([
      "nombre",
    ]);
  });

  it("trata mayúsculas y espacios internos como la misma variable", () => {
    expect(extraerVariables("{{Nombre}} y {{ nombre }}")).toEqual(["Nombre"]);
    expect(
      extraerVariables("{{ nombre   cliente }} y {{ Nombre Cliente }}"),
    ).toEqual(["nombre cliente"]);
  });

  it("acepta tildes, guion bajo y números", () => {
    expect(
      extraerVariables("{{año}} {{nombre_cliente}} {{dato2}}"),
    ).toEqual(["año", "nombre_cliente", "dato2"]);
  });

  it("conserva el orden de aparición en una línea", () => {
    expect(extraerVariables("{{nombre}} va a {{ciudad}} con {{edad}}")).toEqual(
      ["nombre", "ciudad", "edad"],
    );
  });

  it("respeta saltos de línea y orden", () => {
    expect(
      extraerVariables("Hola {{nombre}},\n\nTu ciudad es {{ ciudad }}."),
    ).toEqual(["nombre", "ciudad"]);
  });
});

describe("reemplazarVariables", () => {
  it("reemplaza todas las apariciones con la misma normalización", () => {
    expect(
      reemplazarVariables("Hola {{ Nombre }}, adiós {{nombre}}", {
        Nombre: "Ana",
      }),
    ).toBe("Hola Ana, adiós Ana");
  });

  it("reemplaza variables con tildes, guion bajo y números", () => {
    expect(
      reemplazarVariables("El {{año}} de {{nombre_cliente}} es {{dato2}}", {
        año: "2026",
        nombre_cliente: "Ana",
        dato2: "favorable",
      }),
    ).toBe("El 2026 de Ana es favorable");
  });

  it("respeta saltos de línea alrededor de las variables", () => {
    expect(
      reemplazarVariables("Hola {{nombre}},\n\nTe toca {{caminar}}.", {
        nombre: "Ana",
        caminar: "correr",
      }),
    ).toBe("Hola Ana,\n\nTe toca correr.");
  });

  it("trata el valor como texto literal con $& y $1", () => {
    expect(
      reemplazarVariables("Hola {{nombre}}", { nombre: "$& y $1 $$" }),
    ).toBe("Hola $& y $1 $$");
  });

  it("no vuelve a interpretar llaves dentro del valor insertado", () => {
    expect(
      reemplazarVariables("Hola {{saludo}} y {{otra}}", {
        saludo: "{{x}}",
        otra: "mundo",
      }),
    ).toBe("Hola {{x}} y mundo");
  });

  it("deja intacta una variable sin valor", () => {
    expect(reemplazarVariables("Hola {{nombre}}", {})).toBe(
      "Hola {{nombre}}",
    );
    expect(
      reemplazarVariables("Hola {{nombre}} y {{otra}}", {
        nombre: "",
        otra: "Ana",
      }),
    ).toBe("Hola {{nombre}} y Ana");
  });
});

describe("variablesSinValor", () => {
  it("devuelve vacío si todas las variables tienen texto", () => {
    expect(
      variablesSinValor(["nombre", "ciudad"], {
        nombre: "Ana",
        ciudad: "Madrid",
      }),
    ).toEqual([]);
  });

  it("devuelve las variables que faltan, vacías o con solo espacios", () => {
    expect(
      variablesSinValor(["nombre", "ciudad", "edad"], {
        nombre: "Ana",
        ciudad: "   ",
      }),
    ).toEqual(["ciudad", "edad"]);
  });

  it("normaliza mayúsculas y espacios al buscar el valor", () => {
    expect(
      variablesSinValor(["Nombre Cliente"], {
        " nombre   cliente ": "Ana",
      }),
    ).toEqual([]);
  });

  it("devuelve vacío si no hay variables", () => {
    expect(variablesSinValor([], {})).toEqual([]);
  });
});

describe("llavesInvalidas", () => {
  it("detecta llaves vacías {{}} y {{ }}", () => {
    expect(llavesInvalidas("Hola {{}}")).toBe(true);
    expect(llavesInvalidas("Hola {{ }}")).toBe(true);
    expect(llavesInvalidas("su proceso de {{ }} fue rechazado")).toBe(true);
  });

  it("detecta una llave de apertura sin cerrar", () => {
    expect(llavesInvalidas("{{Ana")).toBe(true);
  });

  it("detecta una llave de cierre suelta", () => {
    expect(llavesInvalidas("Ana}}")).toBe(true);
  });

  it("detecta llaves anidadas", () => {
    expect(llavesInvalidas("{{a {{b}} c}}")).toBe(true);
  });

  it("devuelve false en un texto correcto", () => {
    expect(llavesInvalidas("Hola {{Ana}}, su proceso de {{ caminar }}")).toBe(
      false,
    );
    expect(llavesInvalidas("Texto sin llaves")).toBe(false);
  });
});
