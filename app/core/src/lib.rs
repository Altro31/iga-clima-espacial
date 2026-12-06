//! Núcleo de la app: parser del txt de la estación (puerto del script
//! `Bash/meteo_daily_data_processing_15.sh`) e importación atómica a Postgres.

pub mod import;
pub mod parser;

pub use import::{connect, upload, ConnectionProvider, ImportError, UploadReport};
pub use parser::{parse, to_csv, Issue, ParseError, ParsedFile, Severity, COLUMNS, STATION_ID};
