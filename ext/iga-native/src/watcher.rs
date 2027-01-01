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

/// Comprueba la carpeta en cada pasada: si no está disponible deja de vigilarla y, cuando
/// vuelve, la vigila y relee. Devuelve la carpeta si ahora mismo no se puede usar.
// shortcut: si desaparece y vuelve entre dos pasadas no se nota; si ocurre, comparar su identidad.
pub fn ensure_watching(st: &State, dir: Option<&str>) -> Option<String> {
    let dir = dir?;
    let ok = if std::fs::read_dir(dir).is_err() {
        *st.watcher.lock().unwrap() = None;
        false
    } else {
        let watching = st.watcher.lock().unwrap().is_some();
        watching || start_watcher(st, Some(dir.to_string())).is_ok()
    };
    (!ok).then(|| dir.to_string())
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
    let inbox = st.inbox.clone();
    let arrived = st.arrived.clone();
    let mut watcher = notify::recommended_watcher(move |ev: notify::Result<notify::Event>| {
        // Solo lo que llega o cambia: ni lecturas (las de la propia app) ni borrados.
        if let Ok(ev) = ev
            && !(ev.kind.is_access() || ev.kind.is_remove())
        {
            let mut inbox = inbox.lock().unwrap();
            for path in ev.paths.into_iter().filter(|p| is_station_txt(p)) {
                inbox.changed(path);
                arrived.send_replace(());
            }
        }
    })
    .map_err(|e| e.to_string())?;
    watcher.watch(Path::new(&dir), RecursiveMode::NonRecursive).map_err(|e| format!("No se pudo vigilar la carpeta: {e}"))?;
    // Los archivos que ya estaban también se leen.
    if let Ok(rd) = std::fs::read_dir(&dir) {
        let mut inbox = st.inbox.lock().unwrap();
        for path in rd.flatten().map(|e| e.path()).filter(|p| is_station_txt(p)) {
            inbox.found(path);
        }
        st.arrived.send_replace(());
    }
    *w = Some(watcher);
    Ok(())
}
