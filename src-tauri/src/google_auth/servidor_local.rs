// Servidor local temporal en 127.0.0.1 para recibir el callback de OAuth.

use std::collections::HashMap;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use url::Url;

const ESPERA_MAXIMA: Duration = Duration::from_secs(120);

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
pub(super) async fn esperar_codigo(
    listener: TcpListener,
    state_esperado: &str,
) -> Result<String, String> {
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
