// Conexión IMAP a Gmail con OAuth2 (SASL XOAUTH2) sobre TLS.
// Por ahora solo se listan las carpetas; todavía no se descargan correos.
//
// Seguridad: el access token se recibe en memoria desde google_auth y se usa
// solo para autenticar la conexión. Nunca se registra ni se devuelve a Vue.

use async_imap::types::{Name, NameAttribute};
use async_imap::Authenticator;
use futures_util::TryStreamExt;
use serde::Serialize;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, State};
use tokio::net::TcpStream;
use tokio_rustls::client::TlsStream;
use tokio_rustls::rustls::crypto::ring;
use tokio_rustls::rustls::pki_types::ServerName;
use tokio_rustls::rustls::{ClientConfig, RootCertStore};
use tokio_rustls::TlsConnector;

use crate::db::{self, EstadoDb};
use crate::google_auth::{self, EstadoTokens};

const SERVIDOR_IMAP: &str = "imap.gmail.com";
const PUERTO_IMAP: u16 = 993;

// Carpeta devuelta al frontend. ruta_imap viaja como "rutaImap" (camelCase).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Carpeta {
    pub nombre: String,
    pub ruta_imap: String,
    pub tipo: String,
}

// Autenticador SASL XOAUTH2 según la documentación de Gmail:
// cadena inicial "user=<correo>\x01auth=Bearer <access_token>\x01\x01".
// El primer desafío del servidor envía esas credenciales; si Google responde
// con un desafío de error, se contesta vacío como exige el protocolo.
struct AutenticadorXoauth2<'a> {
    usuario: &'a str,
    access_token: &'a str,
    enviado: bool,
}

impl<'a> Authenticator for AutenticadorXoauth2<'a> {
    type Response = Vec<u8>;

    fn process(&mut self, _desafio: &[u8]) -> Self::Response {
        if self.enviado {
            return Vec::new();
        }
        self.enviado = true;
        format!(
            "user={}\x01auth=Bearer {}\x01\x01",
            self.usuario, self.access_token
        )
        .into_bytes()
    }
}

// Abre una conexión TLS verificada contra imap.gmail.com:993 y se autentica
// con XOAUTH2 usando el correo de la cuenta y el access token en memoria.
async fn conectar_y_autenticar(
    usuario: &str,
    access_token: &str,
) -> Result<async_imap::Session<TlsStream<TcpStream>>, String> {
    // 1. Cargamos los certificados raíz del almacén del sistema para verificar
    // el certificado del servidor (validación TLS normal, sin desactivar nada).
    let mut raices = RootCertStore::empty();
    let cargados = rustls_native_certs::load_native_certs();
    for certificado in cargados.certs {
        let _ = raices.add(certificado);
    }
    if raices.is_empty() {
        return Err(
            "No se pudieron cargar los certificados raíz del sistema para conectar con Gmail."
                .to_string(),
        );
    }

    // 2. Configuración TLS de rustls (proveedor ring) y conexión TCP con
    // tiempo máximo de espera. La verificación de certificados queda activa.
    // El proveedor ring solo está marcado como deprecado por no incluir
    // algoritmos post-cuánticos; sigue siendo un proveedor TLS válido.
    #[allow(deprecated)]
    let config = ClientConfig::builder_with_provider(Arc::new(ring::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(|e| format!("No se pudo configurar TLS: {e}"))?
        .with_root_certificates(raices)
        .with_no_client_auth();
    let conector = TlsConnector::from(Arc::new(config));

    let tcp = tokio::time::timeout(
        Duration::from_secs(30),
        TcpStream::connect((SERVIDOR_IMAP, PUERTO_IMAP)),
    )
    .await
    .map_err(|_| "Se agotó el tiempo de espera al conectar con Gmail.".to_string())?
    .map_err(|e| format!("No se pudo conectar con Gmail ({SERVIDOR_IMAP}:{PUERTO_IMAP}): {e}"))?;

    let nombre_servidor = ServerName::try_from(SERVIDOR_IMAP)
        .map_err(|_| "Nombre de servidor IMAP inválido.".to_string())?;

    let flujo_tls = conector
        .connect(nombre_servidor, tcp)
        .await
        .map_err(|e| format!("Error en la conexión TLS con Gmail: {e}"))?;

    // 3. Cliente IMAP: primero leemos el saludo del servidor.
    let mut cliente = async_imap::Client::new(flujo_tls);
    let saludo = cliente
        .read_response()
        .await
        .map_err(|e| format!("Error al recibir el saludo de Gmail: {e}"))?;
    if saludo.is_none() {
        return Err("Gmail cerró la conexión antes de saludar.".to_string());
    }

    // 4. AUTHENTICATE XOAUTH2. Si falla, no incluimos el error interno para
    // no filtrar detalles del desafío ni credenciales.
    let autenticador = AutenticadorXoauth2 {
        usuario,
        access_token,
        enviado: false,
    };
    cliente
        .authenticate("XOAUTH2", autenticador)
        .await
        .map_err(|_| {
            "No se pudo autenticar con Gmail mediante XOAUTH2. Comprueba que la cuenta siga conectada."
                .to_string()
        })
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
        let tipo = tipo_de_carpeta(&ruta, atributos).to_string();
        carpetas.push(Carpeta {
            nombre: ruta.clone(),
            ruta_imap: ruta,
            tipo,
        });
    }

    carpetas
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
