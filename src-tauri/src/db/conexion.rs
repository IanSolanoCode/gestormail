// Conexión compartida, estado de Tauri e inicialización de SQLite.
use rusqlite::Connection;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

// Estado de Tauri: envuelve la conexión en un Mutex para poder compartirla
// entre comandos y acceder a ella de forma segura desde distintos hilos.
pub struct EstadoDb(pub Mutex<Connection>);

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
// la base de datos, crea las tablas y guarda la conexión como estado.
pub fn inicializar(app: &AppHandle) -> Result<(), String> {
    let ruta = ruta_base_datos(app)?;

    if let Some(dir) = ruta.parent() {
        fs::create_dir_all(dir)
            .map_err(|e| format!("No se pudo crear la carpeta de datos: {e}"))?;
    }

    let conexion =
        Connection::open(&ruta).map_err(|e| format!("No se pudo abrir la base de datos: {e}"))?;

    // SQLite trae las claves foráneas desactivadas por defecto y el ajuste
    // es por conexión, así que lo activamos nada más abrirla.
    conexion
        .execute_batch("PRAGMA foreign_keys = ON;")
        .map_err(|e| format!("No se pudo activar foreign_keys: {e}"))?;

    // Creamos las tablas solo si no existen todavía.
    conexion
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS contactos (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                nombre TEXT NOT NULL,
                email TEXT NOT NULL UNIQUE
            );

            CREATE TABLE IF NOT EXISTS grupos (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                nombre TEXT NOT NULL UNIQUE
            );

            -- Tabla intermedia: relaciona grupos y contactos (muchos a muchos).
            CREATE TABLE IF NOT EXISTS grupo_contactos (
                grupo_id INTEGER NOT NULL,
                contacto_id INTEGER NOT NULL,
                FOREIGN KEY (grupo_id) REFERENCES grupos(id) ON DELETE CASCADE,
                FOREIGN KEY (contacto_id) REFERENCES contactos(id) ON DELETE CASCADE,
                PRIMARY KEY (grupo_id, contacto_id)
            );

            CREATE TABLE IF NOT EXISTS plantillas (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                nombre TEXT NOT NULL UNIQUE,
                asunto TEXT NOT NULL,
                cuerpo TEXT NOT NULL
            );

            -- Cuentas conectadas. Los tokens no se guardan aquí.
            CREATE TABLE IF NOT EXISTS cuentas (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                email TEXT NOT NULL UNIQUE,
                proveedor TEXT NOT NULL
            );

            -- Ajustes de la aplicación (clave/valor), con claves permitidas en código.
            CREATE TABLE IF NOT EXISTS ajustes (
                clave TEXT PRIMARY KEY,
                valor TEXT NOT NULL
            );",
        )
        .map_err(|e| format!("No se pudieron crear las tablas: {e}"))?;

    app.manage(EstadoDb(Mutex::new(conexion)));
    Ok(())
}
