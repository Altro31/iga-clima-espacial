#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod credentials;

use iga_core::{
    aggregate_hourly, connect,
    ingest::{enqueue_bytes, EnqueueReport},
    parser::rows_to_csv,
    queue::{Queue, QueueItem},
    sync::{flush, FlushReport},
    Issue, Resolution, Row,
};
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager, State};

struct AppState {
    queue: Arc<Queue>,
    /// Rutas avisadas por la carpeta vigilada, pendientes de leer.
    changed: Arc<Mutex<HashSet<PathBuf>>>,
    watcher: Mutex<Option<RecommendedWatcher>>,
    /// Evita dos subidas a la vez (manual y automática).
    flushing: tokio::sync::Mutex<()>,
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

fn is_station_txt(p: &Path) -> bool {
    p.file_name().and_then(|n| n.to_str()).map(|n| iga_core::parser::validate_file_name(n).is_ok()).unwrap_or(false)
}

fn enqueue_paths(queue: &Queue, paths: &[PathBuf]) -> EnqueueReport {
    let mut rep = EnqueueReport::default();
    for p in paths {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("archivo");
        match std::fs::read(p) {
            Ok(b) => enqueue_bytes(queue, name, &b, &mut rep),
            Err(e) => rep.rejected.push(iga_core::ingest::Rejected {
                name: name.into(),
                reason: format!("No se pudo leer el archivo: {e}"),
                issues: vec![],
            }),
        }
    }
    rep
}

#[tauri::command]
async fn enqueue_files(app: AppHandle, state: State<'_, AppState>, paths: Vec<String>) -> Result<EnqueueReport, String> {
    let q = state.queue.clone();
    let rep = tauri::async_runtime::spawn_blocking(move || {
        enqueue_paths(&q, &paths.into_iter().map(PathBuf::from).collect::<Vec<_>>())
    })
    .await
    .map_err(|e| e.to_string())?;
    let _ = app.emit("queue-updated", ());
    Ok(rep)
}

#[tauri::command]
fn queue_list(state: State<'_, AppState>) -> Result<Vec<QueueItem>, String> {
    state.queue.list().map_err(|e| e.to_string())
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

#[tauri::command]
fn queue_preview(state: State<'_, AppState>, file_name: String) -> Result<Preview, String> {
    let rows = state.queue.load_rows(&file_name).map_err(|e| e.to_string())?;
    let item = state.queue.list().map_err(|e| e.to_string())?.into_iter().find(|i| i.file_name == file_name);
    let res = load_settings(&state.queue).resolution;
    let total = rows.len();
    let (out, notes) = output_rows(rows, res);
    let col = |i: usize| out.iter().filter_map(|r| r[i].parse::<f64>().ok()).collect::<Vec<_>>();
    let t = col(8);
    Ok(Preview {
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

#[tauri::command]
fn queue_export_csv(state: State<'_, AppState>, file_name: String, dest: String) -> Result<usize, String> {
    let rows = state.queue.load_rows(&file_name).map_err(|e| e.to_string())?;
    let (out, _) = output_rows(rows, load_settings(&state.queue).resolution);
    if out.is_empty() {
        return Err("Todavía no hay horas completas que guardar.".into());
    }
    std::fs::write(&dest, rows_to_csv(&out)).map_err(|e| format!("No se pudo escribir el CSV: {e}"))?;
    Ok(out.len())
}

#[tauri::command]
fn queue_retry(app: AppHandle, state: State<'_, AppState>, file_name: String) -> Result<(), String> {
    state.queue.retry(&file_name).map_err(|e| e.to_string())?;
    let _ = app.emit("queue-updated", ());
    Ok(())
}

#[tauri::command]
fn queue_remove(app: AppHandle, state: State<'_, AppState>, file_name: String) -> Result<(), String> {
    state.queue.remove(&file_name).map_err(|e| e.to_string())?;
    let _ = app.emit("queue-updated", ());
    Ok(())
}

async fn do_flush(app: &AppHandle, st: &AppState) -> Result<FlushReport, String> {
    let _g = st.flushing.lock().await;
    let s = load_settings(&st.queue);
    let rep = flush(&st.queue, &credentials::Credentials, s.resolution, &now_local())
        .await
        .map_err(|e| e.to_string());
    let _ = app.emit("queue-updated", ());
    rep
}

#[tauri::command]
async fn flush_queue(app: AppHandle, state: State<'_, AppState>) -> Result<FlushReport, String> {
    do_flush(&app, &state).await
}

#[tauri::command]
async fn check_db() -> bool {
    connect(&credentials::Credentials).await.is_ok()
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Settings {
    load_settings(&state.queue)
}

fn start_watcher(st: &AppState, dir: Option<String>) -> Result<(), String> {
    let mut w = st.watcher.lock().unwrap();
    *w = None;
    let Some(dir) = dir else { return Ok(()) };
    let changed = st.changed.clone();
    let mut watcher = notify::recommended_watcher(move |ev: notify::Result<notify::Event>| {
        if let Ok(ev) = ev {
            let mut set = changed.lock().unwrap();
            for p in ev.paths {
                if is_station_txt(&p) {
                    set.insert(p);
                }
            }
        }
    })
    .map_err(|e| e.to_string())?;
    watcher.watch(Path::new(&dir), RecursiveMode::NonRecursive).map_err(|e| format!("No se pudo vigilar la carpeta: {e}"))?;
    // Los archivos que ya estaban también se leen.
    if let Ok(rd) = std::fs::read_dir(&dir) {
        let mut set = st.changed.lock().unwrap();
        set.extend(rd.flatten().map(|e| e.path()).filter(|p| is_station_txt(p)));
    }
    *w = Some(watcher);
    Ok(())
}

#[tauri::command]
fn set_settings(state: State<'_, AppState>, settings: Settings) -> Result<Settings, String> {
    let q = &state.queue;
    let e = |e: iga_core::queue::QueueError| e.to_string();
    q.set_setting("auto_upload", if settings.auto_upload { "1" } else { "0" }).map_err(e)?;
    q.set_setting("resolution", if settings.resolution == Resolution::Original { "original" } else { "hour" }).map_err(e)?;
    q.set_setting("watch_dir", settings.watch_dir.as_deref().unwrap_or("")).map_err(e)?;
    start_watcher(&state, settings.watch_dir.clone())?;
    Ok(load_settings(q))
}

/// Cada 30 s: lee lo que avisó la carpeta vigilada, comprueba la BD y, si la
/// subida automática está activa, sube lo pendiente.
async fn background(app: AppHandle) {
    loop {
        let st = app.state::<AppState>();
        let paths: Vec<PathBuf> = st.changed.lock().unwrap().drain().collect();
        if !paths.is_empty() {
            let q = st.queue.clone();
            let _ = tauri::async_runtime::spawn_blocking(move || enqueue_paths(&q, &paths)).await;
            let _ = app.emit("queue-updated", ());
        }
        let online = connect(&credentials::Credentials).await.is_ok();
        let _ = app.emit("db-status", online);
        let settings = load_settings(&st.queue);
        if online && settings.auto_upload && st.queue.pending(settings.resolution).map(|p| !p.is_empty()).unwrap_or(false) {
            let _ = do_flush(&app, &st).await;
        }
        tokio::time::sleep(Duration::from_secs(30)).await;
    }
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let queue = Arc::new(Queue::open(&dir.join("queue.db")).map_err(|e| e.to_string())?);
            let state = AppState {
                queue,
                changed: Arc::new(Mutex::new(HashSet::new())),
                watcher: Mutex::new(None),
                flushing: tokio::sync::Mutex::new(()),
            };
            let _ = start_watcher(&state, load_settings(&state.queue).watch_dir);
            app.manage(state);
            tauri::async_runtime::spawn(background(app.handle().clone()));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            enqueue_files, queue_list, queue_preview, queue_export_csv, queue_retry, queue_remove,
            flush_queue, check_db, get_settings, set_settings
        ])
        .run(tauri::generate_context!())
        .expect("error al iniciar la aplicación");
}
