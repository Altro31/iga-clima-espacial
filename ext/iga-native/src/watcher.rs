//! Carpeta vigilada (solo escritorio).
use crate::state::State;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use std::path::Path;

/// El vigilante y la carpeta que vigila, para notar si la cambian por otra con el mismo nombre.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub type Watch = (notify::RecommendedWatcher, Identity);
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub type Identity = Option<(Option<std::time::SystemTime>, u64)>;
#[cfg(any(target_os = "android", target_os = "ios"))]
pub type Watch = ();

#[cfg(any(target_os = "android", target_os = "ios"))]
pub fn start_watcher(_: &State, _: Option<String>) -> Result<(), String> {
    Ok(())
}

/// Cuándo se creó y, en Unix, su inodo. `None` si no se puede leer como carpeta.
// shortcut: en Windows solo hay la fecha de creación, que el sistema puede conservar al recrear
// enseguida; si se ve allí, comparar el índice de archivo.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn identity(dir: &str) -> Identity {
    std::fs::read_dir(dir).ok()?;
    let meta = std::fs::metadata(dir).ok()?;
    #[cfg(unix)]
    let inode = std::os::unix::fs::MetadataExt::ino(&meta);
    #[cfg(not(unix))]
    let inode = 0;
    Some((meta.created().ok(), inode))
}

/// En el móvil no hay carpeta vigilada.
#[cfg(any(target_os = "android", target_os = "ios"))]
fn identity(dir: &str) -> Option<()> {
    std::fs::read_dir(dir).ok().map(drop)
}

