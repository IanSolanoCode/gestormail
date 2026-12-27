// Ajustes de la aplicación con claves y valores permitidos.
use rusqlite::{OptionalExtension, params};
use tauri::State;

use super::conexion::EstadoDb;

// Lista fija de claves de ajuste permitidas y sus valores válidos.
// Se valida en Rust para que el frontend no pueda leer/escribir claves arbitrarias.
fn validar_clave_ajuste(clave: &str) -> Result<(), String> {
    match clave {
        "cargar_imagenes_remotas" | "marcar_leido_al_abrir" => Ok(()),
        otra => Err(format!(
            "Ajuste desconocido: '{otra}'. Las claves permitidas son: cargar_imagenes_remotas, marcar_leido_al_abrir."
        )),
    }
}

fn validar_valor_ajuste(clave: &str, valor: &str) -> Result<(), String> {
    match (clave, valor) {
        ("cargar_imagenes_remotas" | "marcar_leido_al_abrir", "true" | "false") => Ok(()),
        ("cargar_imagenes_remotas" | "marcar_leido_al_abrir", _) => Err(format!(
            "Valor no válido para '{clave}': usa 'true' o 'false'."
        )),
        _ => Err(format!("Ajuste desconocido: '{clave}'.")),
    }
}

// Lee un ajuste por clave. Devuelve Ok(None) si todavía no se ha guardado.
#[tauri::command]
pub fn obtener_ajuste(
    estado: State<'_, EstadoDb>,
    clave: String,
) -> Result<Option<String>, String> {
    validar_clave_ajuste(&clave)?;

    let conexion = estado
        .0
        .lock()
        .map_err(|_| "No se pudo acceder a la base de datos".to_string())?;

    conexion
        .query_row(
            "SELECT valor FROM ajustes WHERE clave = ?1",
            params![clave],
            |fila| fila.get::<_, String>(0),
        )
        .optional()
        .map_err(|e| format!("Error al leer el ajuste: {e}"))
}

// Guarda o actualiza un ajuste, validando clave y valor contra la lista fija.
#[tauri::command]
pub fn guardar_ajuste(
    estado: State<'_, EstadoDb>,
    clave: String,
    valor: String,
) -> Result<(), String> {
    validar_clave_ajuste(&clave)?;
    validar_valor_ajuste(&clave, &valor)?;

    let conexion = estado
        .0
        .lock()
        .map_err(|_| "No se pudo acceder a la base de datos".to_string())?;

    conexion
        .execute(
            "INSERT INTO ajustes (clave, valor) VALUES (?1, ?2)
             ON CONFLICT(clave) DO UPDATE SET valor = excluded.valor",
            params![clave, valor],
        )
        .map_err(|e| format!("Error al guardar el ajuste: {e}"))?;

    Ok(())
}
