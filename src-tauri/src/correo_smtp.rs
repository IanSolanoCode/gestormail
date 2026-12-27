// Envío de correos por SMTP de Gmail con OAuth2 (XOAUTH2) sobre TLS.
//
// Seguridad:
// - Nunca se registran tokens, destinatarios, asunto, cuerpo ni nombres de adjuntos.
// - Los mensajes de error son genéricos en español y no incluyen esos datos.
// - El access token solo vive en memoria de Rust (google_auth::EstadoTokens).
// - No se reintenta automáticamente: un reintento podría duplicar el correo.
// - Gmail guarda la copia en Enviados al enviar por SMTP; no se hace APPEND a IMAP.

use lettre::message::header::ContentType;
use lettre::message::{Attachment, Mailbox, MultiPart, SinglePart};
use lettre::transport::smtp::authentication::{Credentials, Mechanism};
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use std::collections::HashSet;
use std::path::Path;
use std::time::Duration;
use tauri::{AppHandle, State};

use crate::db::{self, EstadoDb};
use crate::google_auth::{self, EstadoTokens};

const SERVIDOR_SMTP: &str = "smtp.gmail.com";
const PUERTO_SMTP: u16 = 465;
const MAX_DESTINATARIOS: usize = 100;
// 18 MB de adjuntos: en Base64 ocupan ~24 MB y Gmail limita el mensaje a 25 MB.
const MAX_ADJUNTOS_BYTES: u64 = 18 * 1024 * 1024;
const TIMEOUT_ENVIO: Duration = Duration::from_secs(60);
const MENSAJE_SESION_CADUCADA: &str =
    "La sesión de Google caducó. Elimina la cuenta y vuelve a conectarla.";

// Adjunto leído de disco (solo se usa en memoria para construir el MIME).
struct AdjuntoCargado {
    nombre: String,
    contenido: Vec<u8>,
    tipo: ContentType,
}

// Valida formato de email básico y estricto (ASCII, sin espacios ni CR/LF).
fn email_valido(email: &str) -> bool {
    if email.is_empty() || email.len() > 254 || !email.is_ascii() {
        return false;
    }
    if email.contains('\r') || email.contains('\n') || email.chars().any(char::is_whitespace) {
        return false;
    }

    let mut partes = email.split('@');
    let Some(local) = partes.next() else {
        return false;
    };
    let Some(dominio) = partes.next() else {
        return false;
    };
    if partes.next().is_some() || local.is_empty() || local.len() > 64 || dominio.is_empty() {
        return false;
    }

    if local.starts_with('.') || local.ends_with('.') || local.contains("..") {
        return false;
    }
    let local_valido = local.chars().all(|c| {
        c.is_ascii_alphanumeric()
            || matches!(
                c,
                '.' | '!'
                    | '#'
                    | '$'
                    | '%'
                    | '&'
                    | '\''
                    | '*'
                    | '+'
                    | '/'
                    | '='
                    | '?'
                    | '^'
                    | '_'
                    | '`'
                    | '{'
                    | '|'
                    | '}'
                    | '~'
                    | '-'
            )
    });
    if !local_valido {
        return false;
    }

    let etiquetas: Vec<&str> = dominio.split('.').collect();
    if etiquetas.len() < 2 {
        return false;
    }
    etiquetas.iter().all(|etiqueta| {
        !etiqueta.is_empty()
            && etiqueta.len() <= 63
            && !etiqueta.starts_with('-')
            && !etiqueta.ends_with('-')
            && etiqueta.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    })
}

// Valida cantidad, formato y duplicados. Normaliza con trim y minúsculas.
fn validar_destinatarios(destinatarios: &[String]) -> Result<Vec<String>, String> {
    if destinatarios.is_empty() {
        return Err("Agrega al menos un destinatario.".to_string());
    }
    if destinatarios.len() > MAX_DESTINATARIOS {
        return Err("No se pueden enviar a más de 100 destinatarios.".to_string());
    }

    let mut normalizados = Vec::with_capacity(destinatarios.len());
    let mut vistos = HashSet::new();

    for bruto in destinatarios {
        if bruto.contains('\r') || bruto.contains('\n') {
            return Err("Un destinatario contiene saltos de línea no permitidos.".to_string());
        }
        let email = bruto.trim().to_ascii_lowercase();
        if !email_valido(&email) {
            return Err("Hay un destinatario con formato de email no válido.".to_string());
        }
        if !vistos.insert(email.clone()) {
            return Err("Hay destinatarios repetidos.".to_string());
        }
        normalizados.push(email);
    }

    Ok(normalizados)
}

