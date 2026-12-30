// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { htmlATexto } from "./respuestas";

describe("htmlATexto", () => {
  it("convierte párrafos y formato en línea a texto", () => {
    expect(
      htmlATexto(
        "<p>Hola <strong>mundo</strong></p><p>Segunda línea</p>",
      ),
    ).toBe("Hola mundo\nSegunda línea");
  });

  it("respeta <br> y <div> como saltos de línea", () => {
    expect(htmlATexto("<p>Uno<br>Dos</p><div>Tres</div>")).toBe(
      "Uno\nDos\nTres",
    );
  });

  it("separa los elementos de una lista", () => {
    expect(
      htmlATexto("<ul><li>Primero</li><li>Segundo</li></ul>"),
    ).toBe("Primero\nSegundo");
  });

  it("no incluye el contenido de un <script>", () => {
    const texto = htmlATexto(
      '<p>Visible</p><script>alert("no debe aparecer")</script>',
    );
    expect(texto).toBe("Visible");
    expect(texto).not.toContain("alert");
    expect(texto).not.toContain("no debe aparecer");
  });

  it("devuelve cadena vacía con HTML vacío", () => {
    expect(htmlATexto("")).toBe("");
  });
});
