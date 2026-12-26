// Conexión IMAP a Gmail con OAuth2 (SASL XOAUTH2) sobre TLS.
// Todo es solo lectura: EXAMINE, STATUS y BODY.PEEK; nunca se marca como leído.
//
// Seguridad: el access token se recibe en memoria desde google_auth y se usa
// solo para autenticar la conexión. Nunca se registra ni se devuelve a Vue.

use async_imap::types::{Fetch, Flag, Name, NameAttribute};
use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use async_imap::Authenticator;
use futures_util::TryStreamExt;
use mail_parser::{MessageParser, PartKind};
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
// Tamaño máximo del mensaje completo que aceptamos descargar (25 MB).
const TAMANO_MAXIMO_CORREO: u32 = 25 * 1024 * 1024;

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
    pub asunto: String,
    pub fecha: String,
    pub texto_plano: Option<String>,
    pub html: Option<String>,
    pub adjuntos: Vec<AdjuntoInfo>,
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
