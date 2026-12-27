// Conexión IMAP a Gmail con OAuth2 (SASL XOAUTH2) sobre TLS.
//
// Seguridad: el access token se recibe en memoria desde google_auth y se usa
// solo para autenticar la conexión. Nunca se registra ni se devuelve a Vue.

use async_imap::Authenticator;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpStream;
use tokio_rustls::client::TlsStream;
use tokio_rustls::rustls::crypto::ring;
use tokio_rustls::rustls::pki_types::ServerName;
use tokio_rustls::rustls::{ClientConfig, RootCertStore};
use tokio_rustls::TlsConnector;

const SERVIDOR_IMAP: &str = "imap.gmail.com";
const PUERTO_IMAP: u16 = 993;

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
pub(super) async fn conectar_y_autenticar(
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
