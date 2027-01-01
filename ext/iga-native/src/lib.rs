//! Puente entre la interfaz (TSX) y `iga-core`: lo que `src/api.ts` importa de `iga-native`.
//! Aquí solo va la API; las reglas viven en `iga-core`.
mod credentials;
mod share;
mod state;
mod watcher;

use iga_core::{
    connect,
    ingest::{enqueue_bytes, enqueue_paths, EnqueueReport},
    output,
    settings::Settings,
};
use nsh_core::{prelude::*, JsonValue};
use share::share;
use state::{do_flush, err, json, state};
use std::path::{Path, PathBuf};
use watcher::{ensure_watching, start_watcher};

/// La cola de importación y la base de datos.
#[module]
pub struct Importer;

#[module]
impl Importer {
    /// Lee archivos por su ruta local y los pone en la cola.
    pub async fn enqueue(paths: Vec<String>) -> Result<JsonValue, String> {
        let st = state()?;
        let paths: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
        json(blocking(move || enqueue_paths(&st.queue, &paths)).await.map_err(|e| e.to_string())?)
    }

    /// Pone en la cola un archivo ya leído (el selector del sistema entrega su contenido).
    pub async fn enqueue_data(name: String, data: Vec<u8>) -> Result<JsonValue, String> {
        let st = state()?;
        let rep = blocking(move || {
            let mut rep = EnqueueReport::default();
            enqueue_bytes(&st.queue, &name, &data, &mut rep);
            rep
        })
        .await
        .map_err(|e| e.to_string())?;
        json(rep)
    }

    /// Los días en cola.
    pub async fn list() -> Result<JsonValue, String> {
        json(state()?.queue.list().map_err(err)?)
    }

    /// Cómo quedará un día al enviarlo.
    pub async fn preview(file_name: String) -> Result<JsonValue, String> {
        let st = state()?;
        let resolution = Settings::load(&st.queue).resolution;
        json(output::preview(&st.queue, file_name, resolution).map_err(err)?)
    }

    /// Escribe el CSV de un día en `dest`; devuelve las filas escritas.
    pub async fn export_csv(file_name: String, dest: String) -> Result<u32, String> {
        let st = state()?;
        output::write_csv(&st.queue, &file_name, Settings::load(&st.queue).resolution, Path::new(&dest))
    }

    /// Móvil: no hay «guardar como», así que el CSV se entrega a la hoja de compartir.
    pub async fn share_csv(file_name: String) -> Result<u32, String> {
        share(&*state()?, file_name).await
    }

    /// Vuelve a poner un día como pendiente.
    pub async fn retry(file_name: String) -> Result<(), String> {
        state()?.queue.retry(&file_name).map_err(err)
    }

    /// Quita un día de la cola.
    pub async fn remove(file_name: String) -> Result<(), String> {
        state()?.queue.remove(&file_name).map_err(err)
    }

    /// Envía lo pendiente.
    pub async fn flush() -> Result<JsonValue, String> {
        do_flush(&*state()?).await
    }

    /// Comprueba la conexión; si falla, el error dice por qué.
    pub async fn check_db() -> Result<(), String> {
        connect(&credentials::Credentials).await.map(drop).map_err(err)
    }

    /// Los ajustes guardados.
    pub async fn settings() -> Result<JsonValue, String> {
        json(Settings::load(&state()?.queue))
    }

    /// Guarda los ajustes y (re)inicia la carpeta vigilada.
    pub async fn set_settings(settings: JsonValue) -> Result<JsonValue, String> {
        let settings: Settings = serde_json::from_value(settings).map_err(|e| e.to_string())?;
        let st = state()?;
        settings.save(&st.queue).map_err(err)?;
        // Una carpeta que no está se guarda igual: la siguiente pasada avisa y la reintenta.
        let _ = start_watcher(&st, settings.watch_dir.clone());
        json(Settings::load(&st.queue))
    }

    /// Una pasada de fondo: lee lo que avisó la carpeta vigilada, comprueba la BD y, si la
    /// subida automática está activa, sube lo pendiente.
    pub async fn tick() -> Result<JsonValue, String> {
        let st = state()?;
        let settings = Settings::load(&st.queue);
        let watch_unavailable = ensure_watching(&st, settings.watch_dir.as_deref());
        // Un aviso puede ser de un archivo que ya se movió: solo se leen los que están.
        let paths: Vec<PathBuf> = st.changed.lock().unwrap().drain().filter(|p| p.is_file()).collect();
        let mut changed = !paths.is_empty();
        let mut files = EnqueueReport::default();
        if changed {
            let watched = st.clone();
            files = blocking(move || enqueue_paths(&watched.queue, &paths)).await.map_err(|e| e.to_string())?;
        }
        let error = connect(&credentials::Credentials).await.err().map(err);
        let online = error.is_none();
        if online && settings.auto_upload && st.queue.pending(settings.resolution).is_ok_and(|p| !p.is_empty()) {
            let _ = do_flush(&st).await;
            changed = true;
        }
        json(serde_json::json!({
            "online": online, "error": error, "changed": changed,
            "files": files, "watch_unavailable": watch_unavailable,
        }))
    }
}

#[native_module("iga-native")]
fn native(registry: &mut Registry) {
    registry.module::<Importer>();
}
