// Contactos: alta y listado en SQLite.
use rusqlite::params;
use serde::Serialize;
use tauri::State;

use super::conexion::EstadoDb;

// Struct que se devuelve al frontend; necesita Serialize para convertirse a JSON.
#[derive(Serialize)]
pub struct Contacto {
    pub id: i64,
    pub nombre: String,
    pub email: String,
}

// Comando para insertar un contacto. Devuelve el contacto creado o un error
// en texto si el email ya existe o falla la base de datos.
#[tauri::command]
pub fn agregar_contacto(
    estado: State<'_, EstadoDb>,
    nombre: String,
    email: String,
) -> Result<Contacto, String> {
    // Bloqueamos el Mutex mientras usamos la conexión.
    let conexion = estado
        .0
        .lock()
        .map_err(|_| "No se pudo acceder a la base de datos".to_string())?;

    let resultado = conexion.execute(
        "INSERT INTO contactos (nombre, email) VALUES (?1, ?2)",
        params![&nombre, &email],
    );

    match resultado {
        Ok(_) => Ok(Contacto {
            id: conexion.last_insert_rowid(),
            nombre,
            email,
        }),
        // La restricción UNIQUE de email provoca este error si ya existe.
        Err(rusqlite::Error::SqliteFailure(err, _))
            if err.code == rusqlite::ErrorCode::ConstraintViolation =>
        {
            Err(format!("Ya existe un contacto con el email '{email}'"))
        }
        Err(e) => Err(format!("Error al guardar el contacto: {e}")),
    }
}

// Comando para obtener todos los contactos guardados.
#[tauri::command]
pub fn listar_contactos(estado: State<'_, EstadoDb>) -> Result<Vec<Contacto>, String> {
    let conexion = estado
        .0
        .lock()
        .map_err(|_| "No se pudo acceder a la base de datos".to_string())?;

    let mut sentencia = conexion
        .prepare("SELECT id, nombre, email FROM contactos ORDER BY id")
        .map_err(|e| format!("Error al preparar la consulta: {e}"))?;

    let filas = sentencia
        .query_map([], |fila| {
            Ok(Contacto {
                id: fila.get(0)?,
                nombre: fila.get(1)?,
                email: fila.get(2)?,
            })
        })
        .map_err(|e| format!("Error al consultar los contactos: {e}"))?;

    let mut contactos = Vec::new();
    for fila in filas {
        contactos.push(fila.map_err(|e| format!("Error al leer un contacto: {e}"))?);
    }

    Ok(contactos)
}
