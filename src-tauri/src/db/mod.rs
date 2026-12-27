// Módulo de base de datos local (SQLite) para Gestormail.
mod ajustes;
mod conexion;
mod contactos;
mod cuentas;
mod grupos;
mod plantillas;

pub use ajustes::{guardar_ajuste, obtener_ajuste};
pub use conexion::{EstadoDb, inicializar};
pub use contactos::{agregar_contacto, listar_contactos, Contacto};
pub use cuentas::{
    eliminar_cuenta, guardar_cuenta_gmail, listar_cuentas, obtener_cuenta, Cuenta,
};
pub use grupos::{
    agregar_contacto_a_grupo, contactos_de_grupo, crear_grupo, listar_grupos,
    quitar_contacto_de_grupo,
};
pub use plantillas::{
    actualizar_plantilla, crear_plantilla, eliminar_plantilla, listar_plantillas,
};
