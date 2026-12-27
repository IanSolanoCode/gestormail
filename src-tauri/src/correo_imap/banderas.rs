// Cambio de banderas de un correo (solo \Seen y \Flagged, con lista blanca).

use futures_util::TryStreamExt;
use tauri::{AppHandle, State};
use tokio::net::TcpStream;
use tokio_rustls::client::TlsStream;

use crate::db::{self, EstadoDb};
use crate::google_auth::{self, EstadoTokens};

use super::conexion::conectar_y_autenticar;

// Lista blanca estricta de banderas que se pueden modificar. No se acepta
// ninguna cadena de bandera desde el frontend: solo estas dos variantes.
enum BanderaPermitida {
    Leido,
    Favorito,
}

impl BanderaPermitida {
    fn nombre_imap(&self) -> &'static str {
        match self {
            BanderaPermitida::Leido => "\\Seen",
            BanderaPermitida::Favorito => "\\Flagged",
        }
    }
}

// Únicos comandos que abren la carpeta con SELECT (lectura/escritura) para
// modificar \Seen o \Flagged con UID STORE +/-FLAGS.SILENT. Nunca borra, mueve,
// copia ni hace EXPUNGE. Devuelve un error claro si Gmail rechaza el cambio.
async fn aplicar_cambio_bandera(
    sesion: &mut async_imap::Session<TlsStream<TcpStream>>,
    ruta_imap: &str,
    uid: u32,
    bandera: BanderaPermitida,
    activar: bool,
) -> Result<(), String> {
    // SELECT abre la carpeta en lectura/escritura (a diferencia de EXAMINE).
    match sesion.select(ruta_imap).await {
        Ok(_) => {}
        Err(async_imap::error::Error::No(_)) => {
            return Err("Gmail no permitió el cambio.".to_string())
        }
        Err(_) => {
            return Err("No se pudo abrir la carpeta para actualizar el correo.".to_string())
        }
    }

    // Solo +FLAGS.SILENT o -FLAGS.SILENT sobre la bandera de la lista blanca.
    let operacion = if activar {
        "+FLAGS.SILENT"
    } else {
        "-FLAGS.SILENT"
    };
    let consulta = format!("{operacion} ({})", bandera.nombre_imap());

    let flujo = match sesion.uid_store(uid.to_string(), consulta).await {
        Ok(flujo) => flujo,
        Err(async_imap::error::Error::No(_)) => {
            return Err("Gmail no permitió el cambio.".to_string())
        }
        Err(_) => return Err("No se pudo actualizar el correo en Gmail.".to_string()),
    };

    // Consumir el flujo hasta el final comprueba que el servidor respondió OK.
    match flujo.try_collect::<Vec<_>>().await {
        Ok(_) => Ok(()),
        Err(async_imap::error::Error::No(_)) => {
            Err("Gmail no permitió el cambio.".to_string())
        }
        Err(_) => Err("No se pudo actualizar el correo en Gmail.".to_string()),
    }
}

// Comando Tauri: marca o desmarca un correo como leído (bandera \Seen).
#[tauri::command]
pub async fn marcar_leido(
    app: AppHandle,
    estado: State<'_, EstadoDb>,
    tokens: State<'_, EstadoTokens>,
    cuenta_id: i64,
    ruta_imap: String,
    uid: u32,
    leido: bool,
) -> Result<(), String> {
    let cuenta = db::obtener_cuenta(&estado, cuenta_id)?;
    if cuenta.proveedor != "gmail" {
        return Err("Por ahora solo se admiten cuentas de Gmail.".to_string());
    }

    let access_token = google_auth::obtener_access_token(&app, &tokens, &cuenta).await?;
    let mut sesion = conectar_y_autenticar(&cuenta.email, &access_token).await?;

    let resultado = aplicar_cambio_bandera(
        &mut sesion,
        &ruta_imap,
        uid,
        BanderaPermitida::Leido,
        leido,
    )
    .await;

    // LOGOUT siempre, aunque el cambio haya fallado.
    let _ = sesion.logout().await;

    resultado
}

// Comando Tauri: marca o desmarca un correo como destacado (bandera \Flagged).
#[tauri::command]
pub async fn marcar_favorito(
    app: AppHandle,
    estado: State<'_, EstadoDb>,
    tokens: State<'_, EstadoTokens>,
    cuenta_id: i64,
    ruta_imap: String,
    uid: u32,
    favorito: bool,
) -> Result<(), String> {
    let cuenta = db::obtener_cuenta(&estado, cuenta_id)?;
    if cuenta.proveedor != "gmail" {
        return Err("Por ahora solo se admiten cuentas de Gmail.".to_string());
    }

    let access_token = google_auth::obtener_access_token(&app, &tokens, &cuenta).await?;
    let mut sesion = conectar_y_autenticar(&cuenta.email, &access_token).await?;

    let resultado = aplicar_cambio_bandera(
        &mut sesion,
        &ruta_imap,
        uid,
        BanderaPermitida::Favorito,
        favorito,
    )
    .await;

    // LOGOUT siempre, aunque el cambio haya fallado.
    let _ = sesion.logout().await;

    resultado
}