fn validar_asunto(asunto: &str) -> Result<String, String> {
    if asunto.contains('\r') || asunto.contains('\n') {
        return Err("El asunto contiene saltos de línea no permitidos.".to_string());
    }
    let limpio = asunto.trim();
    if limpio.is_empty() {
        return Err("El asunto no puede estar vacío.".to_string());
    }
    Ok(limpio.to_string())
}

// Tipo MIME aproximado por extensión; desconocido -> application/octet-stream.
fn tipo_mime_por_extension(nombre: &str) -> &'static str {
    let extension = Path::new(nombre)
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    match extension.as_str() {
        "pdf" => "application/pdf",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "txt" => "text/plain",
        "csv" => "text/csv",
        "html" | "htm" => "text/html",
        "css" => "text/css",
        "js" => "text/javascript",
        "json" => "application/json",
        "xml" => "application/xml",
        "zip" => "application/zip",
        "rar" => "application/vnd.rar",
        "7z" => "application/x-7z-compressed",
        "gz" | "gzip" => "application/gzip",
        "tar" => "application/x-tar",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "ppt" => "application/vnd.ms-powerpoint",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" => "audio/ogg",
        "mp4" => "video/mp4",
        "mov" => "video/quicktime",
        "avi" => "video/x-msvideo",
        "mkv" => "video/x-matroska",
        "ics" => "text/calendar",
        "eml" => "message/rfc822",
        _ => "application/octet-stream",
    }
}

// Valida rutas (archivo existente, no carpeta) y suma tamaños antes de leer.
fn leer_adjuntos(rutas: &[String]) -> Result<Vec<AdjuntoCargado>, String> {
    let mut total: u64 = 0;

    for ruta in rutas {
        let metadata = std::fs::metadata(ruta)
            .map_err(|_| "Uno de los adjuntos no existe o no es un archivo accesible.".to_string())?;
        if !metadata.is_file() {
            return Err("Uno de los adjuntos no es un archivo válido.".to_string());
        }
        total = total
            .checked_add(metadata.len())
            .ok_or_else(|| "Los adjuntos superan el tamaño máximo permitido (18 MB).".to_string())?;
        if total > MAX_ADJUNTOS_BYTES {
            return Err("Los adjuntos superan el tamaño máximo permitido (18 MB).".to_string());
        }
    }

    let mut cargados = Vec::with_capacity(rutas.len());
    let mut total_leido: u64 = 0;

    for ruta in rutas {
        let contenido = std::fs::read(ruta)
            .map_err(|_| "No se pudo leer uno de los adjuntos.".to_string())?;
        total_leido = total_leido
            .checked_add(contenido.len() as u64)
            .ok_or_else(|| "Los adjuntos superan el tamaño máximo permitido (18 MB).".to_string())?;
        if total_leido > MAX_ADJUNTOS_BYTES {
            return Err("Los adjuntos superan el tamaño máximo permitido (18 MB).".to_string());
        }

        let nombre = Path::new(ruta)
            .file_name()
            .and_then(|nombre| nombre.to_str())
            .filter(|nombre| !nombre.is_empty())
            .ok_or_else(|| "El nombre de un adjunto no es válido.".to_string())?
            .to_string();
        if nombre.contains('\r') || nombre.contains('\n') {
            return Err("El nombre de un adjunto no es válido.".to_string());
        }

        let tipo = ContentType::parse(tipo_mime_por_extension(&nombre))
            .unwrap_or_else(|_| ContentType::parse("application/octet-stream").unwrap());

        cargados.push(AdjuntoCargado {
            nombre,
            contenido,
            tipo,
        });
    }

    Ok(cargados)
}

