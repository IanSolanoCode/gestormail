// Lectura del contenido de un correo concreto (solo lectura, límite de 25 MB).

use futures_util::TryStreamExt;
use mail_parser::{HeaderName, MessageParser, PartKind};
use serde::Serialize;
use tauri::{AppHandle, State};
use tokio::net::TcpStream;
use tokio_rustls::client::TlsStream;

use crate::db::{self, EstadoDb};
use crate::google_auth::{self, EstadoTokens};

use super::conexion::conectar_y_autenticar;

// Tamaño máximo del mensaje completo que aceptamos descargar (25 MB).
const TAMANO_MAXIMO_CORREO: u32 = 25 * 1024 * 1024;

// Metadatos de un adjunto: nunca se devuelve su contenido al frontend.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdjuntoInfo {
    pub nombre: String,
    pub tipo: String,
    pub tamano: u64,
}

// Correo completo para el visor. El HTML llega sin sanear y se limpia en el
// frontend con DOMPurify; el texto plano se muestra siempre como texto.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CorreoCompleto {
    pub uid: u32,
    pub remitente: String,
    pub remitente_email: String,
    pub para: Vec<String>,
    pub cc: Vec<String>,
    pub message_id: Option<String>,
    pub references: Option<String>,
    pub reply_to: Vec<String>,
    pub asunto: String,
    pub fecha: String,
    pub texto_plano: Option<String>,
    pub html: Option<String>,
    pub adjuntos: Vec<AdjuntoInfo>,
}

// Convierte en Vec<String> los emails de una lista de direcciones (Para/Cc).
fn direcciones_a_emails(lista: Option<mail_parser::AddressList<'_>>) -> Vec<String> {
    lista
        .into_iter()
        .flat_map(|direcciones| direcciones.mailboxes())
        .filter_map(|buzon| buzon.address().map(|email| email.to_string()))
        .collect()
}

// Analiza el mensaje completo descargado y construye el CorreoCompleto.
fn analizar_correo(
    uid: u32,
    cuerpo: &[u8],
    fecha_interna: Option<String>,
) -> Result<CorreoCompleto, String> {
    let mensaje = MessageParser::new()
        .parse(cuerpo)
        .ok_or_else(|| "No se pudo interpretar el contenido del correo.".to_string())?;

    // Remitente: nombre si existe; si no, su email.
    let mut remitente = "(sin remitente)".to_string();
    let mut remitente_email = String::new();
    if let Some(lista) = mensaje.from() {
        if let Some(buzon) = lista.mailboxes().next() {
            if let Some(email) = buzon.address() {
                remitente_email = email.to_string();
            }
            if let Some(nombre) = buzon.name() {
                let nombre = nombre.trim();
                if !nombre.is_empty() {
                    remitente = nombre.to_string();
                }
            }
            if remitente == "(sin remitente)" && !remitente_email.is_empty() {
                remitente = remitente_email.clone();
            }
        }
    }

    let asunto = mensaje
        .subject()
        .map(str::trim)
        .filter(|texto| !texto.is_empty())
        .unwrap_or("(sin asunto)")
        .to_string();

    let fecha = mensaje
        .date()
        .map(|fecha| fecha.to_rfc3339())
        .or(fecha_interna)
        .unwrap_or_default();

    let para = direcciones_a_emails(mensaje.to());
    let cc = direcciones_a_emails(mensaje.cc());
    let reply_to = direcciones_a_emails(mensaje.reply_to());

    // mail-parser devuelve el identificador sin los ángulos; los restauramos
    // para que el frontend y el envío trabajen con el Message-ID completo.
    let message_id = mensaje
        .message_id()
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(|id| format!("<{id}>"));

    // References se devuelve como el valor de la cabecera, sin interpretarlo.
    let references = mensaje
        .headers()
        .get(HeaderName::References)
        .map(|cabecera| String::from_utf8_lossy(cabecera.raw_value()).trim().to_string())
        .filter(|valor| !valor.is_empty());

    // Solo tomamos partes reales de texto (Kind::Text) y de HTML (Kind::Html)
    // para no convertir automáticamente una en la otra.
    let mut textos = Vec::new();
    for parte in mensaje.text_body() {
        if matches!(parte.kind(), PartKind::Text) {
            if let Some(texto) = parte.text() {
                textos.push(texto.into_owned());
            }
        }
    }
    let mut htmls = Vec::new();
    for parte in mensaje.html_body() {
        if matches!(parte.kind(), PartKind::Html) {
            if let Some(html) = parte.text() {
                htmls.push(html.into_owned());
            }
        }
    }

    let texto_plano = if textos.is_empty() {
        None
    } else {
        Some(textos.join("\n\n"))
    };
    let html = if htmls.is_empty() {
        None
    } else {
        Some(htmls.join("\n"))
    };

    // Si no hay ni texto ni HTML, devolvemos un mensaje de texto por defecto.
    let texto_plano = if texto_plano.is_none() && html.is_none() {
        Some("(Este correo no tiene contenido de texto.)".to_string())
    } else {
        texto_plano
    };

    // Adjuntos: solo nombre, tipo y tamaño; nunca su contenido.
    let mut adjuntos = Vec::new();
    for parte in mensaje.attachments() {
        let nombre = parte
            .attachment_name()
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .unwrap_or("(sin nombre)")
            .to_string();
        let tipo = parte
            .content_type()
            .map(|ct| match ct.subtype() {
                Some(subtipo) => format!("{}/{}", ct.ctype(), subtipo),
                None => ct.ctype().to_string(),
            })
            .unwrap_or_else(|| "application/octet-stream".to_string());
        adjuntos.push(AdjuntoInfo {
            nombre,
            tipo,
            tamano: parte.decoded_len() as u64,
        });
    }

    Ok(CorreoCompleto {
        uid,
        remitente,
        remitente_email,
        para,
        cc,
        message_id,
        references,
        reply_to,
        asunto,
        fecha,
        texto_plano,
        html,
        adjuntos,
    })
}

