//! Requiere Postgres: `IGA_TEST_DATABASE_URL=postgresql://… cargo test -p iga-core -- --ignored`
use iga_core::{connect, parse, upload, ConnectionProvider, ImportError};

struct Env;
impl ConnectionProvider for Env {
    fn connection_string(&self) -> Result<String, String> {
        std::env::var("IGA_TEST_DATABASE_URL").map_err(|e| e.to_string())
    }
}
const DDL: &str = "
drop table if exists metrics; drop table if exists csv_file;
create table csv_file(id serial primary key, file_name text unique, inserted_date_time timestamptz);
create table metrics(date_time timestamp, id_station text, wind_min_dir int, wind_ave_dir int, wind_max_dir int,
 wind_min_speed real, wind_ave_speed real, wind_max_speed real, temperature real, humidity real, pressure real,
 rain_accum real, rain_duration int, rain_intensity real, hail_accum real, hail_duration int, hail_intensity real, file_name text);";

#[tokio::test]
#[ignore]
async fn upload_duplicate_and_rollback() {
    let mut c = connect(&Env).await.unwrap();
    c.batch_execute(DDL).await.unwrap();
    let good = parse("2024-03-05.txt", include_str!("fixtures/2024-03-05.txt")).unwrap();
    assert_eq!(upload(&mut c, &good).await.unwrap().rows_inserted, 3);
    assert!(matches!(upload(&mut c, &good).await, Err(ImportError::Duplicate(_))));

    // Fila con valor no numérico en una columna int: el COPY falla y debe revertirse csv_file.
    let bad = parse("2024-03-06.txt", "2024-03-06,00:00:00,S=1,Dn=x.5D,Dm=1D,Dx=1D,Sn=1M,Sm=1M,Sx=1M,Ta=1C,Ua=1P,Pa=1H,Rc=1M,Rd=1s,Ri=1M,Hc=1M,Hd=1s,Hi=1M\n").unwrap();
    assert!(upload(&mut c, &bad).await.is_err());
    let n: i64 = c.query_one("select count(*) from csv_file where file_name='2024-03-06.txt'", &[]).await.unwrap().get(0);
    assert_eq!(n, 0, "csv_file debe quedar sin registro tras el fallo");
}
