// Ajustes de privacidad/comportamiento y su sincronización con VistaAjustes.

import { ref } from "vue";
import { invoke } from "@tauri-apps/api/core";

export function useAjustes() {
  // Por defecto true si los ajustes aún no existen en SQLite.
  const cargarImagenesRemotas = ref(true);
  const marcarLeidoAlAbrir = ref(true);

  // Lee un ajuste booleano de SQLite; si no existe o falla usa el valor por defecto.
  async function cargarAjusteBooleano(
    clave: string,
    porDefecto: boolean,
  ): Promise<boolean> {
    try {
      const valor = await invoke<string | null>("obtener_ajuste", { clave });
      if (valor === "true") return true;
      if (valor === "false") return false;
      return porDefecto;
    } catch (e) {
      console.error(`No se pudo cargar el ajuste ${clave}:`, e);
      return porDefecto;
    }
  }

  // Carga ambos ajustes al montar.
  async function cargarAjustes() {
    const [imagenes, marcarAlAbrir] = await Promise.all([
      cargarAjusteBooleano("cargar_imagenes_remotas", true),
      cargarAjusteBooleano("marcar_leido_al_abrir", true),
    ]);
    cargarImagenesRemotas.value = imagenes;
    marcarLeidoAlAbrir.value = marcarAlAbrir;
  }

  // Emits: VistaAjustes avisa cuando guardó un nuevo valor de cada interruptor.
  function actualizarAjusteImagenes(valor: boolean) {
    cargarImagenesRemotas.value = valor;
  }

  function actualizarAjusteMarcarLeido(valor: boolean) {
    marcarLeidoAlAbrir.value = valor;
  }

  return {
    cargarImagenesRemotas,
    marcarLeidoAlAbrir,
    cargarAjustes,
    actualizarAjusteImagenes,
    actualizarAjusteMarcarLeido,
  };
}
