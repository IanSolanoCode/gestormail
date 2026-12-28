import { describe, expect, it } from "vitest";
import type { Grupo, Plantilla } from "../types";
import {
  reconciliarGruposBorrador,
  reconciliarPlantillaBorrador,
} from "./borrador";

const plantilla: Plantilla = {
  id: 1,
  nombre: "Aviso",
  asunto: "Hola {{nombre}}",
  cuerpo: "Tu proceso de {{caminar}} terminó",
};

describe("reconciliarPlantillaBorrador", () => {
  it("mantiene si no había plantilla en el borrador", () => {
    expect(reconciliarPlantillaBorrador(null, [plantilla])).toEqual({
      estado: "mantener",
      motivo: null,
    });
  });

  it("mantiene si la plantilla sigue igual aunque cambie la lista", () => {
    const otra: Plantilla = {
      id: 2,
      nombre: "Otra",
      asunto: "Asunto",
      cuerpo: "Cuerpo",
    };
    expect(
      reconciliarPlantillaBorrador(plantilla, [otra, { ...plantilla }]),
    ).toEqual({ estado: "mantener", motivo: null });
  });

  it("cierra si la plantilla fue eliminada", () => {
    expect(reconciliarPlantillaBorrador(plantilla, [])).toEqual({
      estado: "cerrar",
      motivo: "eliminada",
    });
  });

  it("cierra si cambió el asunto, el cuerpo o el nombre", () => {
    expect(
      reconciliarPlantillaBorrador(plantilla, [
        { ...plantilla, asunto: "Otro asunto" },
      ]),
    ).toEqual({ estado: "cerrar", motivo: "cambiada" });
    expect(
      reconciliarPlantillaBorrador(plantilla, [
        { ...plantilla, cuerpo: "Otro cuerpo" },
      ]),
    ).toEqual({ estado: "cerrar", motivo: "cambiada" });
    expect(
      reconciliarPlantillaBorrador(plantilla, [
        { ...plantilla, nombre: "Otro nombre" },
      ]),
    ).toEqual({ estado: "cerrar", motivo: "cambiada" });
  });
});

describe("reconciliarGruposBorrador", () => {
  const gruposBase: Grupo[] = [
    { id: 10, nombre: "Amigos", totalContactos: 2 },
    { id: 20, nombre: "Trabajo", totalContactos: 1 },
  ];

  it("conserva los chips de email y los grupos existentes", () => {
    const destinatarios = [
      {
        tipo: "email" as const,
        clave: "uno@ejemplo.com",
        email: "uno@ejemplo.com",
        texto: "uno@ejemplo.com",
      },
      {
        tipo: "grupo" as const,
        clave: "grupo:10",
        grupoId: 10,
        texto: "Grupo: Amigos",
      },
    ];
    expect(reconciliarGruposBorrador(destinatarios, gruposBase)).toEqual({
      destinatarios,
      gruposEliminados: [],
      gruposConservados: [10],
    });
  });

  it("quita los chips de grupos eliminados y conserva el orden", () => {
    const destinatarios = [
      {
        tipo: "grupo" as const,
        clave: "grupo:10",
        grupoId: 10,
        texto: "Grupo: Amigos",
      },
      {
        tipo: "email" as const,
        clave: "dos@ejemplo.com",
        email: "dos@ejemplo.com",
        texto: "dos@ejemplo.com",
      },
      {
        tipo: "grupo" as const,
        clave: "grupo:99",
        grupoId: 99,
        texto: "Grupo: Viejo",
      },
    ];
    expect(reconciliarGruposBorrador(destinatarios, gruposBase)).toEqual({
      destinatarios: [destinatarios[0], destinatarios[1]],
      gruposEliminados: [99],
      gruposConservados: [10],
    });
  });

  it("actualiza el texto del chip si el grupo cambió de nombre", () => {
    const destinatarios = [
      {
        tipo: "grupo" as const,
        clave: "grupo:20",
        grupoId: 20,
        texto: "Grupo: Trabajo viejo",
      },
    ];
    const resultado = reconciliarGruposBorrador(destinatarios, gruposBase);
    expect(resultado.destinatarios).toEqual([
      {
        tipo: "grupo",
        clave: "grupo:20",
        grupoId: 20,
        texto: "Grupo: Trabajo",
      },
    ]);
    expect(resultado.gruposConservados).toEqual([20]);
  });
});
