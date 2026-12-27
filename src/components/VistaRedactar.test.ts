import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { flushPromises, mount, type VueWrapper } from "@vue/test-utils";
import VistaRedactar from "./VistaRedactar.vue";
import type { Cuenta, Plantilla } from "../types";

// Mock de los comandos de Tauri usados por la vista.
const invokeMock = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => invokeMock(...args),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: vi.fn(),
}));

// Plantilla exacta del bug: el mismo marcador aparece en asunto y cuerpo.
const PLANTILLA: Plantilla = {
  id: 1,
  nombre: "Proceso",
  asunto: "su proceso de {{ caminar }} fue rechazado",
  cuerpo:
    "su proceso de {{ caminar }} a tenido inconvenientes\n\ngracias",
};

// Segunda plantilla para comprobar que al cambiarla se reinician los campos.
const PLANTILLA_2: Plantilla = {
  id: 2,
  nombre: "Bienvenida",
  asunto: "Bienvenido {{ nombre }}",
  cuerpo: "Hola {{ nombre }} desde {{ ciudad }}",
};

// Plantilla exacta de la app real: el cuerpo lleva DOS espacios antes de }}.
const PLANTILLA_DENEGADO: Plantilla = {
  id: 3,
  nombre: "denegado",
  asunto: "su proceso de {{ caminar }} fue rechazado",
  cuerpo:
    "su proceso de {{ caminar  }} a tenido inconvenientes\n\ngracias",
};

const CUENTA: Cuenta = { id: 1, email: "ana@example.com", proveedor: "gmail" };
const DESTINATARIO = "destino@example.com";

const montados: VueWrapper[] = [];

async function montar() {
  invokeMock.mockImplementation(async (cmd: string) => {
    if (cmd === "listar_contactos") return [];
    if (cmd === "listar_grupos") return [];
    if (cmd === "listar_plantillas") {
      return [PLANTILLA, PLANTILLA_2, PLANTILLA_DENEGADO];
    }
    if (cmd === "enviar_correo") return undefined;
    throw new Error(`Comando no mockeado: ${cmd}`);
  });
  // Se adjunta al DOM para poder comprobar qué elemento tiene el foco.
  const wrapper = mount(VistaRedactar, {
    props: { cuentas: [CUENTA] },
    attachTo: document.body,
  });
  montados.push(wrapper);
  await flushPromises();
  return wrapper;
}

// Muestra en consola lo que vería el usuario en este paso.
function estadoVisible(wrapper: VueWrapper, paso: string) {
  const marcadores = wrapper.findAll(".marcadores label");
  const valores = marcadores.map((label) => {
    const input = label.find("input").element as HTMLInputElement;
    return `${label.text().trim()}=${JSON.stringify(input.value)}`;
  });
  const asunto = wrapper.find('input[placeholder="Asunto del correo"]')
    .element as HTMLInputElement;
  const cuerpo = wrapper.find(
    'textarea[placeholder="Escribe el cuerpo del correo"]',
  ).element as HTMLTextAreaElement;
  const error = wrapper.find(".error");
  const confirmacion = wrapper.find(".confirmacion");

  console.log(`\n--- ${paso} ---`);
  console.log("inputs de marcadores:", JSON.stringify(valores));
  console.log("Asunto:", JSON.stringify(asunto.value));
  console.log("Cuerpo:", JSON.stringify(cuerpo.value));
  console.log("Error:", error.exists() ? error.text() : "(ninguno)");
  console.log("Confirmación visible:", confirmacion.exists());
}

function selectPlantilla(wrapper: VueWrapper) {
  const select = wrapper
    .findAll("select")
    .find((s) => s.text().includes("Sin plantilla"))!;
  return select;
}

function inputMarcador(wrapper: VueWrapper, nombre: string) {
  const label = wrapper
    .findAll(".marcadores label")
    .find((l) => l.text().trim() === nombre);
  if (!label) {
    throw new Error(`No existe el input del marcador "${nombre}".`);
  }
  return label.find("input");
}

