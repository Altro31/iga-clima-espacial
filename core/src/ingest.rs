//! Entrada de archivos (txt o csv) a la cola, con el motivo de cada rechazo.
use crate::model::{Issue, Rejection};
use crate::queue::{Enqueued, Queue};
use crate::{csv_input, parser};
use serde::Serialize;

#[derive(Debug, Serialize, PartialEq)]
pub struct Accepted {
    pub file_name: String,
    pub rows: usize,
    /// "added" | "merged" | "unchanged"
    pub outcome: String,
    pub new_rows: usize,
    pub error_count: usize,
    pub warning_count: usize,
}

#[derive(Debug, Serialize)]
pub struct Rejected {
    pub name: String,
    pub reason: String,
    pub issues: Vec<Issue>,
}

#[derive(Debug, Default, Serialize)]
pub struct EnqueueReport {
    pub accepted: Vec<Accepted>,
    pub rejected: Vec<Rejected>,
}

/// Procesa un archivo (por su nombre y bytes) y lo encola.
pub fn enqueue_bytes(queue: &Queue, name: &str, bytes: &[u8], report: &mut EnqueueReport) {
    let lower = name.to_lowercase();
    let parsed = if lower.ends_with(".txt") {
        parser::parse_bytes(name, bytes).map(|p| vec![p])
    } else if lower.ends_with(".csv") {
        csv_input::parse_csv(name, bytes)
    } else {
        Err(Rejection::simple("BAD_EXTENSION", "Solo se aceptan archivos .txt de la estación o .csv."))
    };
    match parsed {
        Err(r) => report.rejected.push(Rejected { name: name.into(), reason: r.reason, issues: r.issues }),
        Ok(files) => {
            for f in files {
                match queue.enqueue(&f) {
                    Ok(o) => {
                        let (outcome, new_rows) = match o {
                            Enqueued::Added(n) => ("added", n),
                            Enqueued::Merged(n) => ("merged", n),
                            Enqueued::Unchanged => ("unchanged", 0),
                        };
                        report.accepted.push(Accepted {
                            file_name: f.file_name, rows: f.rows.len(), outcome: outcome.into(), new_rows,
                            error_count: f.error_count, warning_count: f.warning_count,
                        });
                    }
                    Err(e) => report.rejected.push(Rejected { name: f.file_name, reason: e.to_string(), issues: vec![] }),
                }
            }
        }
    }
}
