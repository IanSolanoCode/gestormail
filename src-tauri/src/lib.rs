// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
use serde::Serialize;

#[derive(Serialize)]
struct Correo {
    id: u32,
    remitente: String,
    asunto: String,
    leido: bool,
}

#[tauri::command]
fn correos_de_prueba() -> Vec<Correo> {
    vec![
        Correo {
            id: 1,
            remitente: String::from("ana.garcia@ejemplo.com"),
            asunto: String::from("Bienvenida a Gestormail"),
            leido: false,
        },
        Correo {
            id: 2,
            remitente: String::from("soporte@ejemplo.com"),
            asunto: String::from("Tu pedido ha sido enviado"),
            leido: true,
        },
        Correo {
            id: 3,
            remitente: String::from("boletin@ejemplo.com"),
            asunto: String::from("Novedades de la semana"),
            leido: false,
        },
    ]
}

#[tauri::command]
fn greet(name: &str) -> String {
    format!("¡Hola, {}! Bienvenido a Gestormail, saludo desde Rust.", name)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![greet, correos_de_prueba])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
