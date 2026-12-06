#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod credentials;

use iga_core::{connect, parse, to_csv, upload, ParsedFile, UploadReport};
use std::path::Path;

fn load(path: &str) -> Result<ParsedFile, String> {
    let name = Path::new(path)
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("ruta inválida")?;
    let bytes = std::fs::read(path).map_err(|e| format!("no se pudo leer el archivo: {e}"))?;
    parse(name, &String::from_utf8_lossy(&bytes)).map_err(|e| e.to_string())
}

#[tauri::command]
fn preview_file(path: String) -> Result<ParsedFile, String> {
    load(&path)
}

#[tauri::command]
fn export_csv(path: String, dest: String) -> Result<usize, String> {
    let p = load(&path)?;
    std::fs::write(&dest, to_csv(&p)).map_err(|e| format!("no se pudo escribir el CSV: {e}"))?;
    Ok(p.rows.len())
}

#[tauri::command]
async fn upload_to_db(path: String) -> Result<UploadReport, String> {
    let p = load(&path)?;
    let mut client = connect(&credentials::Credentials).await.map_err(|e| e.to_string())?;
    upload(&mut client, &p).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn check_db() -> bool {
    connect(&credentials::Credentials).await.is_ok()
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![preview_file, export_csv, upload_to_db, check_db])
        .run(tauri::generate_context!())
        .expect("error al iniciar la aplicación");
}
