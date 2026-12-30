// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import {
  construirCsp,
  construirSrcdoc,
  detectarImagenesRemotas,
  esEnlacePermitido,
  esUrlRemota,
  obtenerUrlEnlacePermitido,
  sanearHtmlCorreo,
} from "./correoHtml";

describe("sanearHtmlCorreo", () => {
  it("elimina scripts y su contenido", () => {
    const limpio = sanearHtmlCorreo(
      "<p>Hola</p><script>alert('xss')</script><p>Mundo</p>",
    );
    expect(limpio).toContain("<p>Hola</p>");
    expect(limpio).toContain("<p>Mundo</p>");
    expect(limpio).not.toMatch(/<script/i);
    expect(limpio).not.toContain("alert");
  });

  it("elimina atributos de evento onerror, onclick y onload", () => {
    const limpio = sanearHtmlCorreo(
      `<img src="data:image/png;base64,AAAA" onerror="alert(1)">` +
        `<a href="https://ejemplo.com" onclick="alert(2)">enlace</a>` +
        `<p onload="alert(3)">texto</p>`,
    );
    expect(limpio).not.toMatch(/onerror/i);
    expect(limpio).not.toMatch(/onclick/i);
    expect(limpio).not.toMatch(/onload/i);
    expect(limpio).not.toContain("alert");
  });

  it("elimina href con javascript:", () => {
    const limpio = sanearHtmlCorreo(
      `<a href="javascript:alert(1)">malo</a><a href="JavaScRiPt:alert(2)">malo2</a>`,
    );
    expect(limpio).not.toMatch(/javascript:/i);
    expect(limpio).toContain("malo");
  });

  it("elimina etiquetas peligrosas como iframe, form, object, embed, base, meta y link", () => {
    const limpio = sanearHtmlCorreo(
      `<iframe src="https://ejemplo.com"></iframe>` +
        `<form action="https://ejemplo.com"><input name="x"></form>` +
        `<object data="https://ejemplo.com"></object>` +
        `<embed src="https://ejemplo.com">` +
        `<base href="https://ejemplo.com/">` +
        `<meta http-equiv="refresh" content="0;url=https://ejemplo.com">` +
        `<link rel="stylesheet" href="https://ejemplo.com/estilo.css">` +
        `<p>Texto conservado</p>`,
    );
    expect(limpio).not.toMatch(/<iframe/i);
    expect(limpio).not.toMatch(/<form/i);
    expect(limpio).not.toMatch(/<object/i);
    expect(limpio).not.toMatch(/<embed/i);
    expect(limpio).not.toMatch(/<base/i);
    expect(limpio).not.toMatch(/<meta/i);
    expect(limpio).not.toMatch(/<link/i);
    expect(limpio).not.toMatch(/<input/i);
    expect(limpio).toContain("Texto conservado");
  });

  it("conserva texto, enlaces https y mailto y estilos simples", () => {
    const limpio = sanearHtmlCorreo(
      `<p style="color: red">Hola</p>` +
        `<a href="https://ejemplo.com/ruta">https</a>` +
        `<a href="mailto:uno@ejemplo.com">correo</a>`,
    );
    expect(limpio).toContain('style="color: red"');
    expect(limpio).toContain('href="https://ejemplo.com/ruta"');
    expect(limpio).toContain('href="mailto:uno@ejemplo.com"');
    expect(limpio).toContain("Hola");
  });

  it("conserva una imagen data:image", () => {
    const limpio = sanearHtmlCorreo(
      `<img src="data:image/png;base64,AAAA" alt="incrustada">`,
    );
    expect(limpio).toContain('src="data:image/png;base64,AAAA"');
  });

  it("conserva la imagen http:// en el HTML saneado pero se detecta y la CSP la bloquea", () => {
    // Comportamiento actual sin cambios: el saneador permite http://, la
    // detección la marca como remota y la CSP nunca incluye http:.
    const limpio = sanearHtmlCorreo(
      `<img src="http://ejemplo.com/imagen.png">`,
    );
    expect(limpio).toContain('src="http://ejemplo.com/imagen.png"');
    expect(detectarImagenesRemotas(limpio)).toBe(true);
    expect(construirCsp(true)).not.toContain("http:");
    expect(construirCsp(false)).not.toContain("http:");
  });
});

