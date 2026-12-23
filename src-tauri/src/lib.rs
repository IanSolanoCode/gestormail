// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
mod correo_imap;
mod db;
mod google_auth;

use correo_imap::listar_carpetas;
use db::{
    actualizar_plantilla, agregar_contacto, agregar_contacto_a_grupo, contactos_de_grupo,
    crear_grupo, crear_plantilla, eliminar_cuenta, eliminar_plantilla, listar_contactos,
    listar_cuentas, listar_grupos, listar_plantillas, quitar_contacto_de_grupo,
};
use google_auth::conectar_cuenta_gmail;
use serde::Serialize;

#[derive(Serialize)]
struct Correo {
    id: u32,
    remitente: String,
    asunto: String,
    leido: bool,
    cuerpo: String,
}

#[tauri::command]
fn correos_de_prueba() -> Vec<Correo> {
    vec![
        Correo {
            id: 1,
            remitente: String::from("ana.garcia@ejemplo.com"),
            asunto: String::from("Bienvenida a Gestormail"),
            leido: false,
            cuerpo: String::from(
                "Hola, te damos la bienvenida a Gestormail. Este es un correo de prueba para que veas cómo se muestra el cuerpo del mensaje en el visor.",
            ),
        },
        Correo {
            id: 2,
            remitente: String::from("soporte@ejemplo.com"),
            asunto: String::from("Tu pedido ha sido enviado"),
            leido: true,
            cuerpo: String::from(
                "Tu pedido ya está en camino. Recibirás una notificación cuando llegue a tu domicilio. Gracias por confiar en nosotros.",
            ),
        },
        Correo {
            id: 3,
            remitente: String::from("boletin@ejemplo.com"),
            asunto: String::from("Novedades de la semana"),
            leido: false,
            cuerpo: String::from(
                "Estas son las novedades de la semana: nuevos artículos, ofertas especiales y consejos para organizar mejor tu correo.",
            ),
        },
    ]
}

#[tauri::command]
fn greet(name: &str) -> String {
    format!(
        "¡Hola, {}! Bienvenido a Gestormail, saludo desde Rust.",
        name
    )
}

// Datos básicos de un archivo elegido como adjunto.
// rename_all = "camelCase" mantiene los nombres iguales en Rust y en Vue.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct InfoArchivo {
    nombre: String,
    ruta: String,
    tamano: u64,
}

// Devuelve nombre, ruta y tamaño en bytes de un archivo.
// Solo lee sus metadatos; todavía no abre ni lee el contenido.
#[tauri::command]
fn info_archivo(ruta: String) -> Result<InfoArchivo, String> {
    let metadata = std::fs::metadata(&ruta)
        .map_err(|e| format!("No se pudo leer el archivo '{ruta}': {e}"))?;

    if !metadata.is_file() {
        return Err(format!("La ruta '{ruta}' no es un archivo"));
    }

    let nombre = std::path::Path::new(&ruta)
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| format!("No se pudo obtener el nombre del archivo '{ruta}'"))?
        .to_string();

    Ok(InfoArchivo {
        nombre,
        ruta,
        tamano: metadata.len(),
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        // Al arrancar, abrimos/creamos la base de datos SQLite y la guardamos como estado.
        // También registramos la caché en memoria de access tokens de Google.
        .setup(|app| {
            db::inicializar(app.handle())?;
            google_auth::registrar_estado(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            greet,
            correos_de_prueba,
            agregar_contacto,
            listar_contactos,
            crear_grupo,
            listar_grupos,
            agregar_contacto_a_grupo,
            quitar_contacto_de_grupo,
            contactos_de_grupo,
            crear_plantilla,
            listar_plantillas,
            actualizar_plantilla,
            eliminar_plantilla,
            info_archivo,
            conectar_cuenta_gmail,
            listar_cuentas,
            eliminar_cuenta,
            listar_carpetas
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
