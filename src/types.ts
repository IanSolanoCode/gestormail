// Tipos compartidos por los componentes del frontend.
// CorreoResumen devuelto por listar_correos (solo cabeceras de la bandeja).
// Coincide con la struct CorreoResumen de src-tauri/src/correo_imap.rs.
export interface Correo {
  uid: number;
  remitente: string;
  remitenteEmail: string;
  asunto: string;
  fecha: string;
  leido: boolean;
  favorito: boolean;
}

// Metadatos de un adjunto devueltos por obtener_correo (sin contenido).
export interface AdjuntoInfo {
  nombre: string;
  tipo: string;
  tamano: number;
}

// Correo completo devuelto por obtener_correo (coincide con CorreoCompleto
// de src-tauri/src/correo_imap.rs; Rust lo serializa en camelCase).
export interface CorreoCompleto {
  uid: number;
  remitente: string;
  remitenteEmail: string;
  para: string[];
  cc: string[];
  messageId: string | null;
  references: string | null;
  replyTo: string[];
  asunto: string;
  fecha: string;
  textoPlano: string | null;
  html: string | null;
  adjuntos: AdjuntoInfo[];
}

// Cuenta conectada; coincide con la struct Cuenta de src-tauri/src/db.rs
// (lo que devuelve listar_cuentas).
export interface Cuenta {
  id: number;
  email: string;
  proveedor: string;
}

// Carpeta IMAP devuelta por listar_carpetas (coincide con la struct Carpeta de
// src-tauri/src/correo_imap.rs). rutaImap es el nombre original de IMAP que se
// usa en todos los comandos; nombreVisible es el nombre decodificado para UI.
export interface Carpeta {
  nombre: string;
  nombreVisible: string;
  rutaImap: string;
  tipo: string;
}

// Contadores de una carpeta obtenidos con estado_carpetas (STATUS).
export interface EstadoCarpeta {
  rutaImap: string;
  total: number;
  noLeidos: number;
}

// Página de correos devuelta por listar_correos.
export interface PaginaCorreos {
  correos: Correo[];
  total: number;
  hayMas: boolean;
}

// Contacto coincide con la struct Contacto de src-tauri/src/db.rs.
export interface Contacto {
  id: number;
  nombre: string;
  email: string;
}

// Grupo coincide con la struct Grupo de src-tauri/src/db.rs.
// Rust usa rename_all = "camelCase", por eso el campo llega como totalContactos.
export interface Grupo {
  id: number;
  nombre: string;
  totalContactos: number;
}

// Plantilla coincide con la struct Plantilla de src-tauri/src/db.rs.
export interface Plantilla {
  id: number;
  nombre: string;
  asunto: string;
  cuerpo: string;
}

// Adjunto elegido con el selector de archivos (coincide con InfoArchivo de lib.rs).
export interface Adjunto {
  nombre: string;
  ruta: string;
  tamano: number;
}

// Vistas principales que puede mostrar App.vue.
export type Vista =
  | "correos"
  | "contactos"
  | "grupos"
  | "plantillas"
  | "redactar"
  | "cuentas"
  | "ajustes";
