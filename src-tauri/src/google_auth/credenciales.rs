// Credenciales OAuth de Google: google_client.json, refresh token en el
// almacén del sistema y renovación del access token.

use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::db::Cuenta;

use super::tokens::{guardar_token_en_memoria, leer_token_en_memoria, EstadoTokens};

// Nombre del servicio en el almacén de credenciales del sistema.
// El usuario de la entrada será el correo de la cuenta.
const SERVICIO_CREDENCIALES: &str = "gestormail";

pub(super) const URL_TOKEN: &str = "https://oauth2.googleapis.com/token";

// Forma del google_client.json de un cliente de escritorio de Google Cloud.
// Solo se leen los campos necesarios; el resto se ignora.
#[derive(Deserialize)]
pub(super) struct ClienteOAuth {
    pub(super) client_id: String,
    pub(super) client_secret: String,
}

#[derive(Deserialize)]
struct ArchivoClienteGoogle {
    installed: Option<ClienteOAuth>,
    web: Option<ClienteOAuth>,
}

// Respuesta del endpoint de tokens. Nunca se imprime su contenido.
#[derive(Deserialize)]
pub(super) struct RespuestaToken {
    pub(super) access_token: Option<String>,
    pub(super) refresh_token: Option<String>,
    pub(super) id_token: Option<String>,
    pub(super) expires_in: Option<u64>,
    pub(super) error: Option<String>,
}

// Lee google_client.json desde app_data_dir en tiempo de ejecución.
// No se guarda ni se muestra ninguna credencial.
pub(super) fn leer_cliente_google(app: &AppHandle) -> Result<ClienteOAuth, String> {
    let ruta = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("No se pudo obtener la carpeta de datos de la app: {e}"))?
        .join("google_client.json");

    if !ruta.exists() {
        return Err(format!(
            "No se encontró google_client.json en {}. Descárgalo de Google Cloud Console (cliente de escritorio) y colócalo ahí.",
            ruta.display()
        ));
    }

    let contenido = std::fs::read_to_string(&ruta)
        .map_err(|e| format!("No se pudo leer google_client.json: {e}"))?;

    // No incluimos el error de serde por si acaso; solo un mensaje genérico.
    let archivo: ArchivoClienteGoogle = serde_json::from_str(&contenido)
        .map_err(|_| "google_client.json no tiene el formato esperado de un cliente de escritorio de Google.".to_string())?;

    archivo
        .installed
        .or(archivo.web)
        .ok_or_else(|| "google_client.json no contiene las credenciales del cliente OAuth.".to_string())
}

// Guarda el refresh token en el almacén de credenciales del sistema y
// comprueba leyéndolo de vuelta que quedó guardado de verdad. Nunca imprime
// ni registra el token.
pub(super) fn guardar_refresh_token(email: &str, refresh_token: &str) -> Result<(), String> {
    // Servicio y usuario deben ser exactamente los mismos que al leerlo
    // después en obtener_access_token (servicio "gestormail", usuario = correo).
    let entrada = keyring::Entry::new(SERVICIO_CREDENCIALES, email)
        .map_err(|e| format!("No se pudo acceder al almacén de credenciales del sistema: {e}"))?;
    entrada
        .set_password(refresh_token)
        .map_err(|e| format!("No se pudo guardar el token de actualización en el almacén de credenciales: {e}"))?;

    // Verificación inmediata: lo leemos de vuelta y comparamos en memoria.
    match entrada.get_password() {
        Ok(guardado) if guardado == refresh_token => Ok(()),
        _ => Err("No se pudo guardar la sesión de forma segura en este equipo.".to_string()),
    }
}

// Borra el refresh token del almacén de credenciales. Si no existía, no es error.
pub fn eliminar_refresh_token(email: &str) -> Result<(), String> {
    let entrada = keyring::Entry::new(SERVICIO_CREDENCIALES, email)
        .map_err(|e| format!("No se pudo acceder al almacén de credenciales del sistema: {e}"))?;
    match entrada.delete_credential() {
        Ok(()) => Ok(()),
        Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(format!(
            "No se pudo borrar el token del almacén de credenciales: {e}"
        )),
    }
}

// Obtiene un access token válido para la cuenta: lo saca de la caché en memoria
// si aún sirve o lo renueva con el refresh token del almacén del sistema.
// Es una función interna: nunca se expone como comando de Tauri.
pub(crate) async fn obtener_access_token(
    app: &AppHandle,
    estado_tokens: &EstadoTokens,
    cuenta: &Cuenta,
) -> Result<String, String> {
    // 1. Si hay token en memoria y no está a punto de caducar, lo reutilizamos.
    if let Some(token) = leer_token_en_memoria(estado_tokens, &cuenta.email) {
        return Ok(token);
    }

    // 2. Si no, leemos el refresh token del almacén de credenciales del sistema.
    let entrada = keyring::Entry::new(SERVICIO_CREDENCIALES, &cuenta.email)
        .map_err(|e| format!("No se pudo acceder al almacén de credenciales del sistema: {e}"))?;
    let refresh_token = match entrada.get_password() {
        Ok(token) => token,
        Err(keyring::Error::NoEntry) => {
            return Err(
                "No hay una sesión guardada para esta cuenta. Elimina la cuenta y vuelve a conectarla."
                    .to_string(),
            )
        }
        Err(e) => {
            return Err(format!(
                "No se pudo leer la sesión del almacén de credenciales: {e}"
            ))
        }
    };

    // 3. Pedimos un access token nuevo a Google con grant_type=refresh_token.
    let cliente = leer_cliente_google(app)?;
    let http = reqwest::Client::new();
    let respuesta = http
        .post(URL_TOKEN)
        .form(&[
            ("client_id", cliente.client_id.as_str()),
            ("client_secret", cliente.client_secret.as_str()),
            ("refresh_token", refresh_token.as_str()),
            ("grant_type", "refresh_token"),
        ])
        .send()
        .await
        .map_err(|e| format!("No se pudo contactar con Google para renovar el acceso: {e}"))?;

    let codigo_estado = respuesta.status();
    let datos: RespuestaToken = respuesta.json().await.map_err(|_| {
        "Google devolvió una respuesta inesperada al renovar el acceso.".to_string()
    })?;

    if !codigo_estado.is_success() {
        // invalid_grant = refresh token caducado o revocado por el usuario.
        if datos.error.as_deref() == Some("invalid_grant") {
            return Err(
                "La sesión de Google caducó. Elimina la cuenta y vuelve a conectarla.".to_string(),
            );
        }
        let motivo = datos.error.unwrap_or_else(|| "error desconocido".to_string());
        return Err(format!(
            "Google rechazó la renovación del acceso ({motivo})."
        ));
    }

    let access_token = datos
        .access_token
        .ok_or_else(|| "Google no devolvió un token de acceso al renovar.".to_string())?;
    let expires_in = datos.expires_in.unwrap_or(3600);

    // 4. Guardamos el nuevo access token SOLO en memoria con su caducidad.
    guardar_token_en_memoria(estado_tokens, &cuenta.email, access_token.clone(), expires_in);

    Ok(access_token)
}
