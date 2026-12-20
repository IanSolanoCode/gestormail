// Módulo de base de datos local (SQLite) para Gestormail.
use rusqlite::{params, Connection};
use serde::Serialize;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Manager, State};

// Estado de Tauri: envuelve la conexión en un Mutex para poder compartirla
// entre comandos y acceder a ella de forma segura desde distintos hilos.
pub struct EstadoDb(pub Mutex<Connection>);

// Struct que se devuelve al frontend; necesita Serialize para convertirse a JSON.
#[derive(Serialize)]
pub struct Contacto {
    pub id: i64,
    pub nombre: String,
    pub email: String,
}

// Devuelve la ruta del archivo gestormail.db dentro de la carpeta de datos
// de la aplicación (app_data_dir).
pub fn ruta_base_datos(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("No se pudo obtener la carpeta de datos de la app: {e}"))?;
    Ok(dir.join("gestormail.db"))
}

// Se llama al arrancar la app: crea la carpeta si hace falta, abre (o crea)
// la base de datos, crea la tabla contactos y guarda la conexión como estado.
pub fn inicializar(app: &AppHandle) -> Result<(), String> {
    let ruta = ruta_base_datos(app)?;

    if let Some(dir) = ruta.parent() {
        fs::create_dir_all(dir)
            .map_err(|e| format!("No se pudo crear la carpeta de datos: {e}"))?;
    }

    let conexion = Connection::open(&ruta)
        .map_err(|e| format!("No se pudo abrir la base de datos: {e}"))?;

    // Creamos la tabla solo si no existe todavía.
    conexion
        .execute(
            "CREATE TABLE IF NOT EXISTS contactos (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                nombre TEXT NOT NULL,
                email TEXT NOT NULL UNIQUE
            )",
            [],
        )
        .map_err(|e| format!("No se pudo crear la tabla contactos: {e}"))?;

    app.manage(EstadoDb(Mutex::new(conexion)));
    Ok(())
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
