// Módulo de base de datos local (SQLite) para Gestormail.
use rusqlite::{Connection, OptionalExtension, params};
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

// Grupo de contactos. rename_all = "camelCase" hace que total_contactos
// llegue a Vue como totalContactos.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Grupo {
    pub id: i64,
    pub nombre: String,
    pub total_contactos: u32,
}

// Plantilla de correo. Los marcadores {{campo}} se guardan como texto plano
// dentro de asunto y cuerpo; el frontend se encarga de sustituirlos.
#[derive(Serialize)]
pub struct Plantilla {
    pub id: i64,
    pub nombre: String,
    pub asunto: String,
    pub cuerpo: String,
}

// Cuenta conectada. Solo guarda datos de identificación; los tokens viven
// en el almacén de credenciales del sistema, nunca en SQLite.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Cuenta {
    pub id: i64,
    pub email: String,
    pub proveedor: String,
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

// Crea un grupo nuevo. El nombre es UNIQUE, así que avisamos si ya existe.
#[tauri::command]
pub fn crear_grupo(estado: State<'_, EstadoDb>, nombre: String) -> Result<Grupo, String> {
    let conexion = estado
        .0
        .lock()
        .map_err(|_| "No se pudo acceder a la base de datos".to_string())?;

    let resultado = conexion.execute("INSERT INTO grupos (nombre) VALUES (?1)", params![&nombre]);

    match resultado {
        Ok(_) => Ok(Grupo {
            id: conexion.last_insert_rowid(),
            nombre,
            total_contactos: 0,
        }),
        Err(rusqlite::Error::SqliteFailure(err, _))
            if err.code == rusqlite::ErrorCode::ConstraintViolation =>
        {
            Err(format!("Ya existe un grupo con el nombre '{nombre}'"))
        }
        Err(e) => Err(format!("Error al crear el grupo: {e}")),
    }
}

// Lista todos los grupos con su total de contactos.
// LEFT JOIN incluye grupos sin contactos (COUNT devuelve 0).
#[tauri::command]
pub fn listar_grupos(estado: State<'_, EstadoDb>) -> Result<Vec<Grupo>, String> {
    let conexion = estado
        .0
        .lock()
        .map_err(|_| "No se pudo acceder a la base de datos".to_string())?;

    let mut sentencia = conexion
        .prepare(
            "SELECT g.id, g.nombre, COUNT(gc.contacto_id)
             FROM grupos g
             LEFT JOIN grupo_contactos gc ON gc.grupo_id = g.id
             GROUP BY g.id, g.nombre
             ORDER BY g.id",
        )
        .map_err(|e| format!("Error al preparar la consulta: {e}"))?;

    let filas = sentencia
        .query_map([], |fila| {
            let total: i64 = fila.get(2)?;
            Ok(Grupo {
                id: fila.get(0)?,
                nombre: fila.get(1)?,
                total_contactos: total as u32,
            })
        })
        .map_err(|e| format!("Error al consultar los grupos: {e}"))?;

    let mut grupos = Vec::new();
    for fila in filas {
        grupos.push(fila.map_err(|e| format!("Error al leer un grupo: {e}"))?);
    }

    Ok(grupos)
}

// Añade un contacto a un grupo. Si ya estaba en el grupo no da error.
#[tauri::command]
pub fn agregar_contacto_a_grupo(
    estado: State<'_, EstadoDb>,
    grupo_id: i64,
    contacto_id: i64,
) -> Result<(), String> {
    let conexion = estado
        .0
        .lock()
        .map_err(|_| "No se pudo acceder a la base de datos".to_string())?;

    // OR IGNORE evita el error de clave primaria duplicada si ya estaba.
    let resultado = conexion.execute(
        "INSERT OR IGNORE INTO grupo_contactos (grupo_id, contacto_id) VALUES (?1, ?2)",
        params![grupo_id, contacto_id],
    );

    match resultado {
        Ok(_) => Ok(()),
        // Si falla la clave foránea, el grupo o el contacto no existen.
        Err(rusqlite::Error::SqliteFailure(err, _))
            if err.code == rusqlite::ErrorCode::ConstraintViolation =>
        {
            Err("El grupo o el contacto no existe".to_string())
        }
        Err(e) => Err(format!("Error al agregar el contacto al grupo: {e}")),
    }
}

// Quita un contacto de un grupo. Si no estaba, no pasa nada.
#[tauri::command]
pub fn quitar_contacto_de_grupo(
    estado: State<'_, EstadoDb>,
    grupo_id: i64,
    contacto_id: i64,
) -> Result<(), String> {
    let conexion = estado
        .0
        .lock()
        .map_err(|_| "No se pudo acceder a la base de datos".to_string())?;

    conexion
        .execute(
            "DELETE FROM grupo_contactos WHERE grupo_id = ?1 AND contacto_id = ?2",
            params![grupo_id, contacto_id],
        )
        .map_err(|e| format!("Error al quitar el contacto del grupo: {e}"))?;

    Ok(())
}

// Devuelve los contactos que pertenecen a un grupo.
#[tauri::command]
pub fn contactos_de_grupo(
    estado: State<'_, EstadoDb>,
    grupo_id: i64,
) -> Result<Vec<Contacto>, String> {
    let conexion = estado
        .0
        .lock()
        .map_err(|_| "No se pudo acceder a la base de datos".to_string())?;

    let mut sentencia = conexion
        .prepare(
            "SELECT c.id, c.nombre, c.email
             FROM contactos c
             INNER JOIN grupo_contactos gc ON gc.contacto_id = c.id
             WHERE gc.grupo_id = ?1
             ORDER BY c.id",
        )
        .map_err(|e| format!("Error al preparar la consulta: {e}"))?;

    let filas = sentencia
        .query_map(params![grupo_id], |fila| {
            Ok(Contacto {
                id: fila.get(0)?,
                nombre: fila.get(1)?,
                email: fila.get(2)?,
            })
        })
        .map_err(|e| format!("Error al consultar los contactos del grupo: {e}"))?;

    let mut contactos = Vec::new();
    for fila in filas {
        contactos.push(fila.map_err(|e| format!("Error al leer un contacto: {e}"))?);
    }

    Ok(contactos)
}
