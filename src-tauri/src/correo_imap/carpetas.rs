// Listado de carpetas reales de Gmail y contadores por carpeta (STATUS).

use async_imap::types::{Name, NameAttribute};
use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use futures_util::TryStreamExt;
use serde::Serialize;
use tauri::{AppHandle, State};
use tokio::net::TcpStream;
use tokio_rustls::client::TlsStream;

use crate::db::{self, EstadoDb};
use crate::google_auth::{self, EstadoTokens};

use super::conexion::conectar_y_autenticar;

// Carpeta devuelta al frontend. ruta_imap es el nombre IMAP original (se usa
// en todos los comandos); nombre_visible es el nombre decodificado para mostrar.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Carpeta {
    pub nombre: String,
    pub nombre_visible: String,
    pub ruta_imap: String,
    pub tipo: String,
}

// Contadores de una carpeta obtenidos con STATUS (no marca nada como leído).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EstadoCarpeta {
    pub ruta_imap: String,
    pub total: u32,
    pub no_leidos: u32,
}

// Deduce el tipo de carpeta a partir de sus atributos especiales de IMAP,
// no de su nombre (salvo INBOX, que es especial por RFC).
fn tipo_de_carpeta(nombre: &str, atributos: &[NameAttribute<'_>]) -> &'static str {
    for atributo in atributos {
        match atributo {
            NameAttribute::Sent => return "sent",
            NameAttribute::Drafts => return "drafts",
            NameAttribute::Trash => return "trash",
            NameAttribute::Junk => return "junk",
            NameAttribute::Flagged => return "flagged",
            NameAttribute::All => return "all",
            // Atributos de extensión que imap-proto no conoce (Gmail usa
            // \Important y puede usar \Inbox).
            NameAttribute::Extension(extension) => {
                let ext = extension.as_ref();
                if ext.eq_ignore_ascii_case("\\Important") {
                    return "important";
                }
                if ext.eq_ignore_ascii_case("\\Inbox") {
                    return "inbox";
                }
            }
            _ => {}
        }
    }

    if nombre.eq_ignore_ascii_case("INBOX") {
        "inbox"
    } else {
        "etiqueta"
    }
}

// Decodifica el UTF-7 modificado de IMAP (RFC 3501) solo para mostrar nombres:
// los caracteres normales quedan igual, "&-" es un '&' literal y "&...-" es
// Base64 modificado (',' en vez de '/' y sin '=') con texto UTF-16BE.
fn decodificar_utf7_modificado(nombre: &str) -> String {
    let mut resultado = String::with_capacity(nombre.len());
    let mut resto = nombre;

    while let Some(pos) = resto.find('&') {
        resultado.push_str(&resto[..pos]);
        let despues = &resto[pos + 1..];

        // Si no hay '-' de cierre, devolvemos el nombre original sin tocar.
        let Some(fin) = despues.find('-') else {
            return nombre.to_string();
        };

        let codificado = &despues[..fin];
        if codificado.is_empty() {
            // "&-" representa un '&' literal.
            resultado.push('&');
        } else {
            let mut b64 = codificado.replace(',', "/");
            while b64.len() % 4 != 0 {
                b64.push('=');
            }
            let Ok(bytes) = STANDARD.decode(b64.as_bytes()) else {
                return nombre.to_string();
            };
            if bytes.len() % 2 != 0 {
                return nombre.to_string();
            }
            let unidades: Vec<u16> = bytes
                .chunks_exact(2)
                .map(|par| u16::from_be_bytes([par[0], par[1]]))
                .collect();
            resultado.push_str(&String::from_utf16_lossy(&unidades));
        }

        resto = &despues[fin + 1..];
    }

    resultado.push_str(resto);
    resultado
}

// Convierte los nombres IMAP en carpetas, ignorando las que tienen \Noselect.
fn construir_carpetas(nombres: Vec<Name>) -> Vec<Carpeta> {
    let mut carpetas = Vec::new();

    for nombre in nombres {
        let atributos = nombre.attributes();
        if atributos
            .iter()
            .any(|a| matches!(a, NameAttribute::NoSelect))
        {
            continue;
        }

        let ruta = nombre.name().to_string();
        let nombre_visible = decodificar_utf7_modificado(&ruta);
        let tipo = tipo_de_carpeta(&ruta, atributos).to_string();
        carpetas.push(Carpeta {
            nombre: ruta.clone(),
            nombre_visible,
            ruta_imap: ruta,
            tipo,
        });
    }

    carpetas
}

// Pide con STATUS (MESSAGES UNSEEN) los contadores de varias rutas usando la
// misma conexión ya autenticada. STATUS no abre la carpeta ni cambia banderas.
// Si una carpeta falla, se omite sin abortar las demás.
async fn obtener_estados_carpetas(
    sesion: &mut async_imap::Session<TlsStream<TcpStream>>,
    rutas: &[String],
) -> Vec<EstadoCarpeta> {
    let mut estados = Vec::new();

    for ruta in rutas {
        if let Ok(buzon) = sesion.status(ruta.as_str(), "(MESSAGES UNSEEN)").await {
            estados.push(EstadoCarpeta {
                ruta_imap: ruta.clone(),
                total: buzon.exists,
                no_leidos: buzon.unseen.unwrap_or(0),
            });
        }
    }

    estados
}

// Comando Tauri: lista las carpetas reales de una cuenta de Gmail conectada.
#[tauri::command]
pub async fn listar_carpetas(
    app: AppHandle,
    estado: State<'_, EstadoDb>,
    tokens: State<'_, EstadoTokens>,
    cuenta_id: i64,
) -> Result<Vec<Carpeta>, String> {
    // 1. Buscamos la cuenta en SQLite y comprobamos que sea de Gmail.
    let cuenta = db::obtener_cuenta(&estado, cuenta_id)?;
    if cuenta.proveedor != "gmail" {
        return Err("Por ahora solo se admiten cuentas de Gmail.".to_string());
    }

    // 2. Obtenemos un access token válido (desde memoria o renovado).
    let access_token = google_auth::obtener_access_token(&app, &tokens, &cuenta).await?;

    // 3. Conectamos por TLS y autenticamos con XOAUTH2.
    let mut sesion = conectar_y_autenticar(&cuenta.email, &access_token).await?;

    // 4. Listamos todas las carpetas. El resultado se guarda antes del LOGOUT
    // para que el préstamo de la sesión termine.
    let resultado: Result<Vec<Carpeta>, String> = async {
        let nombres: Vec<Name> = sesion
            .list(None, Some("*"))
            .await
            .map_err(|e| format!("No se pudieron listar las carpetas de Gmail: {e}"))?
            .try_collect()
            .await
            .map_err(|e| format!("Error al leer la lista de carpetas de Gmail: {e}"))?;

        Ok(construir_carpetas(nombres))
    }
    .await;

    // 5. Cerramos la sesión IMAP correctamente aunque la lista haya fallado.
    let _ = sesion.logout().await;

    resultado
}

// Comando Tauri: contadores (total y no leídos) de varias carpetas usando UNA
// sola conexión y STATUS (MESSAGES UNSEEN). No marca nada como leído.
#[tauri::command]
pub async fn estado_carpetas(
    app: AppHandle,
    estado: State<'_, EstadoDb>,
    tokens: State<'_, EstadoTokens>,
    cuenta_id: i64,
    rutas: Vec<String>,
) -> Result<Vec<EstadoCarpeta>, String> {
    let cuenta = db::obtener_cuenta(&estado, cuenta_id)?;
    if cuenta.proveedor != "gmail" {
        return Err("Por ahora solo se admiten cuentas de Gmail.".to_string());
    }

    let access_token = google_auth::obtener_access_token(&app, &tokens, &cuenta).await?;
    let mut sesion = conectar_y_autenticar(&cuenta.email, &access_token).await?;

    let resultado = obtener_estados_carpetas(&mut sesion, &rutas).await;

    // LOGOUT siempre al terminar.
    let _ = sesion.logout().await;

    Ok(resultado)
}
