// Cuentas conectadas: persistencia en SQLite y borrado seguro.
use rusqlite::{OptionalExtension, params};
use serde::Serialize;
use tauri::State;

use super::conexion::EstadoDb;

// Cuenta conectada. Solo guarda datos de identificación; los tokens viven
// en el almacén de credenciales del sistema, nunca en SQLite.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Cuenta {
    pub id: i64,
    pub email: String,
    pub proveedor: String,
}

// Guarda o actualiza una cuenta de Gmail. Si el correo ya existe, actualiza
// el proveedor y devuelve la misma fila (no duplica).
pub fn guardar_cuenta_gmail(estado: &EstadoDb, email: &str) -> Result<Cuenta, String> {
    let conexion = estado
        .0
        .lock()
        .map_err(|_| "No se pudo acceder a la base de datos".to_string())?;

    conexion
        .execute(
            "INSERT INTO cuentas (email, proveedor) VALUES (?1, 'gmail')
             ON CONFLICT(email) DO UPDATE SET proveedor = excluded.proveedor",
            params![email],
        )
        .map_err(|e| format!("Error al guardar la cuenta: {e}"))?;

    conexion
        .query_row(
            "SELECT id, email, proveedor FROM cuentas WHERE email = ?1",
            params![email],
            |fila| {
                Ok(Cuenta {
                    id: fila.get(0)?,
                    email: fila.get(1)?,
                    proveedor: fila.get(2)?,
                })
            },
        )
        .map_err(|e| format!("Error al leer la cuenta guardada: {e}"))
}

// Busca una cuenta por id. Uso interno de otros comandos (no es comando Tauri).
pub fn obtener_cuenta(estado: &EstadoDb, id: i64) -> Result<Cuenta, String> {
    let conexion = estado
        .0
        .lock()
        .map_err(|_| "No se pudo acceder a la base de datos".to_string())?;

    conexion
        .query_row(
            "SELECT id, email, proveedor FROM cuentas WHERE id = ?1",
            params![id],
            |fila| {
                Ok(Cuenta {
                    id: fila.get(0)?,
                    email: fila.get(1)?,
                    proveedor: fila.get(2)?,
                })
            },
        )
        .optional()
        .map_err(|e| format!("Error al consultar la cuenta: {e}"))?
        .ok_or_else(|| format!("No existe una cuenta con el id {id}"))
}

// Lista las cuentas conectadas guardadas en SQLite.
#[tauri::command]
pub fn listar_cuentas(estado: State<'_, EstadoDb>) -> Result<Vec<Cuenta>, String> {
    let conexion = estado
        .0
        .lock()
        .map_err(|_| "No se pudo acceder a la base de datos".to_string())?;

    let mut sentencia = conexion
        .prepare("SELECT id, email, proveedor FROM cuentas ORDER BY id")
        .map_err(|e| format!("Error al preparar la consulta: {e}"))?;

    let filas = sentencia
        .query_map([], |fila| {
            Ok(Cuenta {
                id: fila.get(0)?,
                email: fila.get(1)?,
                proveedor: fila.get(2)?,
            })
        })
        .map_err(|e| format!("Error al consultar las cuentas: {e}"))?;

    let mut cuentas = Vec::new();
    for fila in filas {
        cuentas.push(fila.map_err(|e| format!("Error al leer una cuenta: {e}"))?);
    }

    Ok(cuentas)
}

// Elimina una cuenta de SQLite y también su refresh token del almacén del sistema
// y el access token que pudiera quedar en memoria.
#[tauri::command]
pub fn eliminar_cuenta(
    estado: State<'_, EstadoDb>,
    tokens: State<'_, crate::google_auth::EstadoTokens>,
    id: i64,
) -> Result<(), String> {
    // Primero buscamos el correo para saber qué credencial borrar.
    let email = {
        let conexion = estado
            .0
            .lock()
            .map_err(|_| "No se pudo acceder a la base de datos".to_string())?;

        conexion
            .query_row(
                "SELECT email FROM cuentas WHERE id = ?1",
                params![id],
                |fila| fila.get::<_, String>(0),
            )
            .optional()
            .map_err(|e| format!("Error al consultar la cuenta: {e}"))?
            .ok_or_else(|| format!("No existe una cuenta con el id {id}"))?
    };

    // Borramos el refresh token del almacén de credenciales y el access token
    // que pudiera seguir en memoria.
    crate::google_auth::eliminar_refresh_token(&email)?;
    crate::google_auth::olvidar_token_en_memoria(&tokens, &email);

    // Y por último la fila de SQLite.
    let conexion = estado
        .0
        .lock()
        .map_err(|_| "No se pudo acceder a la base de datos".to_string())?;

    conexion
        .execute("DELETE FROM cuentas WHERE id = ?1", params![id])
        .map_err(|e| format!("Error al eliminar la cuenta: {e}"))?;

    Ok(())
}
