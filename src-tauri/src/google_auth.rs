// Inicio de sesión con Google para aplicaciones de escritorio (OAuth 2.0 + PKCE).
// Flujo oficial: navegador del sistema + redirect URI loopback (127.0.0.1) en un
// puerto aleatorio, con PKCE S256 y parámetro state.
//
// Seguridad: NUNCA se imprimen ni se incluyen en errores el contenido de
// google_client.json, el client_secret, los códigos de autorización ni los tokens.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use rand::RngCore;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use url::Url;

use crate::db::{self, Cuenta, EstadoDb};

// Nombre del servicio en el almacén de credenciales del sistema.
// El usuario de la entrada será el correo de la cuenta.
const SERVICIO_CREDENCIALES: &str = "gestormail";

const URL_AUTORIZACION: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const URL_TOKEN: &str = "https://oauth2.googleapis.com/token";
const URL_USERINFO: &str = "https://openidconnect.googleapis.com/v1/userinfo";
const SCOPE: &str = "openid email https://mail.google.com/";
const ESPERA_MAXIMA: Duration = Duration::from_secs(120);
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
fn guardar_token_en_memoria(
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
fn leer_token_en_memoria(estado: &EstadoTokens, email: &str) -> Option<String> {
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

// Forma del google_client.json de un cliente de escritorio de Google Cloud.
// Solo se leen los campos necesarios; el resto se ignora.
#[derive(Deserialize)]
struct ClienteOAuth {
    client_id: String,
    client_secret: String,
}

#[derive(Deserialize)]
struct ArchivoClienteGoogle {
    installed: Option<ClienteOAuth>,
    web: Option<ClienteOAuth>,
}

// Respuesta del endpoint de tokens. Nunca se imprime su contenido.
#[derive(Deserialize)]
struct RespuestaToken {
    access_token: Option<String>,
    refresh_token: Option<String>,
    id_token: Option<String>,
    expires_in: Option<u64>,
    error: Option<String>,
}

#[derive(Deserialize)]
struct DatosUsuarioGoogle {
    email: Option<String>,
}

// Lee google_client.json desde app_data_dir en tiempo de ejecución.
// No se guarda ni se muestra ninguna credencial.
fn leer_cliente_google(app: &AppHandle) -> Result<ClienteOAuth, String> {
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

// Genera bytes aleatorios seguros y los devuelve en Base64URL sin relleno.
fn generar_aleatorio(cantidad_bytes: usize) -> String {
    let mut bytes = vec![0u8; cantidad_bytes];
    rand::rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

// Guarda el refresh token en el almacén de credenciales del sistema y
// comprueba leyéndolo de vuelta que quedó guardado de verdad. Nunca imprime
// ni registra el token.
fn guardar_refresh_token(email: &str, refresh_token: &str) -> Result<(), String> {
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

// Página HTML simple que se muestra en el navegador al volver del callback.
fn pagina_html(titulo: &str, mensaje: &str) -> String {
    format!(
        "<!doctype html><html lang=\"es\"><head><meta charset=\"utf-8\"><title>{titulo}</title></head>\
         <body style=\"font-family: sans-serif; text-align: center; padding: 3rem;\">\
         <h1>{titulo}</h1><p>{mensaje}</p></body></html>"
    )
}

fn respuesta_http(estado: &str, html: &str) -> String {
    format!(
        "HTTP/1.1 {estado}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{html}",
        html.len()
    )
}

// Abre un listener temporal solo en 127.0.0.1 (puerto aleatorio), espera una
// única petición del navegador y se cierra. Devuelve el código de autorización.
async fn esperar_codigo(listener: TcpListener, state_esperado: &str) -> Result<String, String> {
    let atender = async {
        let (mut stream, _) = listener
            .accept()
            .await
            .map_err(|e| format!("Error en el servidor local de espera: {e}"))?;

        // Leemos la petición HTTP (cabeceras incluidas) con un límite de tamaño.
        let mut buffer = Vec::new();
        let mut trozo = [0u8; 1024];
        loop {
            let leidos = stream
                .read(&mut trozo)
                .await
                .map_err(|e| format!("Error al leer la respuesta del navegador: {e}"))?;
            if leidos == 0 {
                break;
            }
            buffer.extend_from_slice(&trozo[..leidos]);
            if buffer.windows(4).any(|w| w == b"\r\n\r\n") || buffer.len() > 16_384 {
                break;
            }
        }

        let peticion = String::from_utf8_lossy(&buffer);
        let linea = peticion.lines().next().unwrap_or("");
        let objetivo = linea.split_whitespace().nth(1).unwrap_or("/");

        // Parseamos la ruta y sus parámetros de consulta (?code=...&state=...).
        let url = Url::parse(&format!("http://127.0.0.1{objetivo}"))
            .map_err(|_| "La respuesta del navegador no es una URL válida.".to_string())?;
        let parametros: HashMap<String, String> = url.query_pairs().into_owned().collect();

        let resultado: Result<String, String> = if let Some(error) = parametros.get("error") {
            if error == "access_denied" {
                Err("Has cancelado el inicio de sesión en Google.".to_string())
            } else {
                Err(format!("Google devolvió un error de autorización: {error}"))
            }
        } else if parametros.get("state").map(String::as_str) != Some(state_esperado) {
            // El state no coincide: puede ser una respuesta falsa o antigua.
            Err("La respuesta de Google no coincide con la solicitud (state inválido).".to_string())
        } else if let Some(codigo) = parametros.get("code") {
            if codigo.is_empty() {
                Err("Google devolvió un código de autorización vacío.".to_string())
            } else {
                Ok(codigo.clone())
            }
        } else {
            Err("Google no devolvió ningún código de autorización.".to_string())
        };

        // Respondemos al navegador con una página simple en español.
        let (estado_http, html) = match &resultado {
            Ok(_) => (
                "200 OK",
                pagina_html(
                    "Cuenta conectada",
                    "Cuenta conectada, ya puedes volver a Gestormail.",
                ),
            ),
            Err(_) => (
                "400 Bad Request",
                pagina_html(
                    "No se pudo conectar la cuenta",
                    "No se pudo conectar la cuenta. Vuelve a Gestormail para ver el error.",
                ),
            ),
        };
        let _ = stream.write_all(respuesta_http(estado_http, &html).as_bytes()).await;
        let _ = stream.shutdown().await;

        resultado
    };

    // Límite de 2 minutos para completar el inicio de sesión en el navegador.
    match tokio::time::timeout(ESPERA_MAXIMA, atender).await {
        Ok(resultado) => resultado,
        Err(_) => Err(
            "Se agotó el tiempo de espera (2 minutos) para completar el inicio de sesión en Google."
                .to_string(),
        ),
    }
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
