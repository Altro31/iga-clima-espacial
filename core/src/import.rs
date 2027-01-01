use crate::aggregate::Resolution;
use crate::model::{Row, COLUMNS};
use crate::parser::rows_to_csv;
use bytes::Bytes;
use futures_util::{pin_mut, SinkExt};
use serde::Serialize;
use std::collections::HashSet;
use std::error::Error as _;
use std::time::Duration;
use tokio_postgres::{Client, Config, NoTls};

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
    #[error("no se pudo conectar a la base de datos: {0}")]
    Connect(String),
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

/// Tope para conectar (red, saludo y autenticación).
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

pub async fn connect(p: &dyn ConnectionProvider) -> Result<Client, ImportError> {
    connect_within(p, CONNECT_TIMEOUT).await
}

/// El motivo en palabras propias. Nunca se propaga el texto original: podría contener datos de la URL.
fn reason(e: &tokio_postgres::Error) -> String {
    if let Some(code) = e.code() {
        return match code.code() {
            "28P01" | "28000" => "el servidor rechazó el usuario o la contraseña".into(),
            "3D000" => "la base de datos indicada no existe en el servidor".into(),
            "53300" => "el servidor tiene demasiadas conexiones abiertas".into(),
            other => format!("el servidor rechazó la conexión (código {other})"),
        };
    }
    match e.source().and_then(|s| s.downcast_ref::<std::io::Error>()).map(std::io::Error::kind) {
        Some(std::io::ErrorKind::ConnectionRefused) => "no hay ninguna base de datos escuchando en esa dirección y puerto",
        Some(_) => "no se puede llegar al servidor (revisa la red y la dirección)",
        None => "falló el saludo con el servidor (revisa cómo está escrita la dirección)",
    }
    .into()
}

async fn connect_within(p: &dyn ConnectionProvider, limit: Duration) -> Result<Client, ImportError> {
    let url = p.connection_string().map_err(ImportError::Credentials)?;
    let config: Config = url.parse().map_err(|_| ImportError::Connect("la dirección de la base de datos está mal escrita".into()))?;
    let (client, conn) = tokio::time::timeout(limit, config.connect(NoTls))
        .await
        .map_err(|_| ImportError::Connect(format!("el servidor no respondió en {} s", limit.as_secs())))?
        .map_err(|e| ImportError::Connect(reason(&e)))?;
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
    let stations: Vec<String> = rows.iter().map(|r| r[1].clone()).collect::<HashSet<_>>().into_iter().collect();
    let tx = client.transaction().await.map_err(db)?;
    tx.execute("select pg_advisory_xact_lock(727274)", &[]).await.map_err(db)?;

    let existing = tx
        .query(
            "select id_station::text, to_char(date_time::timestamp, 'YYYY-MM-DD HH24:MI:SS') from metrics \
             where id_station = any($1) and date_time::timestamp >= $2::text::timestamp \
               and date_time::timestamp < ($2::text::timestamp + interval '1 day')",
            &[&stations, &format!("{day} 00:00:00")],
        )
        .await
        .map_err(db)?;
    let exact: HashSet<(String, String)> = existing.iter().map(|r| (r.get(0), r.get(1))).collect();
    let hours: HashSet<(String, String)> = exact.iter().map(|(s, t)| (s.clone(), t[..13].to_string())).collect();

    let mut seen = HashSet::new();
    let fresh: Vec<Row> = rows
        .iter()
        .filter(|r| {
            let dup = match resolution {
                Resolution::Original => exact.contains(&(r[1].clone(), r[0].clone())),
                Resolution::Hour => hours.contains(&(r[1].clone(), r[0][..13].to_string())),
            };
            !dup && seen.insert((r[1].clone(), r[0].clone()))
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

#[cfg(test)]
mod tests {
    use super::*;

    struct Url(String);
    impl ConnectionProvider for Url {
        fn connection_string(&self) -> Result<String, String> {
            Ok(self.0.clone())
        }
    }

    async fn why(url: &str) -> String {
        connect_within(&Url(url.into()), Duration::from_secs(1)).await.unwrap_err().to_string()
    }

    #[tokio::test]
    async fn says_why_it_cannot_connect_without_leaking_the_url() {
        // un servidor que acepta la conexión TCP y nunca contesta
        let mute = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = mute.local_addr().unwrap().port();
        assert!(why(&format!("postgresql://u:secreto@127.0.0.1:{port}/d")).await.ends_with("no respondió en 1 s"));
        assert!(why("postgresql://u:secreto@127.0.0.1:1/d").await.contains("escuchando"));
        let bad = why("esto no es una url secreto").await;
        assert!(bad.contains("mal escrita") && !bad.contains("secreto"), "{bad}");
    }
}