// Construye el mensaje MIME. Lettre codifica asunto y nombres de archivo no ASCII
// (encoded-words / RFC 2231) y elimina la cabecera Bcc del mensaje enviado.
fn construir_mensaje(
    email_cuenta: &str,
    destinatarios: &[String],
    ocultar_destinatarios: bool,
    asunto: &str,
    cuerpo: &str,
    adjuntos: &[AdjuntoCargado],
) -> Result<Message, String> {
    let origen: Mailbox = email_cuenta
        .parse()
        .map_err(|_| "El correo de la cuenta no es válido.".to_string())?;

    let mut builder = Message::builder()
        .from(origen.clone())
        .subject(asunto.to_string());

    if ocultar_destinatarios && destinatarios.len() > 1 {
        // Para = propia cuenta; el resto va en Cco (Bcc).
        builder = builder.to(origen);
        for email in destinatarios {
            let buzon: Mailbox = email
                .parse()
                .map_err(|_| "Hay un destinatario con formato de email no válido.".to_string())?;
            builder = builder.bcc(buzon);
        }
    } else {
        for email in destinatarios {
            let buzon: Mailbox = email
                .parse()
                .map_err(|_| "Hay un destinatario con formato de email no válido.".to_string())?;
            builder = builder.to(buzon);
        }
    }

    if adjuntos.is_empty() {
        builder
            .header(ContentType::TEXT_PLAIN)
            .body(cuerpo.to_string())
            .map_err(|_| "No se pudo preparar el correo para enviar.".to_string())
    } else {
        let mut multipart = MultiPart::mixed().singlepart(SinglePart::plain(cuerpo.to_string()));
        for adjunto in adjuntos {
            let parte = Attachment::new(adjunto.nombre.clone())
                .body(adjunto.contenido.clone(), adjunto.tipo.clone());
            multipart = multipart.singlepart(parte);
        }
        builder
            .multipart(multipart)
            .map_err(|_| "No se pudo preparar el correo para enviar.".to_string())
    }
}

// Traduce errores SMTP a mensajes claros sin exponer detalles del servidor.
fn mensaje_error_smtp(error: &lettre::transport::smtp::Error) -> String {
    let codigo = error.status().map(u16::from);

    // 535/534: credenciales rechazadas (token OAuth caducado o revocado).
    if matches!(codigo, Some(535) | Some(534)) {
        return MENSAJE_SESION_CADUCADA.to_string();
    }
    if error.is_timeout() {
        return "Se agotó el tiempo de espera al enviar el correo.".to_string();
    }
    if error.is_tls() {
        return "No se pudo establecer una conexión segura con Gmail.".to_string();
    }
    if codigo.is_some() {
        return "Gmail rechazó el envío del correo.".to_string();
    }
    "No se pudo enviar el correo. Comprueba la conexión e inténtalo de nuevo.".to_string()
}

// Comando Tauri: valida y envía un correo real por SMTP de Gmail con XOAUTH2.
#[tauri::command]
pub async fn enviar_correo(
    app: AppHandle,
    estado: State<'_, EstadoDb>,
    tokens: State<'_, EstadoTokens>,
    cuenta_id: i64,
    destinatarios: Vec<String>,
    ocultar_destinatarios: bool,
    asunto: String,
    cuerpo: String,
    adjuntos: Vec<String>,
) -> Result<(), String> {
    // 1. Cuenta de Gmail conectada.
    let cuenta = db::obtener_cuenta(&estado, cuenta_id)?;
    if cuenta.proveedor != "gmail" {
        return Err("Por ahora solo se admiten cuentas de Gmail.".to_string());
    }

    // 2. Validaciones en Rust (no se confía solo en el frontend).
    let destinatarios = validar_destinatarios(&destinatarios)?;
    let asunto = validar_asunto(&asunto)?;
    let adjuntos_cargados = leer_adjuntos(&adjuntos)?;

    // 3. Access token en memoria (se renueva si hace falta).
    let access_token = google_auth::obtener_access_token(&app, &tokens, &cuenta).await?;

    // 4. Mensaje MIME.
    let mensaje = construir_mensaje(
        &cuenta.email,
        &destinatarios,
        ocultar_destinatarios,
        &asunto,
        &cuerpo,
        &adjuntos_cargados,
    )?;

    // 5. Transporte SMTP con TLS implícito (465) y solo XOAUTH2.
    let credenciales = Credentials::new(cuenta.email.clone(), access_token);
    let mailer: AsyncSmtpTransport<Tokio1Executor> =
        AsyncSmtpTransport::<Tokio1Executor>::relay(SERVIDOR_SMTP)
            .map_err(|_| "No se pudo preparar la conexión segura con Gmail.".to_string())?
            .port(PUERTO_SMTP)
            .credentials(credenciales)
            .authentication(vec![Mechanism::Xoauth2])
            .timeout(Some(TIMEOUT_ENVIO))
            .build();

    // 6. Envío con timeout total de 60 segundos y sin reintentos automáticos.
    match tokio::time::timeout(TIMEOUT_ENVIO, mailer.send(mensaje)).await {
        Err(_) => Err("Se agotó el tiempo de espera al enviar el correo.".to_string()),
        Ok(Ok(_)) => Ok(()),
        Ok(Err(error)) => Err(mensaje_error_smtp(&error)),
    }
}
