import { describe, expect, it } from "vitest";
import type { Correo, EstadoCarpeta } from "../types";
import {
  ajustarContadorNoLeidos,
  aplicarCambioEnLista,
  aplicarCambioEnSeleccionado,
  combinarPaginaCorreos,
  esMismoCorreo,
  formatearRangoCorreos,
  revertirCampoEnLista,
  revertirCampoEnSeleccionado,
} from "./correos";

function correo(uid: number, leido = false, favorito = false): Correo {
  return {
    uid,
    remitente: `Remitente ${uid}`,
    remitenteEmail: `remitente${uid}@ejemplo.com`,
    asunto: `Asunto ${uid}`,
    fecha: "2026-12-29T10:00:00Z",
    leido,
    favorito,
  };
}

function estado(rutaImap: string, noLeidos: number): EstadoCarpeta {
  return { rutaImap, total: 10, noLeidos };
}

describe("aplicarCambioEnLista y aplicarCambioEnSeleccionado", () => {
  it("cambia solo el correo con el uid indicado sin mutar la lista original", () => {
    const lista = [correo(1), correo(2, true)];
    const nueva = aplicarCambioEnLista(lista, 2, { leido: false });
    expect(nueva.map((c) => [c.uid, c.leido])).toEqual([
      [1, false],
      [2, false],
    ]);
    expect(lista[1].leido).toBe(true);
  });

  it("devuelve la lista igual si el uid ya no existe", () => {
    const lista = [correo(1), correo(2)];
    expect(aplicarCambioEnLista(lista, 99, { favorito: true })).toEqual(lista);
    expect(aplicarCambioEnLista([], 1, { leido: true })).toEqual([]);
  });

  it("aplica el cambio al seleccionado solo si coincide el uid", () => {
    const seleccionado = correo(3);
    expect(aplicarCambioEnSeleccionado(seleccionado, 3, { favorito: true })).toEqual(
      { ...seleccionado, favorito: true },
    );
    expect(aplicarCambioEnSeleccionado(seleccionado, 4, { favorito: true })).toEqual(
      seleccionado,
    );
    expect(aplicarCambioEnSeleccionado(null, 3, { favorito: true })).toBeNull();
  });
});

describe("revertir campos por uid", () => {
  it("revierte solo el correo correcto aunque la lista haya cambiado de orden", () => {
    // El uid 1 se marcó como no leído de forma optimista; la lista se reordenó
    // y apareció otro correo con el mismo valor de leido.
    const lista = [correo(2, false, false), correo(1, false, true)];
    const revertida = revertirCampoEnLista(lista, 1, "leido", false, true);
    expect(revertida[0].leido).toBe(false);
    expect(revertida[1].leido).toBe(true);
    expect(revertida[1].favorito).toBe(true);
  });

  it("no revierte otros campos ni el valor si ya cambió", () => {
    const lista = [correo(1, true, true)];
    const revertida = revertirCampoEnLista(lista, 1, "leido", false, true);
    expect(revertida).toEqual(lista);
  });

  it("no falla ni cambia nada si el uid ya no existe", () => {
    const lista = [correo(1), correo(2)];
    expect(revertirCampoEnLista(lista, 99, "favorito", true, false)).toEqual(
      lista,
    );
    expect(revertirCampoEnLista([], 1, "leido", false, true)).toEqual([]);
  });

  it("revierte el seleccionado solo si coinciden uid y valor intentado", () => {
    const seleccionado = correo(1, false, false);
    expect(
      revertirCampoEnSeleccionado(seleccionado, 1, "leido", false, true),
    ).toEqual({ ...seleccionado, leido: true });
    expect(
      revertirCampoEnSeleccionado(seleccionado, 2, "leido", false, true),
    ).toEqual(seleccionado);
    expect(
      revertirCampoEnSeleccionado(seleccionado, 1, "leido", true, false),
    ).toEqual(seleccionado);
    expect(
      revertirCampoEnSeleccionado(null, 1, "leido", false, true),
    ).toBeNull();
  });
});

describe("ajustarContadorNoLeidos", () => {
  const estados = { INBOX: estado("INBOX", 2) };

  it("marcar leído resta 1 y volver a no leído suma 1", () => {
    const trasLeido = ajustarContadorNoLeidos(estados, "INBOX", -1);
    expect(trasLeido.INBOX.noLeidos).toBe(1);
    const trasNoLeido = ajustarContadorNoLeidos(trasLeido, "INBOX", 1);
    expect(trasNoLeido.INBOX.noLeidos).toBe(2);
    expect(estados.INBOX.noLeidos).toBe(2);
  });

  it("nunca baja de 0", () => {
    expect(
      ajustarContadorNoLeidos({ INBOX: estado("INBOX", 0) }, "INBOX", -1)
        .INBOX.noLeidos,
    ).toBe(0);
    expect(
      ajustarContadorNoLeidos({ INBOX: estado("INBOX", 1) }, "INBOX", -5)
        .INBOX.noLeidos,
    ).toBe(0);
  });

  it("deja los estados igual si la carpeta no existe", () => {
    expect(ajustarContadorNoLeidos(estados, "Enviados", -1)).toBe(estados);
    expect(ajustarContadorNoLeidos({}, "INBOX", 1)).toEqual({});
  });
});

describe("combinarPaginaCorreos", () => {
  it("añade una página nueva sin duplicar UIDs", () => {
    const existentes = [correo(5), correo(4)];
    const pagina = [correo(4), correo(3), correo(2)];
    const combinada = combinarPaginaCorreos(existentes, pagina);
    expect(combinada.map((c) => c.uid)).toEqual([5, 4, 3, 2]);
  });

  it("funciona con lista vacía o página vacía", () => {
    const pagina = [correo(1), correo(2)];
    expect(combinarPaginaCorreos([], pagina).map((c) => c.uid)).toEqual([1, 2]);
    expect(combinarPaginaCorreos(pagina, [])).toEqual(pagina);
    expect(combinarPaginaCorreos([], [])).toEqual([]);
  });
});

describe("esMismoCorreo", () => {
  const objetivo = { cuentaId: 7, rutaImap: "INBOX", uid: 42 };

  it("exige que coincidan cuenta, carpeta y uid", () => {
    expect(
      esMismoCorreo({ cuentaId: 7, rutaImap: "INBOX", uid: 42 }, objetivo),
    ).toBe(true);
    expect(
      esMismoCorreo({ cuentaId: 8, rutaImap: "INBOX", uid: 42 }, objetivo),
    ).toBe(false);
    expect(
      esMismoCorreo({ cuentaId: 7, rutaImap: "Enviados", uid: 42 }, objetivo),
    ).toBe(false);
    expect(
      esMismoCorreo({ cuentaId: 7, rutaImap: "INBOX", uid: 43 }, objetivo),
    ).toBe(false);
    expect(
      esMismoCorreo({ cuentaId: null, rutaImap: "INBOX", uid: 42 }, objetivo),
    ).toBe(false);
  });
});

describe("formatearRangoCorreos", () => {
  it("muestra el rango visible y lo oculta si no hay correos", () => {
    expect(formatearRangoCorreos(123, 50)).toBe("1–50 de 123");
    expect(formatearRangoCorreos(3, 3)).toBe("1–3 de 3");
    expect(formatearRangoCorreos(0, 0)).toBe("");
    expect(formatearRangoCorreos(10, 0)).toBe("");
    expect(formatearRangoCorreos(0, 5)).toBe("");
  });
});
