// Plantillas de correo guardadas en SQLite.
use rusqlite::params;
use serde::Serialize;
use tauri::State;

use super::conexion::EstadoDb;

// Plantilla de correo. Los marcadores {{campo}} se guardan como texto plano
// dentro de asunto y cuerpo; el frontend se encarga de sustituirlos.
#[derive(Serialize)]
pub struct Plantilla {
    pub id: i64,
    pub nombre: String,
    pub asunto: String,
    pub cuerpo: String,
}

// Crea una plantilla nueva. El nombre es UNIQUE, así que avisamos si ya existe.
#[tauri::command]
pub fn crear_plantilla(
    estado: State<'_, EstadoDb>,
    nombre: String,
    asunto: String,
    cuerpo: String,
) -> Result<Plantilla, String> {
    let conexion = estado
        .0
        .lock()
        .map_err(|_| "No se pudo acceder a la base de datos".to_string())?;

    let resultado = conexion.execute(
        "INSERT INTO plantillas (nombre, asunto, cuerpo) VALUES (?1, ?2, ?3)",
        params![&nombre, &asunto, &cuerpo],
    );

    match resultado {
        Ok(_) => Ok(Plantilla {
            id: conexion.last_insert_rowid(),
            nombre,
            asunto,
            cuerpo,
        }),
        Err(rusqlite::Error::SqliteFailure(err, _))
            if err.code == rusqlite::ErrorCode::ConstraintViolation =>
        {
            Err(format!("Ya existe una plantilla con el nombre '{nombre}'"))
        }
        Err(e) => Err(format!("Error al crear la plantilla: {e}")),
    }
}

// Lista todas las plantillas ordenadas por nombre.
#[tauri::command]
pub fn listar_plantillas(estado: State<'_, EstadoDb>) -> Result<Vec<Plantilla>, String> {
    let conexion = estado
        .0
        .lock()
        .map_err(|_| "No se pudo acceder a la base de datos".to_string())?;

    let mut sentencia = conexion
        .prepare("SELECT id, nombre, asunto, cuerpo FROM plantillas ORDER BY nombre")
        .map_err(|e| format!("Error al preparar la consulta: {e}"))?;

    let filas = sentencia
        .query_map([], |fila| {
            Ok(Plantilla {
                id: fila.get(0)?,
                nombre: fila.get(1)?,
                asunto: fila.get(2)?,
                cuerpo: fila.get(3)?,
            })
        })
        .map_err(|e| format!("Error al consultar las plantillas: {e}"))?;

    let mut plantillas = Vec::new();
    for fila in filas {
        plantillas.push(fila.map_err(|e| format!("Error al leer una plantilla: {e}"))?);
    }

    Ok(plantillas)
}

// Actualiza una plantilla existente. Avisa si el id no existe o si el nombre
// ya lo usa otra plantilla.
#[tauri::command]
pub fn actualizar_plantilla(
    estado: State<'_, EstadoDb>,
    id: i64,
    nombre: String,
    asunto: String,
    cuerpo: String,
) -> Result<Plantilla, String> {
    let conexion = estado
        .0
        .lock()
        .map_err(|_| "No se pudo acceder a la base de datos".to_string())?;

    let resultado = conexion.execute(
        "UPDATE plantillas SET nombre = ?1, asunto = ?2, cuerpo = ?3 WHERE id = ?4",
        params![&nombre, &asunto, &cuerpo, id],
    );

    match resultado {
        // execute devuelve el número de filas afectadas: 0 significa que
        // ningún registro tiene ese id.
        Ok(0) => Err(format!("No existe una plantilla con el id {id}")),
        Ok(_) => Ok(Plantilla {
            id,
            nombre,
            asunto,
            cuerpo,
        }),
        // El UNIQUE de nombre salta si otra plantilla ya tiene ese nombre.
        Err(rusqlite::Error::SqliteFailure(err, _))
            if err.code == rusqlite::ErrorCode::ConstraintViolation =>
        {
            Err(format!("Ya existe una plantilla con el nombre '{nombre}'"))
        }
        Err(e) => Err(format!("Error al actualizar la plantilla: {e}")),
    }
}

// Elimina una plantilla por id. Avisa si el id no existe.
#[tauri::command]
pub fn eliminar_plantilla(estado: State<'_, EstadoDb>, id: i64) -> Result<(), String> {
    let conexion = estado
        .0
        .lock()
        .map_err(|_| "No se pudo acceder a la base de datos".to_string())?;

    let resultado = conexion.execute("DELETE FROM plantillas WHERE id = ?1", params![id]);

    match resultado {
        Ok(0) => Err(format!("No existe una plantilla con el id {id}")),
        Ok(_) => Ok(()),
        Err(e) => Err(format!("Error al eliminar la plantilla: {e}")),
    }
}