/// Comprueba la carpeta en cada pasada: si no está disponible deja de vigilarla y, cuando
/// vuelve (o la cambian por otra), la vigila y relee. Devuelve la carpeta si no se puede usar.
pub fn ensure_watching(st: &State, dir: Option<&str>) -> Option<String> {
    let dir = dir?;
    let ok = match identity(dir) {
        None => {
            *st.watcher.lock().unwrap() = None;
            false
        }
        Some(now) => watching(st, &now) || start_watcher(st, Some(dir.to_string())).is_ok(),
    };
    (!ok).then(|| dir.to_string())
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn watching(st: &State, now: &(Option<std::time::SystemTime>, u64)) -> bool {
    st.watcher.lock().unwrap().as_ref().is_some_and(|(_, seen)| seen.as_ref() == Some(now))
}

#[cfg(any(target_os = "android", target_os = "ios"))]
fn watching(st: &State, _: &()) -> bool {
    st.watcher.lock().unwrap().is_some()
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
    let seen = identity(&dir);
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
    *w = Some((watcher, seen));
    Ok(())
}

#[cfg(all(test, not(any(target_os = "android", target_os = "ios"))))]
mod tests {
    use super::*;
    use iga_core::inbox::QUIET;
    use std::{
        fs,
        path::PathBuf,
        time::{Duration, Instant},
    };

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("iga-watch-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn take(st: &State) -> Vec<String> {
        let ready = st.inbox.lock().unwrap().take_settled(Instant::now() + QUIET);
        ready.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect()
    }

    /// Lo avisado hasta que aparece `last` (los avisos llegan desde otro hilo).
    fn until(st: &State, last: &str) -> Vec<String> {
        let (limit, mut seen) = (Instant::now() + Duration::from_secs(10), Vec::new());
        while !seen.iter().any(|n| n == last) {
            assert!(Instant::now() < limit, "no llegó {last}; visto: {seen:?}");
            std::thread::sleep(Duration::from_millis(20));
            seen.extend(take(st));
        }
        seen.sort();
        seen.dedup();
        seen
    }

    fn write(dir: &Path, name: &str) {
        fs::write(dir.join(name), "x").unwrap();
    }

    fn watch(st: &State, dir: &Path) -> Option<String> {
        ensure_watching(st, dir.to_str())
    }

    #[test]
    fn only_station_files_are_picked_up_old_and_new() {
        let dir = temp("nombres");
        let others = ["datos.txt", "2021-10-16.csv", "2021-10-16.TXT", "2021-10-16 (1).txt", "2021-10-16.txt.part"];
        for name in others.iter().chain(&["2021-10-16.txt"]) {
            write(&dir, name);
        }
        let st = State::in_memory();
        assert_eq!(watch(&st, &dir), None);
        assert_eq!(take(&st), ["2021-10-16.txt"]);
        fs::create_dir(dir.join("subcarpeta")).unwrap();
        write(&dir.join("subcarpeta"), "2021-10-19.txt");
        for name in others {
            write(&dir, name);
        }
        write(&dir, "2021-10-17.txt");
        assert_eq!(until(&st, "2021-10-17.txt"), ["2021-10-17.txt"]);
    }

    #[test]
    fn a_file_moved_in_counts_and_deleting_or_reading_does_not() {
        let (dir, outside) = (temp("mover"), temp("fuera"));
        let st = State::in_memory();
        watch(&st, &dir);
        write(&outside, "2021-10-16.txt");
        fs::rename(outside.join("2021-10-16.txt"), dir.join("2021-10-16.txt")).unwrap();
        until(&st, "2021-10-16.txt");
        fs::read(dir.join("2021-10-16.txt")).unwrap();
        fs::remove_file(dir.join("2021-10-16.txt")).unwrap();
        write(&dir, "2021-10-18.txt");
        assert_eq!(until(&st, "2021-10-18.txt"), ["2021-10-18.txt"]);
    }

    #[test]
    fn a_folder_that_is_not_there_is_reported_and_picked_up_when_it_appears() {
        let dir = temp("ausente");
        fs::remove_dir(&dir).unwrap();
        let st = State::in_memory();
        assert_eq!(watch(&st, &dir).as_deref(), dir.to_str());
        assert!(st.watcher.lock().unwrap().is_none());
        assert!(start_watcher(&st, dir.to_str().map(str::to_string)).is_err());
        fs::create_dir(&dir).unwrap();
        write(&dir, "2021-10-16.txt");
        assert_eq!(watch(&st, &dir), None);
        assert_eq!(take(&st), ["2021-10-16.txt"]);
        // una pasada con la carpeta ya vigilada no la relee
        assert_eq!(watch(&st, &dir), None);
        assert!(take(&st).is_empty());
        // desaparece: se deja de vigilar
        fs::remove_dir_all(&dir).unwrap();
        assert!(watch(&st, &dir).is_some());
        assert!(st.watcher.lock().unwrap().is_none());
    }

    #[test]
    fn a_file_where_the_folder_should_be() {
        let dir = temp("archivo");
        write(&dir, "no-es-carpeta");
        assert!(watch(&State::in_memory(), &dir.join("no-es-carpeta")).is_some());
    }

    #[test]
    fn removing_the_folder_stops_watching() {
        let dir = temp("quitar");
        let st = State::in_memory();
        watch(&st, &dir);
        start_watcher(&st, None).unwrap();
        assert!(st.watcher.lock().unwrap().is_none());
        assert_eq!(ensure_watching(&st, None), None);
        take(&st);
        write(&dir, "2021-10-16.txt");
        std::thread::sleep(Duration::from_millis(300));
        assert!(take(&st).is_empty());
    }

    #[test]
    fn a_folder_recreated_between_two_passes_is_watched_again() {
        let dir = temp("recreada");
        let st = State::in_memory();
        watch(&st, &dir);
        fs::remove_dir(&dir).unwrap();
        std::thread::sleep(Duration::from_millis(200));
        fs::create_dir(&dir).unwrap();
        write(&dir, "2021-10-16.txt"); // ya estaba cuando llega la pasada
        assert_eq!(watch(&st, &dir), None);
        until(&st, "2021-10-16.txt");
        write(&dir, "2021-10-17.txt");
        until(&st, "2021-10-17.txt");
    }
}
