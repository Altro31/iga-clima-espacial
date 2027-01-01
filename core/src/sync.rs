//! Sube lo pendiente de la cola, en orden de fecha.
use crate::aggregate::{aggregate_hourly, Resolution};
use crate::import::{connect, upload, ConnectionProvider, ImportError};
use crate::queue::Queue;
use serde::Serialize;

#[derive(Debug, Serialize, Default)]
pub struct FlushReport {
    pub uploaded: Vec<String>,
    pub failed: Vec<(String, String)>,
    pub rows_inserted: u64,
}

/// `now` = "AAAA-MM-DD HH:MM:SS" local (la hora en curso no se sube en modo horario).
pub async fn flush(
    queue: &Queue,
    provider: &dyn ConnectionProvider,
    resolution: Resolution,
    now: &str,
) -> Result<FlushReport, ImportError> {
    let names = queue.pending(resolution).map_err(|e| ImportError::Db(e.to_string()))?;
    let mut rep = FlushReport::default();
    if names.is_empty() {
        return Ok(rep);
    }
    let mut client = connect(provider).await?; // sin conexión: todo sigue pendiente
    for name in names {
        let q = |e: crate::queue::QueueError| ImportError::Db(e.to_string());
        let rows = queue.load_rows(&name).map_err(q)?;
        let (out, open) = match resolution {
            Resolution::Original => (rows, None),
            Resolution::Hour => {
                let a = aggregate_hourly(&rows, now);
                (a.rows, a.open_hour)
            }
        };
        if out.is_empty() {
            queue.mark(&name, "partial", "Esperando a que se complete la hora.", 0, 0).map_err(q)?;
            continue;
        }
        match upload(&mut client, &name, &out, resolution).await {
            Ok(r) => {
                let status = if open.is_some() { "partial" } else if r.rows_inserted == 0 { "duplicate" } else { "uploaded" };
                let msg = match (status, r.rows_skipped) {
                    ("partial", _) => "Subido; falta completar una hora.".to_string(),
                    ("duplicate", _) => "Todo esto ya estaba en la base de datos.".to_string(),
                    (_, 0) => String::new(),
                    (_, n) => format!("{n} filas ya existían y no se repitieron."),
                };
                queue.mark(&name, status, &msg, r.rows_inserted, r.rows_skipped).map_err(q)?;
                if resolution == Resolution::Hour && r.rows_inserted > 0 {
                    queue.mark_hourly(&name).map_err(q)?;
                }
                rep.rows_inserted += r.rows_inserted;
                // Un parcial reintentado sin filas nuevas no cuenta como envío.
                if status != "partial" || r.rows_inserted > 0 {
                    rep.uploaded.push(name);
                }
            }
            Err(e) => {
                queue.mark(&name, "error", &e.to_string(), 0, 0).map_err(q)?;
                rep.failed.push((name, e.to_string()));
            }
        }
    }
    Ok(rep)
}
