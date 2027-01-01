//! Puente entre la interfaz (TSX) y `iga-core`: lo que `App.tsx` importa de `iga-native`.
mod credentials;

use iga_core::{
    aggregate_hourly, connect,
    ingest::{enqueue_bytes, EnqueueReport, Rejected},
    parser::rows_to_csv,
    queue::{Queue, QueueError},
    sync::flush,
    Issue, Resolution, Row,
};
use nsh_core::{prelude::*, JsonValue};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

struct State {
    queue: Queue,
    /// Rutas avisadas por la carpeta vigilada, pendientes de leer.
    changed: Arc<Mutex<HashSet<PathBuf>>>,
    watcher: Mutex<Option<Watch>>,
    /// Evita dos subidas a la vez (manual y automática).
    flushing: tokio::sync::Mutex<()>,
}

static STATE: Mutex<Option<(PathBuf, Arc<State>)>> = Mutex::new(None);

/// La cola abierta en la carpeta de datos de la app. Solo desde el hilo del motor (`data_dir`).
fn state() -> Result<Arc<State>, String> {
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
        changed: Arc::new(Mutex::new(HashSet::new())),
        watcher: Mutex::new(None),
        flushing: tokio::sync::Mutex::new(()),
    });
    let _ = start_watcher(&s, load_settings(&s.queue).watch_dir);
    *cache = Some((dir, s.clone()));
    Ok(s)
}

fn err(e: QueueError) -> String {
    e.to_string()
}
fn json(v: impl Serialize) -> Result<JsonValue, String> {
    serde_json::to_value(v).map_err(|e| e.to_string())
}

#[derive(Serialize, Deserialize, Clone)]
struct Settings {
    auto_upload: bool,
    resolution: Resolution,
    watch_dir: Option<String>,
}

fn load_settings(q: &Queue) -> Settings {
    let get = |k: &str| q.setting(k).ok().flatten();
    Settings {
        auto_upload: get("auto_upload").map(|v| v == "1").unwrap_or(true),
        resolution: if get("resolution").as_deref() == Some("original") { Resolution::Original } else { Resolution::Hour },
        watch_dir: get("watch_dir").filter(|s| !s.is_empty()),
    }
}

fn now_local() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