// EXAMINE + UID FETCH del tamaño y, si cabe, del mensaje completo con
// BODY.PEEK[] (nunca marca como leído).
async fn obtener_correo_en_sesion(
    sesion: &mut async_imap::Session<TlsStream<TcpStream>>,
    ruta_imap: &str,
    uid: u32,
) -> Result<CorreoCompleto, String> {
    sesion.examine(ruta_imap).await.map_err(|e| {
        format!("No se pudo abrir la carpeta '{ruta_imap}' en modo de solo lectura: {e}")
    })?;

    // 1. Primero consultamos el tamaño RFC822.SIZE del mensaje.
    let mut flujo_tamano = sesion
        .uid_fetch(uid.to_string(), "(RFC822.SIZE)")
        .await
        .map_err(|e| format!("No se pudo consultar el tamaño del correo: {e}"))?;
    let fetch_tamano = flujo_tamano
        .try_next()
        .await
        .map_err(|e| format!("No se pudo consultar el tamaño del correo: {e}"))?
        .ok_or_else(|| "No se encontró el correo solicitado.".to_string())?;
    let tamano = fetch_tamano
        .size
        .ok_or_else(|| "Gmail no informó del tamaño del correo.".to_string())?;
    drop(flujo_tamano);

    if tamano > TAMANO_MAXIMO_CORREO {
        return Err("Este correo es demasiado grande para mostrarlo todavía.".to_string());
    }

    // 2. Descargamos el mensaje completo sin marcarlo como leído.
    let mut flujo = sesion
        .uid_fetch(uid.to_string(), "(INTERNALDATE BODY.PEEK[])")
        .await
        .map_err(|e| format!("No se pudo descargar el correo: {e}"))?;

    let mut resultado = Err("No se encontró el correo solicitado.".to_string());
    while let Some(fetch) = flujo
        .try_next()
        .await
        .map_err(|e| format!("Error al descargar el correo: {e}"))?
    {
        if let Some(cuerpo) = fetch.body() {
            let fecha_interna = fetch.internal_date().map(|fecha| fecha.to_rfc3339());
            resultado = analizar_correo(uid, cuerpo, fecha_interna);
            break;
        }
    }

    resultado
}

// Comando Tauri: descarga y analiza un correo concreto (solo lectura).
// Nunca marca como leído, nunca registra su contenido y no devuelve los
// bytes de los adjuntos, solo sus metadatos.
#[tauri::command]
pub async fn obtener_correo(
    app: AppHandle,
    estado: State<'_, EstadoDb>,
    tokens: State<'_, EstadoTokens>,
    cuenta_id: i64,
    ruta_imap: String,
    uid: u32,
) -> Result<CorreoCompleto, String> {
    let cuenta = db::obtener_cuenta(&estado, cuenta_id)?;
    if cuenta.proveedor != "gmail" {
        return Err("Por ahora solo se admiten cuentas de Gmail.".to_string());
    }

    let access_token = google_auth::obtener_access_token(&app, &tokens, &cuenta).await?;
    let mut sesion = conectar_y_autenticar(&cuenta.email, &access_token).await?;

    let resultado = obtener_correo_en_sesion(&mut sesion, &ruta_imap, uid).await;

    // LOGOUT siempre, aunque la descarga o el análisis hayan fallado.
    let _ = sesion.logout().await;

    resultado
}

#[cfg(test)]
mod pruebas {
    use super::*;

    // Analiza un mensaje inventado con cabeceras de hilo y Reply-To.
    #[test]
    fn analizar_correo_extrae_cabeceras_de_hilo() {
        let bruto = b"From: Uno <uno@ejemplo.com>\r\n\
To: Dos <dos@ejemplo.com>\r\n\
Cc: Tres <tres@ejemplo.com>\r\n\
Reply-To: Respuesta <respuesta@ejemplo.com>, otra@ejemplo.com\r\n\
Message-ID: <original@ejemplo.com>\r\n\
References: <raiz@ejemplo.com> <original@ejemplo.com>\r\n\
Subject: Hola\r\n\
Date: Tue, 29 Dec 2026 10:00:00 +0000\r\n\
Content-Type: text/plain; charset=utf-8\r\n\
\r\n\
Cuerpo del correo\r\n";

        let correo = analizar_correo(7, bruto, None).expect("correo válido");
        assert_eq!(correo.message_id.as_deref(), Some("<original@ejemplo.com>"));
        assert_eq!(
            correo.references.as_deref(),
            Some("<raiz@ejemplo.com> <original@ejemplo.com>")
        );
        assert_eq!(
            correo.reply_to,
            vec!["respuesta@ejemplo.com", "otra@ejemplo.com"]
        );
        assert_eq!(correo.para, vec!["dos@ejemplo.com"]);
        assert_eq!(correo.cc, vec!["tres@ejemplo.com"]);
    }

    #[test]
    fn analizar_correo_sin_cabeceras_de_hilo_las_deja_vacias() {
        let bruto = b"From: Uno <uno@ejemplo.com>\r\n\
To: Dos <dos@ejemplo.com>\r\n\
Subject: Sin hilo\r\n\
Content-Type: text/plain; charset=utf-8\r\n\
\r\n\
Hola\r\n";

        let correo = analizar_correo(8, bruto, None).expect("correo válido");
        assert_eq!(correo.message_id, None);
        assert_eq!(correo.references, None);
        assert!(correo.reply_to.is_empty());
    }
}
