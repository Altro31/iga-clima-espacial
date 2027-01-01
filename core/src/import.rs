use crate::aggregate::Resolution;
use crate::model::{Row, COLUMNS};
use crate::parser::rows_to_csv;
use bytes::Bytes;
use futures_util::{pin_mut, SinkExt};
use serde::Serialize;
use std::collections::HashSet;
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
    #[error("no hay filas válidas que subir")]
    NothingToUpload,
    #[error("error de base de datos: {0}")]
    Db(String),
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct UploadReport {
    pub file_name: String,
    pub rows_inserted: u64,
    /// Filas que ya estaban en la BD y por eso no se repiten.
    pub rows_skipped: u64,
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
    ImportError::Db(e.as_db_error().map(|d| d.message().to_string()).unwrap_or_else(|| "fallo de comunicación".into()))
}

/// Sube las filas de un día en UNA transacción:
/// 1. bloquea otras subidas (advisory lock);
/// 2. descarta lo que ya está en `metrics` (misma estación y fecha-hora; con
///    resolución horaria, cualquier hora que ya tenga datos);
/// 3. registra el archivo en `csv_file` (si no estaba) y copia las filas nuevas.
/// Si algo falla no queda nada.
pub async fn upload(
    client: &mut Client,
    file_name: &str,
    rows: &[Row],
    resolution: Resolution,
) -> Result<UploadReport, ImportError> {
    if rows.is_empty() {
        return Err(ImportError::NothingToUpload);
    }
    let day = &rows[0][0][..10];
    let station = &rows[0][1];
    let tx = client.transaction().await.map_err(db)?;
    tx.execute("select pg_advisory_xact_lock(727274)", &[]).await.map_err(db)?;

    let existing = tx
        .query(
            "select to_char(date_time::timestamp, 'YYYY-MM-DD HH24:MI:SS') from metrics \
             where id_station = $1 and date_time::timestamp >= $2::text::timestamp \
               and date_time::timestamp < ($2::text::timestamp + interval '1 day')",
            &[station, &format!("{day} 00:00:00")],
        )
        .await
        .map_err(db)?;
    let exact: HashSet<String> = existing.iter().map(|r| r.get::<_, String>(0)).collect();
    let hours: HashSet<String> = exact.iter().map(|t| t[..13].to_string()).collect();

    let mut seen = HashSet::new();
    let fresh: Vec<Row> = rows
        .iter()
        .filter(|r| {
            let dup = match resolution {
                Resolution::Original => exact.contains(&r[0]),
                Resolution::Hour => hours.contains(&r[0][..13]),
            };
            !dup && seen.insert(r[0].clone())
        })
        .cloned()
        .collect();
    let skipped = (rows.len() - fresh.len()) as u64;
    if fresh.is_empty() {
        return Ok(UploadReport { file_name: file_name.into(), rows_inserted: 0, rows_skipped: skipped });
    }

    tx.execute(
        "insert into csv_file(file_name, inserted_date_time) \
         select $1::text, now() where not exists (select 1 from csv_file where file_name = $1::text)",
        &[&file_name],
    )
    .await
    .map_err(db)?;

    let sql = format!("COPY metrics({}) FROM STDIN WITH (FORMAT csv)", COLUMNS.join(", "));
    let sink = tx.copy_in(&sql).await.map_err(db)?;
    pin_mut!(sink);
    sink.send(Bytes::from(rows_to_csv(&fresh))).await.map_err(db)?;
    let inserted = sink.finish().await.map_err(db)?;
    tx.commit().await.map_err(db)?;
    Ok(UploadReport { file_name: file_name.into(), rows_inserted: inserted, rows_skipped: skipped })
}
