//! La cola abierta y lo que vive mientras la app está abierta.
use crate::{
    credentials,
    watcher::{start_watcher, Watch},
};
use iga_core::{inbox::Inbox, output::now_local, queue::Queue, settings::Settings, sync::flush};
use nsh_core::JsonValue;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

pub struct State {
    pub queue: Queue,
    /// Archivos avisados por la carpeta vigilada, pendientes de leer.
    pub inbox: Arc<Mutex<Inbox>>,
    /// Suena con cada aviso, para no esperar a la siguiente pasada.
    pub arrived: tokio::sync::watch::Sender<()>,
    pub watcher: Mutex<Option<Watch>>,
    /// Evita dos subidas a la vez (manual y automática).
    flushing: tokio::sync::Mutex<()>,
}

static STATE: Mutex<Option<(PathBuf, Arc<State>)>> = Mutex::new(None);

/// La cola abierta en la carpeta de datos de la app. Solo desde el hilo del motor (`data_dir`).
pub fn state() -> Result<Arc<State>, String> {
    // El mismo directorio que usaba Tauri (`<datos>/cu.iga.meteo-importer`): la cola se conserva.
    let dir = nsh_core::data_dir().ok_or("no hay carpeta de datos en este dispositivo")?;
    let mut cache = STATE.lock().unwrap();
    // `nsh test` da a cada prueba su carpeta: por eso la caché va por ruta.
    if let Some((_, s)) = cache.as_ref().filter(|(open, _)| *open == dir) {
        return Ok(s.clone());
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let s = Arc::new(State {
        queue: Queue::open(&dir.join("queue.db")).map_err(err)?,
        inbox: Arc::default(),
        arrived: Default::default(),
        watcher: Mutex::new(None),
        flushing: tokio::sync::Mutex::new(()),
    });
    let _ = start_watcher(&s, Settings::load(&s.queue).watch_dir);
    *cache = Some((dir, s.clone()));
    Ok(s)
}

pub fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub fn json(v: impl serde::Serialize) -> Result<JsonValue, String> {
    serde_json::to_value(v).map_err(err)
}

/// Envía lo pendiente.
pub async fn do_flush(st: &State) -> Result<JsonValue, String> {
    let _g = st.flushing.lock().await;
    let s = Settings::load(&st.queue);
    let rep = flush(&st.queue, &credentials::Credentials, s.resolution, &now_local())
        .await
        .map_err(err)?;
    json(rep)
}

#[cfg(test)]
impl State {
    /// Un estado suelto, sin la carpeta de datos de la app.
    pub fn in_memory() -> Self {
        Self {
            queue: Queue::open_in_memory().unwrap(),
            inbox: Arc::default(),
            arrived: Default::default(),
            watcher: Mutex::new(None),
            flushing: tokio::sync::Mutex::new(()),
        }
    }
}
