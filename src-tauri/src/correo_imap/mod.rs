// Módulo IMAP de Gmail dividido por responsabilidad.
// Lectura con EXAMINE/STATUS/BODY.PEEK; SELECT solo para cambiar banderas.

mod banderas;
mod carpetas;
mod conexion;
mod lectura;
mod listado;

pub use banderas::{marcar_favorito, marcar_leido};
pub use carpetas::{estado_carpetas, listar_carpetas};
pub use lectura::obtener_correo;
pub use listado::listar_correos;
