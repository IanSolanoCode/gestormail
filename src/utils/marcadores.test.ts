import { describe, expect, it } from "vitest";
import {
  extraerMarcadores,
  marcadoresPendientes,
  rellenarMarcadores,
  tieneMarcadoresVacios,
} from "./marcadores";

describe("marcadores", () => {
  it("detecta marcadores con varios espacios dentro de las llaves", () => {
    expect(extraerMarcadores("su proceso de {{ caminar  }} terminó")).toEqual([
      "caminar",
    ]);
    expect(
      extraerMarcadores("{{   caminar   }} y {{otro}} y {{ caminar }}"),
    ).toEqual(["caminar", "otro"]);
  });

  it("da el mismo resultado en llamadas seguidas (sin estado de regex)", () => {
    const asunto = "su proceso de {{ caminar }} fue rechazado";
    const cuerpo = "su proceso de {{ caminar  }} a tenido inconvenientes";
    for (let i = 0; i < 5; i++) {
      expect(extraerMarcadores(asunto)).toEqual(["caminar"]);
      expect(extraerMarcadores(cuerpo)).toEqual(["caminar"]);
    }
  });

  it("rellena también marcadores con varios espacios", () => {
    const texto = "su proceso de {{ caminar  }} a tenido inconvenientes";
    const final = rellenarMarcadores(texto, { caminar: "inscripción" });
    expect(final).toBe("su proceso de inscripción a tenido inconvenientes");
    expect(marcadoresPendientes(final)).toEqual([]);
  });

  it("detecta llaves vacías o sin nombre", () => {
    expect(marcadoresPendientes("a {{}} b")).toEqual([]);
    expect(tieneMarcadoresVacios("a {{}} b")).toBe(true);
    expect(tieneMarcadoresVacios("a {{   }} b")).toBe(true);
    expect(tieneMarcadoresVacios("a {{ caminar  }} b")).toBe(false);
  });
});