async function agregarDestinatario(wrapper: VueWrapper) {
  const emailManual = wrapper.find(
    'input[placeholder="Escribe un email y pulsa Enter"]',
  );
  await emailManual.setValue(DESTINATARIO);
  await emailManual.trigger("keydown.enter");
  await flushPromises();
}

async function pulsarEnviar(wrapper: VueWrapper) {
  const enviar = wrapper
    .findAll("button")
    .find((b) => b.text() === "Enviar")!;
  await enviar.trigger("click");
  await flushPromises();
}

beforeEach(() => {
  invokeMock.mockReset();
});

afterEach(() => {
  while (montados.length > 0) {
    montados.pop()!.unmount();
  }
  document.body.innerHTML = "";
});

describe("VistaRedactar - marcadores", () => {
  it("plantilla denegado con doble espacio: casilla única tras cargas y selecciones repetidas", async () => {
    // Primera carga de plantillas (montaje inicial de la app).
    const primero = await montar();
    expect(invokeMock).toHaveBeenCalledWith("listar_plantillas");
    primero.unmount();
    montados.pop();

    // Segunda carga de plantillas y selección repetida alternando con "Sin plantilla".
    const wrapper = await montar();
    const llamadasPlantillas = invokeMock.mock.calls.filter(
      ([cmd]) => cmd === "listar_plantillas",
    );
    expect(llamadasPlantillas.length).toBeGreaterThanOrEqual(2);

    const select = selectPlantilla(wrapper);
    for (const valor of ["3", "", "3", "", "3"]) {
      await select.setValue(valor);
      await flushPromises();
      estadoVisible(wrapper, `tras seleccionar plantilla "${valor}"`);
    }

    // Debe aparecer exactamente una casilla, llamada "caminar".
    const casillas = wrapper.findAll(".marcadores label");
    expect(casillas).toHaveLength(1);
    expect(casillas[0].text().trim()).toBe("caminar");
    expect(
      (wrapper.find('input[placeholder="Asunto del correo"]').element as HTMLInputElement)
        .value,
    ).toBe("su proceso de {{ caminar }} fue rechazado");
    expect(
      (
        wrapper.find('textarea[placeholder="Escribe el cuerpo del correo"]')
          .element as HTMLTextAreaElement
      ).value,
    ).toBe("su proceso de {{ caminar  }} a tenido inconvenientes\n\ngracias");

    const marcador = inputMarcador(wrapper, "caminar");
    await marcador.setValue("inscripción");
    await flushPromises();
    estadoVisible(wrapper, "tras escribir en la casilla caminar");

    expect(
      (wrapper.find('input[placeholder="Asunto del correo"]').element as HTMLInputElement)
        .value,
    ).toBe("su proceso de inscripción fue rechazado");
    expect(
      (
        wrapper.find('textarea[placeholder="Escribe el cuerpo del correo"]')
          .element as HTMLTextAreaElement
      ).value,
    ).toBe("su proceso de inscripción a tenido inconvenientes\n\ngracias");

    await agregarDestinatario(wrapper);
    await pulsarEnviar(wrapper);
    estadoVisible(wrapper, "tras pulsar Enviar");

    expect(wrapper.find(".error").exists()).toBe(false);
    expect(wrapper.find(".confirmacion").exists()).toBe(true);
  });

  it("rellena asunto y cuerpo con el valor y envía sin aviso (input)", async () => {
    const wrapper = await montar();

    await selectPlantilla(wrapper).setValue("1");
    await flushPromises();
    estadoVisible(wrapper, "tras elegir plantilla");

    // El mismo marcador en asunto y cuerpo genera una sola casilla.
    expect(wrapper.findAll(".marcadores label")).toHaveLength(1);
    expect(wrapper.find(".marcadores label").text().trim()).toBe("caminar");

    const marcador = inputMarcador(wrapper, "caminar");
    await marcador.setValue("inscripción");
    await flushPromises();
    estadoVisible(wrapper, "tras escribir en el marcador");

    expect((marcador.element as HTMLInputElement).value).toBe("inscripción");
    expect(
      (wrapper.find('input[placeholder="Asunto del correo"]').element as HTMLInputElement)
        .value,
    ).toBe("su proceso de inscripción fue rechazado");
    expect(
      (
        wrapper.find('textarea[placeholder="Escribe el cuerpo del correo"]')
          .element as HTMLTextAreaElement
      ).value,
    ).toBe("su proceso de inscripción a tenido inconvenientes\n\ngracias");

    await agregarDestinatario(wrapper);
    estadoVisible(wrapper, "tras añadir destinatario");

    await pulsarEnviar(wrapper);
    estadoVisible(wrapper, "tras pulsar Enviar");

    expect(wrapper.find(".error").exists()).toBe(false);
    expect(wrapper.text()).not.toContain("Campos sin rellenar");
    expect(wrapper.find(".confirmacion").exists()).toBe(true);
  });

  it("avisa con el nombre del campo si el marcador está vacío", async () => {
    const wrapper = await montar();

    await selectPlantilla(wrapper).setValue("1");
    await flushPromises();
    await agregarDestinatario(wrapper);
    estadoVisible(wrapper, "plantilla elegida sin escribir el marcador");

    await pulsarEnviar(wrapper);
    estadoVisible(wrapper, "tras pulsar Enviar con el marcador vacío");

    // El aviso solo lleva nombres de marcadores, nunca valores del usuario.
    expect(wrapper.find(".error").text()).toBe("Campos sin rellenar: caminar");
    expect(wrapper.find(".error").text()).not.toContain(DESTINATARIO);
    expect(wrapper.find(".confirmacion").exists()).toBe(false);
  });

  it("conserva la edición manual del cuerpo al escribir en el marcador", async () => {
    const wrapper = await montar();

    await selectPlantilla(wrapper).setValue("1");
    await flushPromises();

    // El usuario edita el cuerpo a mano antes de rellenar el marcador.
    const cuerpo = wrapper.find(
      'textarea[placeholder="Escribe el cuerpo del correo"]',
    );
    await cuerpo.setValue(
      "Hola equipo,\n\nsu proceso de {{ caminar }} a tenido inconvenientes\n\ngracias\n\nQuedo atento.",
    );
    await flushPromises();
    estadoVisible(wrapper, "tras editar el cuerpo a mano");

    await inputMarcador(wrapper, "caminar").setValue("inscripción");
    await flushPromises();
    estadoVisible(wrapper, "tras escribir en el marcador");

    const cuerpoFinal = (cuerpo.element as HTMLTextAreaElement).value;
    expect(cuerpoFinal).toContain("Hola equipo,");
    expect(cuerpoFinal).toContain("Quedo atento.");
    expect(cuerpoFinal).toContain("su proceso de inscripción");
    expect(cuerpoFinal).not.toContain("{{");

    await agregarDestinatario(wrapper);
    await pulsarEnviar(wrapper);
    estadoVisible(wrapper, "tras pulsar Enviar");

    expect(wrapper.find(".error").exists()).toBe(false);
    expect(wrapper.find(".confirmacion").exists()).toBe(true);
  });

  it("al cambiar de plantilla reinicia valores, marcadores y campos", async () => {
    const wrapper = await montar();

    await selectPlantilla(wrapper).setValue("1");
    await flushPromises();
    await inputMarcador(wrapper, "caminar").setValue("inscripción");
    await flushPromises();
    estadoVisible(wrapper, "con la primera plantilla rellenada");

    await selectPlantilla(wrapper).setValue("2");
    await flushPromises();
    estadoVisible(wrapper, "tras cambiar a la segunda plantilla");

    expect(wrapper.findAll(".marcadores label")).toHaveLength(2);
    expect(wrapper.find(".marcadores").text()).not.toContain("caminar");
    expect(
      (inputMarcador(wrapper, "nombre").element as HTMLInputElement).value,
    ).toBe("");
    expect(
      (inputMarcador(wrapper, "ciudad").element as HTMLInputElement).value,
    ).toBe("");
    expect(
      (wrapper.find('input[placeholder="Asunto del correo"]').element as HTMLInputElement)
        .value,
    ).toBe("Bienvenido {{ nombre }}");
    expect(
      (
        wrapper.find('textarea[placeholder="Escribe el cuerpo del correo"]')
          .element as HTMLTextAreaElement
      ).value,
    ).toBe("Hola {{ nombre }} desde {{ ciudad }}");

    await inputMarcador(wrapper, "nombre").setValue("Ana");
    await inputMarcador(wrapper, "ciudad").setValue("Madrid");
    await flushPromises();
    estadoVisible(wrapper, "tras rellenar la segunda plantilla");

    expect(
      (wrapper.find('input[placeholder="Asunto del correo"]').element as HTMLInputElement)
        .value,
    ).toBe("Bienvenido Ana");
    expect(
      (
        wrapper.find('textarea[placeholder="Escribe el cuerpo del correo"]')
          .element as HTMLTextAreaElement
      ).value,
    ).toBe("Hola Ana desde Madrid");

    // Volver a "Sin plantilla" limpia campos y casillas.
    await selectPlantilla(wrapper).setValue("");
    await flushPromises();
    estadoVisible(wrapper, "tras elegir Sin plantilla");

    expect(wrapper.findAll(".marcadores label")).toHaveLength(0);
    expect(
      (wrapper.find('input[placeholder="Asunto del correo"]').element as HTMLInputElement)
        .value,
    ).toBe("");
    expect(
      (
        wrapper.find('textarea[placeholder="Escribe el cuerpo del correo"]')
          .element as HTMLTextAreaElement
      ).value,
    ).toBe("");
  });

  it("escribe letra a letra sin tocar letras iguales del resto del texto", async () => {
    const wrapper = await montar();

    await selectPlantilla(wrapper).setValue("1");
    await flushPromises();

    const marcador = inputMarcador(wrapper, "caminar");
    // Simula teclado real: cada letra dispara un evento input con el valor acumulado.
    let escrito = "";
    for (const letra of "inscripción") {
      escrito += letra;
      await marcador.setValue(escrito);
    }
    await flushPromises();
    estadoVisible(wrapper, "tras escribir letra a letra");

    expect(
      (wrapper.find('input[placeholder="Asunto del correo"]').element as HTMLInputElement)
        .value,
    ).toBe("su proceso de inscripción fue rechazado");
    expect(
      (
        wrapper.find('textarea[placeholder="Escribe el cuerpo del correo"]')
          .element as HTMLTextAreaElement
      ).value,
    ).toBe("su proceso de inscripción a tenido inconvenientes\n\ngracias");

    // Si se borra el valor, vuelven las llaves y la validación avisa de nuevo.
    await marcador.setValue("");
    await agregarDestinatario(wrapper);
    await pulsarEnviar(wrapper);
    estadoVisible(wrapper, "tras borrar el marcador y pulsar Enviar");

    expect(wrapper.find(".error").text()).toBe("Campos sin rellenar: caminar");
  });

  it("funciona al escribir con change y pulsar Enviar sin perder el foco", async () => {
    const wrapper = await montar();

    await selectPlantilla(wrapper).setValue("1");
    await flushPromises();
    // Añadimos el destinatario antes para poder enviar justo tras escribir.
    await agregarDestinatario(wrapper);

    const marcador = inputMarcador(wrapper, "caminar");
    (marcador.element as HTMLInputElement).focus();
    await marcador.setValue("inscripción");
    // Simula el "change" que dispara el navegador al perder el foco.
    await marcador.trigger("change");
    await flushPromises();
    estadoVisible(wrapper, "tras escribir con input + change");

    expect((marcador.element as HTMLInputElement).value).toBe("inscripción");
    expect(
      (wrapper.find('input[placeholder="Asunto del correo"]').element as HTMLInputElement)
        .value,
    ).toBe("su proceso de inscripción fue rechazado");
    // El input sigue enfocado justo antes de pulsar Enviar.
    expect(document.activeElement).toBe(marcador.element);

    await pulsarEnviar(wrapper);
    estadoVisible(wrapper, "tras pulsar Enviar sin perder el foco");

    expect(wrapper.find(".error").exists()).toBe(false);
    expect(wrapper.find(".confirmacion").exists()).toBe(true);
  });
});
