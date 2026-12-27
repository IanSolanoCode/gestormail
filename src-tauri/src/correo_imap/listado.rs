// Listado paginado de correos de una carpeta (solo cabeceras y banderas).

use async_imap::types::{Fetch, Flag};
use futures_util::TryStreamExt;
use mail_parser::MessageParser;
use serde::Serialize;
use tauri::{AppHandle, State};
use tokio::net::TcpStream;
use tokio_rustls::client::TlsStream;

use crate::db::{self, EstadoDb};
use crate::google_auth::{self, EstadoTokens};

use super::conexion::conectar_y_autenticar;

// Página de correos devuelta por listar_correos.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaginaCorreos {
    pub correos: Vec<CorreoResumen>,
    pub total: u32,
    pub hay_mas: bool,
}

// Resumen de un correo para la lista de la bandeja (solo cabeceras y banderas).
// Los campos compuestos viajan a Vue en camelCase (remitenteEmail).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CorreoResumen {
    pub uid: u32,
    pub remitente: String,
    pub remitente_email: String,
    pub asunto: String,
    pub fecha: String,
    pub leido: bool,
    pub favorito: bool,
}

// Convierte un FETCH en un CorreoResumen. Las cabeceras se decodifican con
// mail-parser (palabras =?UTF-8?...?=, direcciones, fechas). Nunca se registran
// ni se incluyen en errores el remitente ni el asunto.
fn resumir_correo(fetch: &Fetch) -> Option<CorreoResumen> {
    let uid = fetch.uid?;

    let mut leido = false;
    let mut favorito = false;
    for bandera in fetch.flags() {
        match bandera {
            Flag::Seen => leido = true,
            Flag::Flagged => favorito = true,
            _ => {}
        }
    }

    // INTERNALDATE como fecha de reserva si no se puede interpretar Date.
    let fecha_interna = fetch
        .internal_date()
        .map(|fecha| fecha.to_rfc3339())
        .unwrap_or_default();

    let cabeceras = fetch.header().unwrap_or(&[]);
    let mensaje = MessageParser::new().parse(cabeceras);

    let mut asunto = "(sin asunto)".to_string();
    let mut remitente = "(sin remitente)".to_string();
    let mut remitente_email = String::new();
    let mut fecha = fecha_interna;

    if let Some(mensaje) = mensaje.as_ref() {
        // Asunto decodificado; si está vacío, texto por defecto.
        if let Some(texto) = mensaje.subject() {
            let texto = texto.trim();
            if !texto.is_empty() {
                asunto = texto.to_string();
            }
        }

        // Primer buzón del From: nombre si existe; si no, su email.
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

        // Fecha de la cabecera Date en ISO 8601; si falta, queda INTERNALDATE.
        if let Some(fecha_cabecera) = mensaje.date() {
            fecha = fecha_cabecera.to_rfc3339();
        }
    }

    Some(CorreoResumen {
        uid,
        remitente,
        remitente_email,
        asunto,
        fecha,
        leido,
        favorito,
    })
}

// Abre la carpeta en solo lectura (EXAMINE) y pide una página de correos por
// número de secuencia (los más recientes primero), sin UID SEARCH ALL.
async fn obtener_pagina_correos(
    sesion: &mut async_imap::Session<TlsStream<TcpStream>>,
    ruta_imap: &str,
    desplazamiento: u32,
    limite: u32,
) -> Result<PaginaCorreos, String> {
    // EXAMINE abre la carpeta en modo solo lectura (no cambia \Seen ni \Recent).
    let buzon = sesion.examine(ruta_imap).await.map_err(|e| {
        format!("No se pudo abrir la carpeta '{ruta_imap}' en modo de solo lectura: {e}")
    })?;
    let total = buzon.exists;

    // Carpeta vacía, desplazamiento fuera de rango o límite 0: página vacía.
    if total == 0 || limite == 0 || desplazamiento >= total {
        return Ok(PaginaCorreos {
            correos: Vec::new(),
            total,
            hay_mas: false,
        });
    }

    // Números de secuencia de los `limite` mensajes más recientes a partir de
    // `desplazamiento`: el más reciente es `total`, el siguiente `total - 1`...
    let fin = total.saturating_sub(desplazamiento);
    let inicio = fin.saturating_sub(limite).saturating_add(1);
    let rango_secuencias = format!("{inicio}:{fin}");

    // OJO: el rango son números de secuencia, así que se usa FETCH (no UID
    // FETCH, que interpretaría el rango como UIDs). Pedimos el ítem UID para
    // obtener el UID real de cada mensaje.
    let consulta = "(UID FLAGS INTERNALDATE BODY.PEEK[HEADER.FIELDS (FROM SUBJECT DATE)])";
    let mut flujo = sesion
        .fetch(&rango_secuencias, consulta)
        .await
        .map_err(|e| format!("No se pudieron pedir las cabeceras de los correos: {e}"))?;

    let mut correos = Vec::new();
    while let Some(fetch) = flujo
        .try_next()
        .await
        .map_err(|e| format!("Error al leer las cabeceras de los correos: {e}"))?
    {
        if let Some(resumen) = resumir_correo(&fetch) {
            correos.push(resumen);
        }
    }

    // Del más nuevo al más antiguo (UID mayor primero).
    correos.sort_by(|a, b| b.uid.cmp(&a.uid));

    let hay_mas = desplazamiento.saturating_add(limite) < total;
    Ok(PaginaCorreos {
        correos,
        total,
        hay_mas,
    })
}

// Comando Tauri: lista una página de correos de una carpeta (solo cabeceras,
// sin cuerpos ni adjuntos). La carpeta se abre en solo lectura (EXAMINE).
#[tauri::command]
pub async fn listar_correos(
    app: AppHandle,
    estado: State<'_, EstadoDb>,
    tokens: State<'_, EstadoTokens>,
    cuenta_id: i64,
    ruta_imap: String,
    desplazamiento: u32,
    limite: u32,
) -> Result<PaginaCorreos, String> {
    // 1. Cuenta de Gmail conectada.
    let cuenta = db::obtener_cuenta(&estado, cuenta_id)?;
    if cuenta.proveedor != "gmail" {
        return Err("Por ahora solo se admiten cuentas de Gmail.".to_string());
    }

    // 2. Access token válido (desde memoria o renovado).
    let access_token = google_auth::obtener_access_token(&app, &tokens, &cuenta).await?;

    // 3. Conexión TLS + XOAUTH2.
    let mut sesion = conectar_y_autenticar(&cuenta.email, &access_token).await?;

    // 4. EXAMINE + FETCH por rango de secuencia con BODY.PEEK.
    let resultado = obtener_pagina_correos(&mut sesion, &ruta_imap, desplazamiento, limite).await;

    // 5. LOGOUT siempre, aunque la consulta haya fallado.
    let _ = sesion.logout().await;

    resultado
}