describe("detección de imágenes remotas", () => {
  it("reconoce //, http:// y https://", () => {
    expect(esUrlRemota("//ejemplo.com/imagen.png")).toBe(true);
    expect(esUrlRemota("http://ejemplo.com/imagen.png")).toBe(true);
    expect(esUrlRemota("https://ejemplo.com/imagen.png")).toBe(true);
    expect(esUrlRemota("  https://ejemplo.com/imagen.png  ")).toBe(true);
  });

  it("no considera remotas las data: ni las rutas relativas", () => {
    expect(esUrlRemota("data:image/png;base64,AAAA")).toBe(false);
    expect(esUrlRemota("/imagen.png")).toBe(false);
    expect(esUrlRemota("cid:imagen")).toBe(false);
  });

  it("detecta imágenes //, http:// y https:// dentro del HTML", () => {
    expect(
      detectarImagenesRemotas(`<p>Hola</p><img src="//ejemplo.com/a.png">`),
    ).toBe(true);
    expect(
      detectarImagenesRemotas(`<img src="http://ejemplo.com/a.png">`),
    ).toBe(true);
    expect(
      detectarImagenesRemotas(`<img src="https://ejemplo.com/a.png">`),
    ).toBe(true);
  });

  it("devuelve false sin imágenes remotas o con HTML vacío", () => {
    expect(detectarImagenesRemotas("")).toBe(false);
    expect(
      detectarImagenesRemotas(`<img src="data:image/png;base64,AAAA">`),
    ).toBe(false);
    expect(detectarImagenesRemotas("<p>Sin imágenes</p>")).toBe(false);
  });
});

describe("CSP y srcdoc", () => {
  it("sin imágenes permitidas usa img-src data: y mantiene default-src 'none'", () => {
    const csp = construirCsp(false);
    expect(csp).toContain("default-src 'none'");
    expect(csp).toContain("img-src data:;");
    expect(csp).not.toContain("https:");
    expect(csp).not.toContain("script-src");
    expect(csp).not.toContain("'unsafe-eval'");
  });

  it("con imágenes permitidas añade https: a img-src y mantiene la base segura", () => {
    const csp = construirCsp(true);
    expect(csp).toContain("default-src 'none'");
    expect(csp).toContain("img-src data: https:;");
    expect(csp).not.toContain("script-src");
    expect(csp).not.toContain("'unsafe-eval'");
  });

  it("srcdoc incluye la CSP elegida y el HTML saneado en el body", () => {
    const doc = construirSrcdoc("<p>Hola</p>", false);
    expect(doc).toContain("Content-Security-Policy");
    expect(doc).toContain(construirCsp(false));
    expect(doc).toContain("<body><p>Hola</p></body>");
  });
});

describe("enlaces permitidos", () => {
  it("acepta https, http y mailto", () => {
    expect(esEnlacePermitido("https://ejemplo.com")).toBe(true);
    expect(esEnlacePermitido("http://ejemplo.com")).toBe(true);
    expect(esEnlacePermitido("mailto:uno@ejemplo.com")).toBe(true);
    expect(obtenerUrlEnlacePermitido("https://ejemplo.com/ruta")).toBe(
      "https://ejemplo.com/ruta",
    );
  });

  it("rechaza javascript:, data:, file:, tel: y URLs inválidas", () => {
    expect(esEnlacePermitido("javascript:alert(1)")).toBe(false);
    expect(esEnlacePermitido("data:text/html,hola")).toBe(false);
    expect(esEnlacePermitido("file:///C:/archivo.txt")).toBe(false);
    expect(esEnlacePermitido("tel:123456789")).toBe(false);
    expect(esEnlacePermitido("no es una url")).toBe(false);
    expect(esEnlacePermitido("https://")).toBe(false);
    expect(obtenerUrlEnlacePermitido("javascript:alert(1)")).toBeNull();
  });
});
