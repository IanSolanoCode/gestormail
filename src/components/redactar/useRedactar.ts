// Estado y lógica de VistaRedactar. Vive en el componente padre (a través de
// esta composable) y nunca en los subcomponentes presentacionales.

import { computed, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type { Adjunto, Contacto, Cuenta, Grupo, Plantilla } from "../../types";
import type { DestinatarioBorrador } from "../../utils/borrador";
import { variablesSinValor } from "../../utils/marcadores";
import { useRecargaRedactar } from "./useRecargaRedactar";
import {
  calcularDestinatariosUnicos,
  esEmailValido,
  hayDatosPlantillaEscritos,
  resolverTextoPlantilla,
  validarEnvioRedactar,
  variablesUnicasPlantilla,
  type ConfirmacionEnvio,
  type ConfirmacionPlantilla,
} from "../../utils/redactar";

interface PropsRedactar {
  cuentas: Cuenta[];
  versionRecarga: number;
}

type Emitir = (evento: "recargarCuentas") => void;

export function useRedactar(props: PropsRedactar, emit: Emitir) {
  const contactos = ref<Contacto[]>([]);
  const grupos = ref<Grupo[]>([]);
  const plantillas = ref<Plantilla[]>([]);

  const cuentaOrigenId = ref("");
  const destinatarios = ref<DestinatarioBorrador[]>([]);
  const contactosPorGrupo = ref<Map<number, Contacto[]>>(new Map());
  const contactoSeleccionadoId = ref("");
  const grupoSeleccionadoId = ref("");
  const emailManual = ref("");

  const plantillaSeleccionadaId = ref("");
  const plantillaEnBorrador = ref<Plantilla | null>(null);
  const valoresPlantilla = ref<Record<string, string>>({});
  const estadoPlantilla = ref<"rellenando" | "aplicada">("rellenando");
  const confirmacionPendiente = ref<ConfirmacionPlantilla | null>(null);
  const asunto = ref("");
  const cuerpo = ref("");
  const aviso = ref("");
  const adjuntos = ref<Adjunto[]>([]);

  const error = ref("");
  const exito = ref("");
  const confirmacion = ref<ConfirmacionEnvio | null>(null);
  const ocultarDestinatarios = ref(true);
  const enviando = ref(false);

  // Si la cuenta elegida desaparece, pasamos a la primera disponible.
  watch(
    () => props.cuentas,
    (cuentas) => {
      const sigueExistiendo = cuentas.some(
        (c) => String(c.id) === cuentaOrigenId.value,
      );
      if (!sigueExistiendo) {
        cuentaOrigenId.value = String(cuentas[0]?.id ?? "");
      }
    },
    { immediate: true },
  );

  const plantillaSeleccionada = computed(
    () =>
      plantillas.value.find(
        (p) => String(p.id) === plantillaSeleccionadaId.value,
      ) ?? null,
  );
  const variablesPlantilla = computed(() =>
    variablesUnicasPlantilla(plantillaSeleccionada.value),
  );
  const variablesFaltantes = computed(() =>
    variablesSinValor(variablesPlantilla.value, valoresPlantilla.value),
  );
  const puedeAplicar = computed(
    () =>
      plantillaSeleccionada.value !== null &&
      variablesFaltantes.value.length === 0,
  );
  const cuentaOrigen = computed(
    () =>
      props.cuentas.find((c) => String(c.id) === cuentaOrigenId.value) ?? null,
  );
  const destinatariosUnicos = computed(() =>
    calcularDestinatariosUnicos(destinatarios.value, contactosPorGrupo.value),
  );

  const { reintentarRecargaPendiente } = useRecargaRedactar(
    {
      contactos,
      grupos,
      plantillas,
      destinatarios,
      contactosPorGrupo,
      plantillaSeleccionadaId,
      plantillaEnBorrador,
      valoresPlantilla,
      estadoPlantilla,
      confirmacionPendiente,
      aviso,
      error,
      enviando,
    },
    () => props.versionRecarga,
    () => emit("recargarCuentas"),
  );

  function agregarDestinatario(nuevo: DestinatarioBorrador) {
    if (!destinatarios.value.some((d) => d.clave === nuevo.clave)) {
      destinatarios.value.push(nuevo);
    }
  }

  function agregarContactoSeleccionado(id: string) {
    error.value = "";
    const contacto = contactos.value.find((c) => String(c.id) === id);
    if (contacto) {
      const email = contacto.email.trim();
      agregarDestinatario({
        tipo: "email",
        clave: email.toLowerCase(),
        email,
        texto: email,
      });
    }
    contactoSeleccionadoId.value = "";
  }

  async function agregarGrupoSeleccionado(id: string) {
    error.value = "";
    const grupo = grupos.value.find((g) => String(g.id) === id);
    grupoSeleccionadoId.value = "";
    if (!grupo) return;
    const clave = `grupo:${grupo.id}`;
    if (destinatarios.value.some((d) => d.clave === clave)) return;
    try {
      const miembros = await invoke<Contacto[]>("contactos_de_grupo", {
        grupoId: grupo.id,
      });
      const nuevoMapa = new Map(contactosPorGrupo.value);
      nuevoMapa.set(grupo.id, miembros);
      contactosPorGrupo.value = nuevoMapa;
      agregarDestinatario({
        tipo: "grupo",
        clave,
        grupoId: grupo.id,
        texto: `Grupo: ${grupo.nombre}`,
      });
    } catch (e) {
      error.value = String(e);
    }
  }

  function agregarEmailManual() {
    error.value = "";
    const email = emailManual.value.trim();
    if (email === "") return;
    if (!esEmailValido(email)) {
      error.value = `El email "${email}" no tiene un formato válido.`;
      return;
    }
    agregarDestinatario({
      tipo: "email",
      clave: email.toLowerCase(),
      email,
      texto: email,
    });
    emailManual.value = "";
  }

  function quitarDestinatario(clave: string) {
    destinatarios.value = destinatarios.value.filter((d) => d.clave !== clave);
  }

  function aplicarSeleccionPlantilla(nuevoId: string) {
    plantillaSeleccionadaId.value = nuevoId;
    estadoPlantilla.value = "rellenando";
    valoresPlantilla.value = {};
    confirmacionPendiente.value = null;
    error.value = "";
    aviso.value = "";
    const plantilla =
      plantillas.value.find((p) => String(p.id) === nuevoId) ?? null;
    plantillaEnBorrador.value = plantilla ? { ...plantilla } : null;
  }

  function solicitarCambioPlantilla(nuevoId: string) {
    if (enviando.value || nuevoId === plantillaSeleccionadaId.value) return;
    if (
      hayDatosPlantillaEscritos(estadoPlantilla.value, valoresPlantilla.value)
    ) {
      confirmacionPendiente.value = { tipo: "cambiar", plantillaId: nuevoId };
      return;
    }
    aplicarSeleccionPlantilla(nuevoId);
  }

  function actualizarValorPlantilla(variable: string, valor: string) {
    valoresPlantilla.value = { ...valoresPlantilla.value, [variable]: valor };
  }

  function aplicarValoresPlantilla() {
    const plantilla = plantillaSeleccionada.value;
    if (!plantilla) return;
    const textos = resolverTextoPlantilla(plantilla, valoresPlantilla.value);
    asunto.value = textos.asunto;
    cuerpo.value = textos.cuerpo;
    estadoPlantilla.value = "aplicada";
    confirmacionPendiente.value = null;
  }

  function solicitarAplicarValores() {
    if (enviando.value || !puedeAplicar.value) return;
    if (asunto.value.trim() !== "" || cuerpo.value.trim() !== "") {
      confirmacionPendiente.value = { tipo: "aplicar" };
      return;
    }
    aplicarValoresPlantilla();
  }

  function editarValoresPlantilla() {
    if (enviando.value) return;
    estadoPlantilla.value = "rellenando";
    confirmacionPendiente.value = null;
  }

  function accionBotonPlantilla() {
    if (estadoPlantilla.value === "rellenando") solicitarAplicarValores();
    else editarValoresPlantilla();
  }

  function confirmarAccionPendiente() {
    if (enviando.value) return;
    const pendiente = confirmacionPendiente.value;
    if (!pendiente) return;
    if (pendiente.tipo === "aplicar") aplicarValoresPlantilla();
    else aplicarSeleccionPlantilla(pendiente.plantillaId);
  }

  function cancelarAccionPendiente() {
    confirmacionPendiente.value = null;
  }

  async function adjuntarArchivos() {
    error.value = "";
    try {
      const seleccion = await open({
        multiple: true,
        title: "Seleccionar archivos",
      });
      if (!seleccion) return;
      const rutas = Array.isArray(seleccion) ? seleccion : [seleccion];
      for (const ruta of rutas) {
        if (adjuntos.value.some((a) => a.ruta === ruta)) continue;
        try {
          const info = await invoke<Adjunto>("info_archivo", { ruta });
          if (!adjuntos.value.some((a) => a.ruta === info.ruta)) {
            adjuntos.value.push(info);
          }
        } catch (e) {
          error.value = String(e);
        }
      }
    } catch (e) {
      error.value = String(e);
    }
  }

  function quitarAdjunto(ruta: string) {
    adjuntos.value = adjuntos.value.filter((a) => a.ruta !== ruta);
  }

  function enviar() {
    if (enviando.value) return;
    error.value = "";
    exito.value = "";
    confirmacion.value = null;
    const emails = destinatariosUnicos.value;
    const fallo = validarEnvioRedactar({
      tieneCuenta: cuentaOrigen.value !== null,
      emails,
      plantillaActiva: plantillaSeleccionada.value !== null,
      estadoPlantilla: estadoPlantilla.value,
      variablesFaltantes: variablesFaltantes.value,
      asunto: asunto.value,
      cuerpo: cuerpo.value,
    });
    if (fallo) {
      error.value = fallo;
      return;
    }
    const cuenta = cuentaOrigen.value;
    if (!cuenta) return;
    ocultarDestinatarios.value = emails.length > 1;
    confirmacion.value = {
      origen: cuenta,
      emails: [...emails],
      asunto: asunto.value,
      cuerpo: cuerpo.value,
      adjuntos: adjuntos.value.map((adjunto) => ({ ...adjunto })),
    };
  }

  function volverAEditar() {
    if (enviando.value) return;
    confirmacion.value = null;
    error.value = "";
  }

  function limpiarFormulario() {
    destinatarios.value = [];
    contactosPorGrupo.value = new Map();
    contactoSeleccionadoId.value = "";
    grupoSeleccionadoId.value = "";
    emailManual.value = "";
    plantillaSeleccionadaId.value = "";
    plantillaEnBorrador.value = null;
    valoresPlantilla.value = {};
    estadoPlantilla.value = "rellenando";
    confirmacionPendiente.value = null;
    aviso.value = "";
    asunto.value = "";
    cuerpo.value = "";
    adjuntos.value = [];
    confirmacion.value = null;
    ocultarDestinatarios.value = true;
    error.value = "";
  }

  async function confirmarYEnviar() {
    if (enviando.value) return;
    const datos = confirmacion.value;
    if (!datos) return;
    enviando.value = true;
    error.value = "";
    exito.value = "";
    try {
      await invoke("enviar_correo", {
        cuentaId: datos.origen.id,
        destinatarios: datos.emails,
        ocultarDestinatarios:
          datos.emails.length > 1 ? ocultarDestinatarios.value : false,
        asunto: datos.asunto,
        cuerpo: datos.cuerpo,
        adjuntos: datos.adjuntos.map((adjunto) => adjunto.ruta),
      });
      exito.value = `Gmail aceptó el correo para enviarlo a ${datos.emails.length} destinatario(s). Si alguna dirección no existe, recibirás un aviso de rebote (Mail Delivery Subsystem) en tu bandeja de entrada.`;
      limpiarFormulario();
    } catch (e) {
      error.value = String(e);
    } finally {
      enviando.value = false;
      reintentarRecargaPendiente();
    }
  }

  return {
    contactos, grupos, plantillas,
    cuentaOrigenId,
    destinatarios,
    contactoSeleccionadoId, grupoSeleccionadoId, emailManual,
    plantillaSeleccionadaId, plantillaSeleccionada,
    valoresPlantilla, estadoPlantilla, confirmacionPendiente,
    asunto, cuerpo, aviso, adjuntos,
    error, exito, confirmacion, ocultarDestinatarios, enviando,
    variablesFaltantes, puedeAplicar, destinatariosUnicos,
    agregarContactoSeleccionado, agregarGrupoSeleccionado,
    agregarEmailManual, quitarDestinatario,
    solicitarCambioPlantilla, actualizarValorPlantilla,
    accionBotonPlantilla, confirmarAccionPendiente,
    cancelarAccionPendiente,
    adjuntarArchivos, quitarAdjunto,
    enviar, confirmarYEnviar, volverAEditar,
  };
}
