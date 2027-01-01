//! Carpeta vigilada (solo escritorio).
use crate::state::State;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use std::path::Path;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub type Watch = notify::RecommendedWatcher;
#[cfg(any(target_os = "android", target_os = "ios"))]
pub type Watch = ();

#[cfg(any(target_os = "android", target_os = "ios"))]
pub fn start_watcher(_: &State, _: Option<String>) -> Result<(), String> {
    Ok(())
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn start_watcher(st: &State, dir: Option<String>) -> Result<(), String> {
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
