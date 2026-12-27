// Inicio de sesión con Google para aplicaciones de escritorio (OAuth 2.0 + PKCE).
// Flujo oficial: navegador del sistema + redirect URI loopback (127.0.0.1) en un
// puerto aleatorio, con PKCE S256 y parámetro state.
//
// Seguridad: NUNCA se imprimen ni se incluyen en errores el contenido de
// google_client.json, el client_secret, los códigos de autorización ni los tokens.

mod credenciales;
mod inicio_sesion;
mod servidor_local;
mod tokens;

pub use credenciales::eliminar_refresh_token;
pub(crate) use credenciales::obtener_access_token;
pub use inicio_sesion::conectar_cuenta_gmail;
pub use tokens::{olvidar_token_en_memoria, registrar_estado, EstadoTokens};
