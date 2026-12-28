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

// Reparte destinatarios entre Para y Cco. Con ocultar activo y varios
// destinatarios, Para es la propia cuenta y Cco el resto (sin duplicar la cuenta).
fn repartir_destinatarios(
    email_cuenta: &str,
    destinatarios: &[String],
    ocultar_destinatarios: bool,
) -> (Vec<String>, Vec<String>) {
    if ocultar_destinatarios && destinatarios.len() > 1 {
        let cuenta = email_cuenta.trim().to_ascii_lowercase();
        let cco = destinatarios
            .iter()
            .filter(|email| email.trim().to_ascii_lowercase() != cuenta)
            .cloned()
            .collect();
        (vec![email_cuenta.to_string()], cco)
    } else {
        (destinatarios.to_vec(), Vec::new())
    }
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
    if !email_valido(email_cuenta) {
        return Err("El correo de la cuenta no es válido.".to_string());
    }
    let origen: Mailbox = email_cuenta
        .parse()
        .map_err(|_| "El correo de la cuenta no es válido.".to_string())?;

    let mut builder = Message::builder()
        .from(origen)
        .subject(asunto.to_string());

    let (para, cco) = repartir_destinatarios(email_cuenta, destinatarios, ocultar_destinatarios);
    for email in &para {
        let buzon: Mailbox = email
            .parse()
            .map_err(|_| "Hay un destinatario con formato de email no válido.".to_string())?;
        builder = builder.to(buzon);
    }
    for email in &cco {
        let buzon: Mailbox = email
            .parse()
            .map_err(|_| "Hay un destinatario con formato de email no válido.".to_string())?;
        builder = builder.bcc(buzon);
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

#[cfg(test)]
mod pruebas {
    use super::*;

    // Devuelve el valor de una cabecera (To, Bcc...) del mensaje formateado.
    fn encabezado(mensaje: &Message, nombre: &str) -> Option<String> {
        let texto = String::from_utf8_lossy(&mensaje.formatted()).into_owned();
        let prefijo = format!("{}:", nombre.to_ascii_lowercase());
        texto
            .lines()
            .take_while(|linea| !linea.is_empty())
            .find(|linea| linea.to_ascii_lowercase().starts_with(&prefijo))
            .and_then(|linea| linea.split_once(':'))
            .map(|(_, valor)| valor.trim().to_string())
    }

    fn destinatarios_sobre(mensaje: &Message) -> Vec<String> {
        mensaje
            .envelope()
            .to()
            .iter()
            .map(|direccion| direccion.to_string())
            .collect()
    }

    #[test]
    fn email_valido_acepta_direcciones_correctas() {
        assert!(email_valido("usuario@ejemplo.com"));
        assert!(email_valido("nombre.apellido+etiqueta@sub.ejemplo.com"));
    }

    #[test]
    fn email_valido_rechaza_sin_arroba() {
        assert!(!email_valido("usuario.ejemplo.com"));
    }

    #[test]
    fn email_valido_rechaza_dos_arrobas() {
        assert!(!email_valido("usuario@ejemplo@com"));
    }

    #[test]
    fn email_valido_rechaza_espacios() {
        assert!(!email_valido("usuario @ejemplo.com"));
        assert!(!email_valido("usuario@ejemplo.com "));
    }

    #[test]
    fn email_valido_rechaza_cr_o_lf() {
        assert!(!email_valido("usuario@ejemplo.com\r"));
        assert!(!email_valido("usuario@ejemplo.com\n"));
        assert!(!email_valido("usuario@ejemplo.com\r\nBcc: otro@ejemplo.com"));
    }

    #[test]
    fn email_valido_rechaza_dominio_sin_punto() {
        assert!(!email_valido("usuario@ejemplo"));
    }

    #[test]
    fn email_valido_rechaza_demasiado_largo() {
        let largo = format!("{}@ejemplo.com", "a".repeat(250));
        assert!(largo.len() > 254);
        assert!(!email_valido(&largo));
    }

    #[test]
    fn validar_destinatarios_rechaza_lista_vacia() {
        let lista: Vec<String> = Vec::new();
        assert_eq!(
            validar_destinatarios(&lista).unwrap_err(),
            "Agrega al menos un destinatario."
        );
    }

    #[test]
    fn validar_destinatarios_rechaza_mas_de_cien() {
        let lista: Vec<String> = (0..101)
            .map(|i| format!("destinatario{i}@ejemplo.com"))
            .collect();
        assert_eq!(
            validar_destinatarios(&lista).unwrap_err(),
            "No se pueden enviar a más de 100 destinatarios."
        );
    }

    #[test]
    fn validar_destinatarios_rechaza_duplicados_con_distinta_capitalizacion() {
        let lista = vec![
            "Usuario@Ejemplo.com".to_string(),
            "usuario@ejemplo.com".to_string(),
        ];
        assert_eq!(
            validar_destinatarios(&lista).unwrap_err(),
            "Hay destinatarios repetidos."
        );
    }

    #[test]
    fn validar_destinatarios_rechaza_crlf_en_valor_bruto() {
        let con_crlf = vec!["usuario@ejemplo.com\r\nBcc: otro@ejemplo.com".to_string()];
        assert_eq!(
            validar_destinatarios(&con_crlf).unwrap_err(),
            "Un destinatario contiene saltos de línea no permitidos."
        );

        let con_lf = vec!["usuario@ejemplo.com\n".to_string()];
        assert_eq!(
            validar_destinatarios(&con_lf).unwrap_err(),
            "Un destinatario contiene saltos de línea no permitidos."
        );
    }

    #[test]
    fn validar_asunto_rechaza_vacio() {
        assert_eq!(
            validar_asunto("").unwrap_err(),
            "El asunto no puede estar vacío."
        );
    }

    #[test]
    fn validar_asunto_rechaza_solo_espacios() {
        assert_eq!(
            validar_asunto("   \t  ").unwrap_err(),
            "El asunto no puede estar vacío."
        );
    }

    #[test]
    fn validar_asunto_rechaza_cr_o_lf() {
        assert_eq!(
            validar_asunto("Hola\r\nBcc: otro@ejemplo.com").unwrap_err(),
            "El asunto contiene saltos de línea no permitidos."
        );
        assert_eq!(
            validar_asunto("Hola\nmundo").unwrap_err(),
            "El asunto contiene saltos de línea no permitidos."
        );
    }

    #[test]
    fn validar_asunto_acepta_tildes() {
        assert_eq!(
            validar_asunto("  Reunión de mañana  ").unwrap(),
            "Reunión de mañana"
        );
    }

    #[test]
    fn ocultar_destinatarios_pone_cuenta_en_para_y_resto_en_cco() {
        let cuenta = "cuenta@ejemplo.com";
        let destinatarios = vec![
            "uno@ejemplo.com".to_string(),
            "dos@ejemplo.com".to_string(),
        ];

        let (para, cco) = repartir_destinatarios(cuenta, &destinatarios, true);
        assert_eq!(para, vec![cuenta.to_string()]);
        assert_eq!(cco, destinatarios);

        let mensaje = construir_mensaje(cuenta, &destinatarios, true, "Asunto", "Cuerpo", &[])
            .expect("mensaje válido");
        assert_eq!(encabezado(&mensaje, "To").as_deref(), Some(cuenta));
        // Lettre quita la cabecera Bcc del mensaje, pero los destinatarios van en el sobre.
        assert!(encabezado(&mensaje, "Bcc").is_none());
        let sobre = destinatarios_sobre(&mensaje);
        assert_eq!(sobre.len(), 3);
        assert!(sobre.iter().any(|d| d == cuenta));
        assert!(sobre.iter().any(|d| d == "uno@ejemplo.com"));
        assert!(sobre.iter().any(|d| d == "dos@ejemplo.com"));
    }

    #[test]
    fn ocultar_destinatarios_no_duplica_la_cuenta_en_cco() {
        let cuenta = "cuenta@ejemplo.com";
        let destinatarios = vec![
            "Cuenta@Ejemplo.com".to_string(),
            "otro@ejemplo.com".to_string(),
        ];

        let (para, cco) = repartir_destinatarios(cuenta, &destinatarios, true);
        assert_eq!(para, vec![cuenta.to_string()]);
        assert_eq!(cco, vec!["otro@ejemplo.com".to_string()]);

        let mensaje = construir_mensaje(cuenta, &destinatarios, true, "Asunto", "Cuerpo", &[])
            .expect("mensaje válido");
        assert_eq!(encabezado(&mensaje, "To").as_deref(), Some(cuenta));
        let sobre = destinatarios_sobre(&mensaje);
        assert_eq!(sobre.len(), 2);
        assert_eq!(sobre.iter().filter(|d| d.as_str() == cuenta).count(), 1);
        assert!(sobre.iter().any(|d| d == "otro@ejemplo.com"));
    }

    #[test]
    fn ocultar_destinatarios_con_cuenta_como_unico_destinatario() {
        let cuenta = "cuenta@ejemplo.com";
        let destinatarios = vec![cuenta.to_string()];

        let (para, cco) = repartir_destinatarios(cuenta, &destinatarios, true);
        assert_eq!(para, vec![cuenta.to_string()]);
        assert!(cco.is_empty());

        let mensaje = construir_mensaje(cuenta, &destinatarios, true, "Asunto", "Cuerpo", &[])
            .expect("mensaje válido");
        assert_eq!(encabezado(&mensaje, "To").as_deref(), Some(cuenta));
        assert_eq!(destinatarios_sobre(&mensaje), vec![cuenta.to_string()]);
    }

    #[test]
    fn sin_ocultar_todos_van_en_para() {
        let cuenta = "cuenta@ejemplo.com";
        let destinatarios = vec![
            "uno@ejemplo.com".to_string(),
            "dos@ejemplo.com".to_string(),
        ];

        let (para, cco) = repartir_destinatarios(cuenta, &destinatarios, false);
        assert_eq!(para, destinatarios);
        assert!(cco.is_empty());

        let mensaje = construir_mensaje(cuenta, &destinatarios, false, "Asunto", "Cuerpo", &[])
            .expect("mensaje válido");
        let to = encabezado(&mensaje, "To").expect("cabecera To");
        assert!(to.contains("uno@ejemplo.com"));
        assert!(to.contains("dos@ejemplo.com"));
        assert_eq!(destinatarios_sobre(&mensaje), destinatarios);
    }

    #[test]
    fn construir_mensaje_rechaza_cuenta_con_crlf() {
        let destinatarios = vec!["uno@ejemplo.com".to_string()];
        let resultado = construir_mensaje(
            "cuenta@ejemplo.com\r\nBcc: otro@ejemplo.com",
            &destinatarios,
            false,
            "Asunto",
            "Cuerpo",
            &[],
        );
        assert_eq!(
            resultado.err().as_deref(),
            Some("El correo de la cuenta no es válido.")
        );
    }
}
