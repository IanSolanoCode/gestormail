// Caché de access tokens de Google solo en memoria (nunca en disco ni SQLite).

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

// Si al access token en caché le queda menos que esto, se renueva antes de usarlo.
const MARGEN_RENOVACION: Duration = Duration::from_secs(300);

// Access token en memoria (nunca en disco ni en SQLite), con su caducidad.
// No implementa Debug ni Serialize para evitar que se muestre por accidente.
struct TokenEnMemoria {
    access_token: String,
    expira_en: Instant,
}

// Estado de Tauri con la caché de access tokens por correo de cuenta.
// El Mutex protege el HashMap para acceso seguro desde comandos concurrentes.
pub struct EstadoTokens {
    cache: Mutex<HashMap<String, TokenEnMemoria>>,
}

impl Default for EstadoTokens {
    fn default() -> Self {
        Self {
            cache: Mutex::new(HashMap::new()),
        }
    }
}

// Registra el estado de tokens en la app (se llama una vez en setup).
pub fn registrar_estado(app: &AppHandle) {
    app.manage(EstadoTokens::default());
}

// Guarda un access token en la caché en memoria.
pub(super) fn guardar_token_en_memoria(
    estado: &EstadoTokens,
    email: &str,
    access_token: String,
    expires_in: u64,
) {
    if let Ok(mut cache) = estado.cache.lock() {
        cache.insert(
            email.to_string(),
            TokenEnMemoria {
                access_token,
                expira_en: Instant::now() + Duration::from_secs(expires_in),
            },
        );
    }
}

// Devuelve el token en caché solo si aún le queda margen antes de caducar.
pub(super) fn leer_token_en_memoria(estado: &EstadoTokens, email: &str) -> Option<String> {
    let cache = estado.cache.lock().ok()?;
    let token = cache.get(email)?;
    if Instant::now() + MARGEN_RENOVACION < token.expira_en {
        Some(token.access_token.clone())
    } else {
        None
    }
}

// Borra el token en memoria de una cuenta (por ejemplo, al eliminarla).
pub fn olvidar_token_en_memoria(estado: &EstadoTokens, email: &str) {
    if let Ok(mut cache) = estado.cache.lock() {
        cache.remove(email);
    }
}
