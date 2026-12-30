// Estado y carga de la bandeja: cuenta activa, carpetas, contadores,
// paginación, selección, modo lista/leyendo, scroll y respuestas atrasadas.

import { computed, nextTick, ref, watch } from "vue";
import type { Ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import type {
  Carpeta,
  Correo,
  Cuenta,
  EstadoCarpeta,
  PaginaCorreos,
  Vista,
} from "../types";
import { nombreCarpetaSegunRuta } from "../utils/carpetas";
import { combinarPaginaCorreos } from "../utils/correos";

export interface ListaCorreosRef {
  guardarScroll: () => void;
  restaurarScroll: () => void;
}

export function useBandeja(
  cuentas: Ref<Cuenta[]>,
  vistaActual: Ref<Vista>,
  listaRef: Ref<ListaCorreosRef | null>,
) {
  // Cuenta activa para la bandeja: por ahora, la primera cuenta conectada.
  const cuentaActiva = computed(() => cuentas.value[0] ?? null);

  // Carpetas reales de Gmail de la cuenta activa y sus contadores STATUS.
  const carpetas = ref<Carpeta[]>([]);
  const estadosCarpetas = ref<Record<string, EstadoCarpeta>>({});
  const errorCarpetas = ref("");

  // Carpeta activa: ruta IMAP original (por defecto INBOX).
  const carpetaActiva = ref("INBOX");

  // Lista reactiva con los correos reales de la carpeta activa.
  const correos = ref<Correo[]>([]);
  const totalCorreos = ref(0);
  const hayMas = ref(false);
  const cargandoCorreos = ref(false);
  const cargandoMas = ref(false);
  const errorCorreos = ref("");
  const errorCargarMas = ref("");

  // Secuencias para descartar respuestas atrasadas de las cargas.
  let secuenciaCorreos = 0;
  let secuenciaCarpetas = 0;
  let secuenciaEstados = 0;
  let cuentaIdAnterior: number | null = null;

  // Correo seleccionado actualmente; se pasa como prop a ListaCorreos y VisorCorreo.
  const correoSeleccionado = ref<Correo | null>(null);

  // Modo de la vista de correos: "lista" (bandeja a todo el ancho) o "leyendo".
  const modoCorreos = ref<"lista" | "leyendo">("lista");

  // Nombre amigable (en español) de la carpeta activa para el encabezado de la lista.
  const nombreCarpetaActiva = computed(() =>
    nombreCarpetaSegunRuta(carpetas.value, carpetaActiva.value),
  );

  // Carga las carpetas reales de la cuenta activa y luego sus contadores.
  async function cargarCarpetas() {
    const cuenta = cuentaActiva.value;
    if (!cuenta) {
      carpetas.value = [];
      estadosCarpetas.value = {};
      errorCarpetas.value = "";
      return;
    }

    const solicitud = ++secuenciaCarpetas;
    errorCarpetas.value = "";

    try {
      const lista = await invoke<Carpeta[]>("listar_carpetas", {
        cuentaId: cuenta.id,
      });
      if (
        solicitud !== secuenciaCarpetas ||
        cuentaActiva.value?.id !== cuenta.id
      ) {
        return;
      }
      carpetas.value = lista;
      await cargarEstadosCarpetas(lista.map((carpeta) => carpeta.rutaImap));
    } catch (e) {
      if (
        solicitud !== secuenciaCarpetas ||
        cuentaActiva.value?.id !== cuenta.id
      ) {
        return;
      }
      // Si falla la carga se avisa en la barra lateral (que deja Bandeja de entrada visible).
      carpetas.value = [];
      estadosCarpetas.value = {};
      errorCarpetas.value = String(e);
    }
  }

  // Pide total y no leídos de las carpetas con estado_carpetas (STATUS).
  async function cargarEstadosCarpetas(rutas?: string[]) {
    const id = cuentaActiva.value?.id ?? null;
    if (id === null) {
      estadosCarpetas.value = {};
      return;
    }

    const listaRutas = rutas ?? carpetas.value.map((carpeta) => carpeta.rutaImap);
    if (listaRutas.length === 0) {
      estadosCarpetas.value = {};
      return;
    }

    const solicitud = ++secuenciaEstados;
    try {
      const estados = await invoke<EstadoCarpeta[]>("estado_carpetas", {
        cuentaId: id,
        rutas: listaRutas,
      });

      // Ignoramos si la cuenta cambió o llegó una recarga posterior.
      if (solicitud !== secuenciaEstados || cuentaActiva.value?.id !== id) {
        return;
      }

      const mapa: Record<string, EstadoCarpeta> = {};
      for (const estado of estados) {
        mapa[estado.rutaImap] = estado;
      }
      estadosCarpetas.value = mapa;
    } catch (e) {
      if (solicitud !== secuenciaEstados || cuentaActiva.value?.id !== id) {
        return;
      }
      errorCarpetas.value = String(e);
    }
  }

  // Pide la primera página (50 correos) de la carpeta activa y reinicia totales.
  async function cargarCorreos() {
    const id = cuentaActiva.value?.id ?? null;
    const ruta = carpetaActiva.value;
    const solicitud = ++secuenciaCorreos;

    errorCorreos.value = "";
    errorCargarMas.value = "";

    if (id === null) {
      correos.value = [];
      totalCorreos.value = 0;
      hayMas.value = false;
      cargandoCorreos.value = false;
      cargandoMas.value = false;
      return;
    }

    cargandoCorreos.value = true;
    cargandoMas.value = false;

    try {
      const pagina = await invoke<PaginaCorreos>("listar_correos", {
        cuentaId: id,
        rutaImap: ruta,
        desplazamiento: 0,
        limite: 50,
      });

      // Respuesta atrasada: cambió la cuenta, la carpeta o hubo otra recarga.
      if (
        solicitud !== secuenciaCorreos ||
        cuentaActiva.value?.id !== id ||
        carpetaActiva.value !== ruta
      ) {
        return;
      }

      correos.value = pagina.correos;
      totalCorreos.value = pagina.total;
      hayMas.value = pagina.hayMas;

      // Si el correo seleccionado ya no está en la lista, quitamos la selección.
      if (
        correoSeleccionado.value &&
        !pagina.correos.some((c) => c.uid === correoSeleccionado.value?.uid)
      ) {
        correoSeleccionado.value = null;
      }
    } catch (e) {
      if (
        solicitud !== secuenciaCorreos ||
        cuentaActiva.value?.id !== id ||
        carpetaActiva.value !== ruta
      ) {
        return;
      }
      correos.value = [];
      totalCorreos.value = 0;
      hayMas.value = false;
      errorCorreos.value = String(e);
    } finally {
      if (solicitud === secuenciaCorreos) {
        cargandoCorreos.value = false;
      }
    }
  }

  // Pide el siguiente bloque de 50 correos y lo añade sin duplicar UIDs.
  async function cargarMasCorreos() {
    const id = cuentaActiva.value?.id ?? null;
    const ruta = carpetaActiva.value;
    if (
      id === null ||
      cargandoMas.value ||
      cargandoCorreos.value ||
      !hayMas.value
    ) {
      return;
    }

    const solicitud = secuenciaCorreos;
    const desplazamiento = correos.value.length;
    cargandoMas.value = true;
    errorCargarMas.value = "";

    try {
      const pagina = await invoke<PaginaCorreos>("listar_correos", {
        cuentaId: id,
        rutaImap: ruta,
        desplazamiento,
        limite: 50,
      });

      if (
        solicitud !== secuenciaCorreos ||
        cuentaActiva.value?.id !== id ||
        carpetaActiva.value !== ruta
      ) {
        return;
      }

      correos.value = combinarPaginaCorreos(correos.value, pagina.correos);
      totalCorreos.value = pagina.total;
      hayMas.value = pagina.hayMas;
    } catch (e) {
      if (
        solicitud !== secuenciaCorreos ||
        cuentaActiva.value?.id !== id ||
        carpetaActiva.value !== ruta
      ) {
        return;
      }
      errorCargarMas.value = String(e);
    } finally {
      if (solicitud === secuenciaCorreos) {
        cargandoMas.value = false;
      }
    }
  }

  // Botón Actualizar: recarga desde el principio y refresca los contadores.
  async function actualizarBandeja() {
    errorCarpetas.value = "";
    await cargarCorreos();
    if (carpetas.value.length > 0) {
      await cargarEstadosCarpetas();
    } else {
      await cargarCarpetas();
    }
  }

  // Emits: SidebarCuentas avisa con la ruta real de la carpeta elegida.
  function seleccionarCarpeta(rutaImap: string) {
    // Pulsar la carpeta ya activa equivale a "Actualizar" y vuelve a la lista.
    if (vistaActual.value === "correos" && carpetaActiva.value === rutaImap) {
      modoCorreos.value = "lista";
      correoSeleccionado.value = null;
      void actualizarBandeja();
      return;
    }

    const cambiaCarpeta = carpetaActiva.value !== rutaImap;
    const entraEnCorreos = vistaActual.value !== "correos";
    if (cambiaCarpeta) {
      carpetaActiva.value = rutaImap;
    }
    if (entraEnCorreos) {
      vistaActual.value = "correos";
    }
    if (cambiaCarpeta || entraEnCorreos) {
      // El watch recarga la lista; aquí refrescamos también los contadores.
      void cargarEstadosCarpetas();
    }
  }

  // Al cambiar la cuenta, la carpeta activa o la vista: volver siempre a "lista"
  // sin selección. Si cambia la cuenta se recargan carpetas y contadores; si la
  // vista es "correos", se recarga la página de la carpeta activa.
  watch(
    [
      () => cuentaActiva.value?.id ?? null,
      () => carpetaActiva.value,
      () => vistaActual.value,
    ],
    ([id, , vista]) => {
      const cambioCuenta = id !== cuentaIdAnterior;
      cuentaIdAnterior = id;

      if (cambioCuenta) {
        cargarCarpetas();
        if (carpetaActiva.value !== "INBOX") {
          carpetaActiva.value = "INBOX";
          return;
        }
      }

      modoCorreos.value = "lista";
      correoSeleccionado.value = null;
      if (vista === "correos") {
        cargarCorreos();
      }
    },
    { immediate: true },
  );

  // Emits: ListaCorreos avisa con "seleccionar" al hacer clic en una fila.
  // Guardamos el scroll de la lista y pasamos a modo "leyendo".
  function seleccionarCorreo(correo: Correo) {
    listaRef.value?.guardarScroll();
    correoSeleccionado.value = correo;
    modoCorreos.value = "leyendo";
  }

  // Vuelve a la lista sin recargar y restaura su posición de scroll.
  function volverALista() {
    modoCorreos.value = "lista";
    nextTick(() => {
      listaRef.value?.restaurarScroll();
    });
  }

  // La tecla Esc también vuelve a la lista cuando se está leyendo un correo.
  function manejarTeclaGlobal(evento: KeyboardEvent) {
    if (
      evento.key === "Escape" &&
      vistaActual.value === "correos" &&
      modoCorreos.value === "leyendo"
    ) {
      volverALista();
    }
  }

  return {
    cuentaActiva,
    carpetas,
    estadosCarpetas,
    errorCarpetas,
    carpetaActiva,
    correos,
    totalCorreos,
    hayMas,
    cargandoCorreos,
    cargandoMas,
    errorCorreos,
    errorCargarMas,
    correoSeleccionado,
    modoCorreos,
    nombreCarpetaActiva,
    cargarEstadosCarpetas,
    cargarMasCorreos,
    actualizarBandeja,
    seleccionarCarpeta,
    seleccionarCorreo,
    volverALista,
    manejarTeclaGlobal,
  };
}