fn enqueue_paths(queue: &Queue, paths: &[PathBuf]) -> EnqueueReport {
    let mut rep = EnqueueReport::default();
    for p in paths {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("archivo");
        match std::fs::read(p) {
            Ok(b) => enqueue_bytes(queue, name, &b, &mut rep),
            Err(e) => rep.rejected.push(Rejected {
                name: name.into(),
                reason: format!("No se pudo leer el archivo: {e}"),
                issues: vec![],
            }),
        }
    }
    rep
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
type Watch = notify::RecommendedWatcher;
#[cfg(any(target_os = "android", target_os = "ios"))]
type Watch = ();

#[cfg(any(target_os = "android", target_os = "ios"))]
fn start_watcher(_: &State, _: Option<String>) -> Result<(), String> {
    Ok(())
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn start_watcher(st: &State, dir: Option<String>) -> Result<(), String> {
    use notify::{RecursiveMode, Watcher};
    fn is_station_txt(p: &Path) -> bool {
        p.file_name().and_then(|n| n.to_str()).is_some_and(|n| iga_core::parser::validate_file_name(n).is_ok())
    }
    let mut w = st.watcher.lock().unwrap();
    *w = None;
    let Some(dir) = dir else { return Ok(()) };
    let changed = st.changed.clone();
    let mut watcher = notify::recommended_watcher(move |ev: notify::Result<notify::Event>| {
        if let Ok(ev) = ev {
            changed.lock().unwrap().extend(ev.paths.into_iter().filter(|p| is_station_txt(p)));
        }
    })
    .map_err(|e| e.to_string())?;
    watcher.watch(Path::new(&dir), RecursiveMode::NonRecursive).map_err(|e| format!("No se pudo vigilar la carpeta: {e}"))?;
    // Los archivos que ya estaban también se leen.
    if let Ok(rd) = std::fs::read_dir(&dir) {
        st.changed.lock().unwrap().extend(rd.flatten().map(|e| e.path()).filter(|p| is_station_txt(p)));
    }
    *w = Some(watcher);
    Ok(())
}

#[derive(Serialize)]
struct Preview {
    file_name: String,
    rows_total: usize,
    rows_out: usize,
    preview: Vec<Row>,
    notes: Vec<String>,
    issues: Vec<Issue>,
    temp_min: Option<f64>,
    temp_max: Option<f64>,
    rain_total: Option<f64>,
}

fn output_rows(rows: Vec<Row>, res: Resolution) -> (Vec<Row>, Vec<String>) {
    match res {
        Resolution::Original => (rows, vec![]),
        Resolution::Hour => {
            let a = aggregate_hourly(&rows, &now_local());
            let mut notes = a.notes;
            if let Some(h) = a.open_hour {
                notes.push(format!("La hora {h}:00 aún no está completa; se añadirá cuando lleguen más datos o termine el día."));
            }
            (a.rows, notes)
        }
    }
}

fn write_csv(st: &State, file_name: &str, dest: &Path) -> Result<u32, String> {
    let rows = st.queue.load_rows(file_name).map_err(err)?;
    let (out, _) = output_rows(rows, load_settings(&st.queue).resolution);
    if out.is_empty() {
        return Err("Todavía no hay horas completas que guardar.".into());
    }
    std::fs::write(dest, rows_to_csv(&out)).map_err(|e| format!("No se pudo escribir el CSV: {e}"))?;
    Ok(out.len() as u32)
}

#[cfg(any(target_os = "android", target_os = "ios"))]
async fn share(st: &State, file_name: String) -> Result<u32, String> {
    let dir = nsh_core::data_dir().ok_or("no hay carpeta de datos en este dispositivo")?.join("exports");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let dest = dir.join(file_name.replace(".txt", ".csv"));
    let rows = write_csv(st, &file_name, &dest)?;
    nsh_extra::share::show(nsh_extra::share::ShareRequest::new().file(dest))
        .await
        .map_err(|e| e.to_string())?;
    Ok(rows)
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
async fn share(_: &State, _: String) -> Result<u32, String> {
    Err("En el escritorio el CSV se guarda con «Guardar CSV».".into())
}

async fn do_flush(st: &State) -> Result<JsonValue, String> {
    let _g = st.flushing.lock().await;
    let s = load_settings(&st.queue);
    let rep = flush(&st.queue, &credentials::Credentials, s.resolution, &now_local())
        .await
        .map_err(|e| e.to_string())?;
    json(rep)
}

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
        let rows = st.queue.load_rows(&file_name).map_err(err)?;
        let item = st.queue.list().map_err(err)?.into_iter().find(|i| i.file_name == file_name);
        let total = rows.len();
        let (out, notes) = output_rows(rows, load_settings(&st.queue).resolution);
        let col = |i: usize| out.iter().filter_map(|r| r[i].parse::<f64>().ok()).collect::<Vec<_>>();
        let t = col(8);
        json(Preview {
            file_name,
            rows_total: total,
            rows_out: out.len(),
            temp_min: t.iter().cloned().reduce(f64::min),
            temp_max: t.iter().cloned().reduce(f64::max),
            rain_total: if out.is_empty() { None } else { Some(col(11).iter().sum()) },
            preview: out.iter().take(50).cloned().collect(),
            notes,
            issues: item.map(|i| i.issues).unwrap_or_default(),
        })
    }

    /// Escribe el CSV de un día en `dest`; devuelve las filas escritas.
    pub async fn export_csv(file_name: String, dest: String) -> Result<u32, String> {
        write_csv(&*state()?, &file_name, Path::new(&dest))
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

    /// ¿Hay conexión con la base de datos?
    pub async fn check_db() -> bool {
        connect(&credentials::Credentials).await.is_ok()
    }

    /// Los ajustes guardados.
    pub async fn settings() -> Result<JsonValue, String> {
        json(load_settings(&state()?.queue))
    }

    /// Guarda los ajustes y (re)inicia la carpeta vigilada.
    pub async fn set_settings(settings: JsonValue) -> Result<JsonValue, String> {
        let settings: Settings = serde_json::from_value(settings).map_err(|e| e.to_string())?;
        let st = state()?;
        let q = &st.queue;
        q.set_setting("auto_upload", if settings.auto_upload { "1" } else { "0" }).map_err(err)?;
        q.set_setting("resolution", if settings.resolution == Resolution::Original { "original" } else { "hour" }).map_err(err)?;
        q.set_setting("watch_dir", settings.watch_dir.as_deref().unwrap_or("")).map_err(err)?;
        start_watcher(&st, settings.watch_dir.clone())?;
        json(load_settings(q))
    }

    /// Una pasada de fondo: lee lo que avisó la carpeta vigilada, comprueba la BD y, si la
    /// subida automática está activa, sube lo pendiente.
    pub async fn tick() -> Result<JsonValue, String> {
        let st = state()?;
        let paths: Vec<PathBuf> = st.changed.lock().unwrap().drain().collect();
        let mut changed = !paths.is_empty();
        if changed {
            let watched = st.clone();
            let _ = blocking(move || enqueue_paths(&watched.queue, &paths)).await;
        }
        let online = connect(&credentials::Credentials).await.is_ok();
        let settings = load_settings(&st.queue);
        if online && settings.auto_upload && st.queue.pending(settings.resolution).is_ok_and(|p| !p.is_empty()) {
            let _ = do_flush(&st).await;
            changed = true;
        }
        Ok(serde_json::json!({ "online": online, "changed": changed }))
    }
}

#[native_module("iga-native")]
fn native(registry: &mut Registry) {
    registry.module::<Importer>();
}
