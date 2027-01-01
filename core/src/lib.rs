//! Núcleo de la app: lectura y validación de archivos de la estación (txt/csv),
//! resumen por hora, cola local y subida atómica a Postgres sin duplicados.

pub mod aggregate;
pub mod csv_input;
pub mod import;
pub mod inbox;
pub mod ingest;
pub mod model;
pub mod output;
pub mod parser;
pub mod queue;
pub mod settings;
pub mod sync;

pub use aggregate::{aggregate_hourly, Aggregated, Resolution};
pub use import::{connect, upload, ConnectionProvider, ImportError, UploadReport};
pub use model::*;
