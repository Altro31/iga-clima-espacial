//! Lo que avisa la carpeta vigilada: un archivo se lee cuando lleva un rato sin cambiar,
//! para no leerlo a medio copiar.
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Tiempo sin cambios para dar un archivo por escrito.
pub const QUIET: Duration = Duration::from_secs(1);

/// Archivos pendientes de leer y cuándo cambiaron (`None`: ya estaban ahí).
#[derive(Default)]
pub struct Inbox(HashMap<PathBuf, Option<Instant>>);

impl Inbox {
    /// Acaba de cambiar: puede que aún se esté escribiendo.
    pub fn changed(&mut self, path: PathBuf) {
        self.0.insert(path, Some(Instant::now()));
    }

    /// Ya estaba al empezar a vigilar. No adelanta uno que se está escribiendo.
    pub fn found(&mut self, path: PathBuf) {
        self.0.entry(path).or_insert(None);
    }

    /// Saca los que a la hora `now` llevan [`QUIET`] sin cambiar; el resto sigue esperando.
    pub fn take_settled(&mut self, now: Instant) -> Vec<PathBuf> {
        let mut ready = Vec::new();
        self.0.retain(|path, at| {
            let settled = at.is_none_or(|at| now.saturating_duration_since(at) >= QUIET);
            if settled {
                ready.push(path.clone());
            }
            !settled
        });
        ready
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_being_written_waits_until_it_stops_changing() {
        let mut inbox = Inbox::default();
        inbox.changed("a".into());
        inbox.found("a".into());
        inbox.found("b".into());
        assert_eq!(inbox.take_settled(Instant::now()), [PathBuf::from("b")]);
        assert_eq!(inbox.take_settled(Instant::now() + QUIET), [PathBuf::from("a")]);
        assert!(inbox.take_settled(Instant::now() + QUIET).is_empty());
    }
}
