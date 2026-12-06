use crate::parser::{to_csv, ParsedFile, COLUMNS};
use bytes::Bytes;
use futures_util::{pin_mut, SinkExt};
use serde::Serialize;
use tokio_postgres::{Client, NoTls};

/// Proveedor *opaco* de credenciales: la app no sabe de dónde salen ni las
/// muestra. Se asume que existe una implementación real en el despliegue.
pub trait ConnectionProvider: Send + Sync {
    /// Cadena de conexión, p. ej. `postgresql://…/stations_metrics`.
    fn connection_string(&self) -> Result<String, String>;
}

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("credenciales no disponibles: {0}")]
    Credentials(String),
    #[error("no se pudo conectar a la base de datos")]
    Connect,
    #[error("el archivo tiene errores de formato; corrígelos antes de subir")]
    InvalidFile,
    #[error("{0} ya fue insertado en la base de datos")]
    Duplicate(String),
    #[error("error de base de datos: {0}")]
    Db(String),
}

#[derive(Debug, Serialize)]
pub struct UploadReport {
    pub file_name: String,
    pub rows_inserted: u64,
}

pub async fn connect(p: &dyn ConnectionProvider) -> Result<Client, ImportError> {
    let url = p.connection_string().map_err(ImportError::Credentials)?;
    // Nunca se propaga el error original: podría contener datos de la URL.
    let (client, conn) = tokio_postgres::connect(&url, NoTls)
        .await
        .map_err(|_| ImportError::Connect)?;
    tokio::spawn(async move {
        let _ = conn.await;
    });
    Ok(client)
}

fn db(e: tokio_postgres::Error) -> ImportError {
    ImportError::Db(e.as_db_error().map(|d| d.message().to_string()).unwrap_or_else(|| "fallo de E/S".into()))
}

/// Inserta el registro en `csv_file` y las filas en `metrics` en UNA transacción:
/// si algo falla no queda nada (sustituye al `delete from csv_file` del script).
pub async fn upload(client: &mut Client, parsed: &ParsedFile) -> Result<UploadReport, ImportError> {
    if parsed.has_errors() {
        return Err(ImportError::InvalidFile);
    }
    let tx = client.transaction().await.map_err(db)?;

    let exists = tx
        .query_opt("select 1 from csv_file where file_name = $1", &[&parsed.file_name])
        .await
        .map_err(db)?;
    if exists.is_some() {
        return Err(ImportError::Duplicate(parsed.file_name.clone()));
    }
    tx.execute(
        "insert into csv_file(file_name, inserted_date_time) values ($1, now())",
        &[&parsed.file_name],
    )
    .await
    .map_err(db)?;

    let sql = format!("COPY metrics({}) FROM STDIN WITH (FORMAT csv)", COLUMNS.join(", "));
    let sink = tx.copy_in(&sql).await.map_err(db)?;
    pin_mut!(sink);
    sink.send(Bytes::from(to_csv(parsed))).await.map_err(db)?;
    let rows_inserted = sink.finish().await.map_err(db)?;

    tx.commit().await.map_err(db)?;
    Ok(UploadReport { file_name: parsed.file_name.clone(), rows_inserted })
}
