//! Cómo sale un día de la cola: vista previa y CSV, según la resolución.
use crate::aggregate::{aggregate_hourly, Resolution};
use crate::model::{Issue, Row};
use crate::parser::rows_to_csv;
use crate::queue::{Queue, QueueError};
use serde::Serialize;
use std::path::Path;

#[derive(Serialize)]
pub struct Preview {
    pub file_name: String,
    pub rows_total: usize,
    pub rows_out: usize,
    pub preview: Vec<Row>,
    pub notes: Vec<String>,
    pub issues: Vec<Issue>,
    pub temp_min: Option<f64>,
    pub temp_max: Option<f64>,
    pub rain_total: Option<f64>,
}

/// La hora local, en el formato de las filas.
pub fn now_local() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

/// Las filas que se envían o exportan, y los avisos que las acompañan.
pub fn output_rows(rows: Vec<Row>, res: Resolution) -> (Vec<Row>, Vec<String>) {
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

pub fn preview(queue: &Queue, file_name: String, res: Resolution) -> Result<Preview, QueueError> {
    let rows = queue.load_rows(&file_name)?;
    let item = queue.list()?.into_iter().find(|i| i.file_name == file_name);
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

/// Escribe el CSV de un día en `dest`; devuelve las filas escritas.
pub fn write_csv(queue: &Queue, file_name: &str, res: Resolution, dest: &Path) -> Result<u32, String> {
    let rows = queue.load_rows(file_name).map_err(|e| e.to_string())?;
    let (out, _) = output_rows(rows, res);
    if out.is_empty() {
        return Err("Todavía no hay horas completas que guardar.".into());
    }
    std::fs::write(dest, rows_to_csv(&out)).map_err(|e| format!("No se pudo escribir el CSV: {e}"))?;
    Ok(out.len() as u32)
}
