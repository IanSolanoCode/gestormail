// Tipos compartidos por los componentes del frontend.
// Correo coincide con la struct Correo de src-tauri/src/lib.rs.
export interface Correo {
  id: number;
  remitente: string;
  asunto: string;
  leido: boolean;
  cuerpo: string;
}

// Cuenta de ejemplo para la barra lateral (por ahora datos de prueba).
export interface Cuenta {
  id: number;
  nombre: string;
  email: string;
}

// Contacto coincide con la struct Contacto de src-tauri/src/db.rs.
export interface Contacto {
  id: number;
  nombre: string;
  email: string;
}

// Vistas principales que puede mostrar App.vue.
export type Vista = "correos" | "contactos";
