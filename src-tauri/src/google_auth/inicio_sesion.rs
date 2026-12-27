// Flujo OAuth 2.0 + PKCE de inicio de sesión con Google para escritorio.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use rand::RngCore;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;
use tokio::net::TcpListener;
use url::Url;

use crate::db::{self, Cuenta, EstadoDb};

use super::credenciales::{guardar_refresh_token, leer_cliente_google, RespuestaToken, URL_TOKEN};
use super::servidor_local::esperar_codigo;
use super::tokens::{guardar_token_en_memoria, EstadoTokens};

const URL_AUTORIZACION: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const URL_USERINFO: &str = "https://openidconnect.googleapis.com/v1/userinfo";
const SCOPE: &str = "openid email https://mail.google.com/";

#[derive(Deserialize)]
struct DatosUsuarioGoogle {
    email: Option<String>,
}

// Genera bytes aleatorios seguros y los devuelve en Base64URL sin relleno.
fn generar_aleatorio(cantidad_bytes: usize) -> String {
    let mut bytes = vec![0u8; cantidad_bytes];
    rand::rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

// Obtiene el correo de la cuenta desde el id_token (JWT) o, si no está,
// desde el endpoint userinfo de OpenID Connect.
async fn obtener_email(
    http: &reqwest::Client,
    id_token: Option<&str>,
    access_token: &str,
) -> Result<String, String> {
    // Intentamos leer el payload del id_token (segunda parte del JWT).
    if let Some(jwt) = id_token {
        if let Some(payload) = jwt.split('.').nth(1) {
            if let Ok(bytes) = URL_SAFE_NO_PAD.decode(payload.trim_end_matches('=')) {
                if let Ok(datos) = serde_json::from_slice::<DatosUsuarioGoogle>(&bytes) {
                    if let Some(email) = datos.email.filter(|e| !e.is_empty()) {
                        return Ok(email);
                    }
                }
            }
        }
    }

    // Alternativa: preguntar al endpoint userinfo con el access token.
    let respuesta = http
        .get(URL_USERINFO)
        .bearer_auth(access_token)
        .send()
        .await
        .map_err(|e| format!("No se pudo consultar el correo de la cuenta en Google: {e}"))?;

    if !respuesta.status().is_success() {
        return Err("Google no permitió obtener el correo de la cuenta.".to_string());
    }

    let datos: DatosUsuarioGoogle = respuesta
        .json()
        .await
        .map_err(|_| "Google devolvió una respuesta inesperada al pedir el correo.".to_string())?;

    datos
        .email
        .filter(|e| !e.is_empty())
        .ok_or_else(|| "No se pudo obtener el correo de la cuenta de Google.".to_string())
}

// Comando Tauri: inicia el flujo OAuth2 de Google, guarda el refresh token en
// el almacén del sistema y registra/actualiza la cuenta en SQLite.
#[tauri::command]
pub async fn conectar_cuenta_gmail(
    app: AppHandle,
    estado: State<'_, EstadoDb>,
    estado_tokens: State<'_, EstadoTokens>,
) -> Result<Cuenta, String> {
    // 1. Credenciales del cliente de escritorio (se leen en tiempo de ejecución).
    let cliente = leer_cliente_google(&app)?;

    // 2. PKCE: code_verifier aleatorio y code_challenge = Base64URL(SHA256(verifier)).
    let code_verifier = generar_aleatorio(64);
    let code_challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(code_verifier.as_bytes()));

    // 3. Parámetro state aleatorio para proteger contra CSRF.
    let state = generar_aleatorio(32);

    // 4. Servidor local temporal solo en 127.0.0.1, en un puerto libre aleatorio.
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|e| format!("No se pudo abrir el servidor local de espera: {e}"))?;
    let puerto = listener
        .local_addr()
        .map_err(|e| format!("No se pudo obtener el puerto local: {e}"))?
        .port();
    let redirect_uri = format!("http://127.0.0.1:{puerto}");

    // 5. URL de autorización de Google con scopes de correo, acceso offline y PKCE.
    let mut url = Url::parse(URL_AUTORIZACION)
        .map_err(|_| "URL de autorización de Google inválida.".to_string())?;
    url.query_pairs_mut()
        .append_pair("client_id", &cliente.client_id)
        .append_pair("redirect_uri", &redirect_uri)
        .append_pair("response_type", "code")
        .append_pair("scope", SCOPE)
        .append_pair("access_type", "offline")
        .append_pair("prompt", "consent")
        .append_pair("state", &state)
        .append_pair("code_challenge", &code_challenge)
        .append_pair("code_challenge_method", "S256");

    // 6. Abrimos el navegador del sistema con el plugin opener.
    app.opener()
        .open_url(url.as_str(), None::<&str>)
        .map_err(|e| format!("No se pudo abrir el navegador: {e}"))?;

    // 7. Esperamos el código de autorización en el callback local.
    let codigo = esperar_codigo(listener, &state).await?;

    // 8. Canjeamos el código por tokens. Google exige el client_secret en el
    // intercambio aunque se use PKCE con un cliente de escritorio.
    let http = reqwest::Client::new();
    let respuesta = http
        .post(URL_TOKEN)
        .form(&[
            ("client_id", cliente.client_id.as_str()),
            ("client_secret", cliente.client_secret.as_str()),
            ("code", codigo.as_str()),
            ("code_verifier", code_verifier.as_str()),
            ("grant_type", "authorization_code"),
            ("redirect_uri", redirect_uri.as_str()),
        ])
        .send()
        .await
        .map_err(|e| format!("No se pudo contactar con Google para obtener los tokens: {e}"))?;

    let codigo_estado = respuesta.status();
    let datos: RespuestaToken = respuesta
        .json()
        .await
        .map_err(|_| "Google devolvió una respuesta inesperada al pedir los tokens.".to_string())?;

    if !codigo_estado.is_success() {
        let motivo = datos.error.unwrap_or_else(|| "error desconocido".to_string());
        return Err(format!("Google rechazó el inicio de sesión ({motivo})."));
    }

    let access_token = datos
        .access_token
        .ok_or_else(|| "Google no devolvió un token de acceso.".to_string())?;
    let refresh_token = datos.refresh_token.ok_or_else(|| {
        "Google no devolvió un token de actualización. Revoca el acceso de Gestormail en tu cuenta de Google e inténtalo de nuevo.".to_string()
    })?;

    // 9. Correo de la cuenta desde el id_token o desde userinfo.
    let email = obtener_email(&http, datos.id_token.as_deref(), &access_token).await?;

    // 10. Guardamos SOLO el refresh token en el almacén del sistema y
    // registramos/actualizamos la cuenta en SQLite (sin tokens).
    guardar_refresh_token(&email, &refresh_token)?;
    let cuenta = db::guardar_cuenta_gmail(&estado, &email)?;

    // 11. El access token recién obtenido se queda solo en memoria para poder
    // usarlo enseguida sin renovar; nunca se escribe en disco.
    guardar_token_en_memoria(
        &estado_tokens,
        &email,
        access_token,
        datos.expires_in.unwrap_or(3600),
    );

    Ok(cuenta)
}
