//! Datos y utilidades que comparten las pruebas de integración del núcleo.
#![allow(dead_code)] // cada archivo de pruebas usa solo una parte

use iga_core::{ConnectionProvider, Row};

pub const DAY: &str = include_str!("../fixtures/2021-10-16.txt");

const VALUES: [(&str, &str); 15] = [
    ("Dn", "021D"), ("Dm", "080D"), ("Dx", "108D"), ("Sn", "0.2M"), ("Sm", "0.4M"), ("Sx", "0.6M"),
    ("Ta", "27.3C"), ("Ua", "76.7P"), ("Pa", "1.0094B"), ("Rc", "0.00M"), ("Rd", "0s"), ("Ri", "0.0M"),
    ("Hc", "0.0M"), ("Hd", "0s"), ("Hi", "0.0M"),
];

/// Una línea del txt de la estación; `set` cambia el valor (con su unidad) de algunas claves.
pub fn line(date: &str, time: &str, set: &[(&str, &str)]) -> String {
    let fields: Vec<String> = VALUES
        .iter()
        .map(|(key, value)| format!("{key}={}", set.iter().find(|(k, _)| k == key).map_or(*value, |(_, v)| *v)))
        .collect();
    format!("{date},{time},0R0,{}", fields.join(","))
}

/// La fila normalizada de esa línea.
pub fn row(date: &str, time: &str, set: &[(&str, &str)]) -> Row {
    iga_core::parser::parse(&format!("{date}.txt"), &line(date, time, set)).unwrap().rows.remove(0)
}

pub const CSV_HEADER: &str =
    "date_time,id_station,Dn,Dm,Dx,Sn,Sm,Sx,Ta,Ua,Pa,Rc,Rd,Ri,Hc,Hd,Hi";
pub const CSV_VALUES: &str = "021,080,108,0.2,0.4,0.6,27.3,76.7,1.0094,0.00,0,0.0,0.0,0,0.0";

/// Una fila CSV con la fecha y la estación dadas y valores válidos.
pub fn csv_row(date_time: &str, station: &str) -> String {
    format!("{date_time},{station},{CSV_VALUES}")
}

pub struct Url(pub String);
impl ConnectionProvider for Url {
    fn connection_string(&self) -> Result<String, String> {
        Ok(self.0.clone())
    }
}

pub fn db_url() -> String {
    std::env::var("IGA_TEST_DATABASE_URL").expect("IGA_TEST_DATABASE_URL")
}

pub const DDL: &str = "
drop table if exists metrics; drop table if exists csv_file;
create table csv_file(id serial primary key, file_name text, inserted_date_time timestamptz);
create table metrics(date_time timestamp, id_station text, wind_min_dir int, wind_ave_dir int, wind_max_dir int,
 wind_min_speed real, wind_ave_speed real, wind_max_speed real, temperature real, humidity real, pressure real,
 rain_accum real, rain_duration int, rain_intensity real, hail_accum real, hail_duration int, hail_intensity real, file_name text);";

/// Conexión a la base de pruebas con las tablas recién creadas.
pub async fn fresh_db() -> tokio_postgres::Client {
    let client = iga_core::connect(&Url(db_url())).await.unwrap();
    client.batch_execute(DDL).await.unwrap();
    client
}

pub async fn count(client: &tokio_postgres::Client, sql: &str) -> i64 {
    client.query_one(sql, &[]).await.unwrap().get(0)
}

/// Carpeta temporal propia de una prueba.
pub fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("iga-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
