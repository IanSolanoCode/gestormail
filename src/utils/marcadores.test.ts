import { describe, expect, it } from "vitest";
import { marcadoresPendientes, tieneLlavesVacias } from "./marcadores";

describe("marcadoresPendientes", () => {
  it("devuelve una lista vacía si el texto no tiene marcadores", () => {
    expect(marcadoresPendientes("Hola, este texto no tiene campos.")).toEqual(
      [],
    );
  });

  it("detecta un marcador sin espacios", () => {
    expect(marcadoresPendientes("Hola {{nombre}}")).toEqual(["nombre"]);
  });

  it("detecta un marcador con espacios", () => {
    expect(marcadoresPendientes("Hola {{ nombre }}")).toEqual(["nombre"]);
  });

  it("tolera dos espacios dentro de las llaves", () => {
    expect(marcadoresPendientes("Te toca {{  caminar  }} hoy")).toEqual([
      "caminar",
    ]);
  });

  it("devuelve una sola vez un marcador repetido", () => {
    expect(
      marcadoresPendientes("{{nombre}} y de nuevo {{ nombre }}"),
    ).toEqual(["nombre"]);
  });

  it("acepta tildes y guion bajo en los nombres", () => {
    expect(marcadoresPendientes("{{año}} de {{nombre_cliente}}")).toEqual([
      "año",
      "nombre_cliente",
    ]);
  });

  it("devuelve una lista vacía en un texto ya rellenado", () => {
    expect(
      marcadoresPendientes("Hola Ana, tu pedido de 2026 ya está listo."),
    ).toEqual([]);
  });

  it("ignora las llaves vacías {{}} y {{ }}", () => {
    expect(marcadoresPendientes("{{}} y {{ }}")).toEqual([]);
  });

  it("no devuelve marcador en una plantilla con llaves vacías", () => {
    expect(
      marcadoresPendientes("su proceso de {{ }} fue rechazado"),
    ).toEqual([]);
  });
});

describe("tieneLlavesVacias", () => {
  it("devuelve false si no hay llaves vacías", () => {
    expect(tieneLlavesVacias("Hola {{nombre}}")).toBe(false);
    expect(tieneLlavesVacias("Texto sin llaves")).toBe(false);
  });

  it("detecta {{}} y {{ }}", () => {
    expect(tieneLlavesVacias("Hola {{}}")).toBe(true);
    expect(tieneLlavesVacias("Hola {{ }}")).toBe(true);
  });

  it("detecta llaves vacías en una plantilla", () => {
    expect(tieneLlavesVacias("su proceso de {{ }} fue rechazado")).toBe(true);
  });
});
