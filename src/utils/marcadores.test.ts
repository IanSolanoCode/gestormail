import { describe, expect, it } from "vitest";
import { llavesSinResolver, quitarLlaves } from "./marcadores";

describe("quitarLlaves", () => {
  it("deja igual un texto sin llaves", () => {
    expect(quitarLlaves("Hola, este texto no tiene llaves.")).toBe(
      "Hola, este texto no tiene llaves.",
    );
  });

  it("quita las llaves de {{Ana}}", () => {
    expect(quitarLlaves("Hola {{Ana}}, ¿qué tal?")).toBe(
      "Hola Ana, ¿qué tal?",
    );
  });

  it("recorta los espacios de {{ Ana }}", () => {
    expect(quitarLlaves("Hola {{ Ana }}")).toBe("Hola Ana");
  });

  it("recorta dos espacios dentro de las llaves", () => {
    expect(quitarLlaves("Te toca {{  caminar  }} hoy")).toBe(
      "Te toca caminar hoy",
    );
  });

  it("resuelve varias llaves en la misma línea", () => {
    expect(
      quitarLlaves("Hola {{Ana}}, su proceso de {{ caminar }} terminó"),
    ).toBe("Hola Ana, su proceso de caminar terminó");
  });

  it("mantiene la misma palabra repetida", () => {
    expect(quitarLlaves("{{Ana}} y de nuevo {{ Ana }}")).toBe(
      "Ana y de nuevo Ana",
    );
  });

  it("hace desaparecer {{}} y {{ }}", () => {
    expect(quitarLlaves("{{}} y {{ }}")).toBe(" y ");
    expect(quitarLlaves("Hola{{}}mundo")).toBe("Holamundo");
  });

  it("conserva tildes y guion bajo", () => {
    expect(quitarLlaves("El {{año}} de {{nombre_cliente}}")).toBe(
      "El año de nombre_cliente",
    );
  });

  it("respeta los saltos de línea del texto", () => {
    expect(
      quitarLlaves("Hola {{Ana}},\n\nTu proceso de {{ caminar }}\nha terminado."),
    ).toBe("Hola Ana,\n\nTu proceso de caminar\nha terminado.");
  });
});

describe("llavesSinResolver", () => {
  it("devuelve false con llaves bien cerradas después de quitarLlaves", () => {
    const texto = quitarLlaves("Hola {{Ana}}, su proceso de {{ caminar }}");
    expect(texto).toBe("Hola Ana, su proceso de caminar");
    expect(llavesSinResolver(texto)).toBe(false);
    expect(llavesSinResolver("Hola {{Ana}}")).toBe(false);
  });

  it("detecta una llave de apertura sin cerrar", () => {
    expect(llavesSinResolver("{{Ana")).toBe(true);
  });

  it("detecta una llave de cierre suelta", () => {
    expect(llavesSinResolver("Ana}}")).toBe(true);
  });

  it("detecta llaves anidadas", () => {
    expect(llavesSinResolver("{{a {{b}} c}}")).toBe(true);
  });
});
