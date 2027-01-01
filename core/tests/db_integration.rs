//! Requiere Postgres: `IGA_TEST_DATABASE_URL=postgresql://… cargo test -p iga-core -- --ignored`
use iga_core::{aggregate_hourly, connect, parser::parse, queue::Queue, sync::flush, upload, ConnectionProvider, ImportError, Resolution};

struct Url(String);
impl ConnectionProvider for Url {
    fn connection_string(&self) -> Result<String, String> { Ok(self.0.clone()) }
}
fn url() -> String { std::env::var("IGA_TEST_DATABASE_URL").expect("IGA_TEST_DATABASE_URL") }

const DDL: &str = "
drop table if exists metrics; drop table if exists csv_file;
create table csv_file(id serial primary key, file_name text, inserted_date_time timestamptz);
create table metrics(date_time timestamp, id_station text, wind_min_dir int, wind_ave_dir int, wind_max_dir int,
 wind_min_speed real, wind_ave_speed real, wind_max_speed real, temperature real, humidity real, pressure real,
 rain_accum real, rain_duration int, rain_intensity real, hail_accum real, hail_duration int, hail_intensity real, file_name text);";

fn day() -> iga_core::ParsedFile {
    parse("2021-10-16.txt", include_str!("fixtures/2021-10-16.txt")).unwrap()
}
async fn count(c: &tokio_postgres::Client, sql: &str) -> i64 { c.query_one(sql, &[]).await.unwrap().get(0) }

#[tokio::test]
#[ignore]
async fn upload_dedupe_and_rollback() {
    let mut c = connect(&Url(url())).await.unwrap();
    c.batch_execute(DDL).await.unwrap();
    let d = day();

    // crudo: 720 filas; reenviar -> todo omitido; solape parcial -> solo lo nuevo
    let r = upload(&mut c, &d.file_name, &d.rows[..400], Resolution::Original).await.unwrap();
    assert_eq!((r.rows_inserted, r.rows_skipped), (400, 0));
    let r = upload(&mut c, &d.file_name, &d.rows, Resolution::Original).await.unwrap();
    assert_eq!((r.rows_inserted, r.rows_skipped), (320, 400));
    let r = upload(&mut c, &d.file_name, &d.rows, Resolution::Original).await.unwrap();
    assert_eq!((r.rows_inserted, r.rows_skipped), (0, 720));
    assert_eq!(count(&c, "select count(*) from metrics").await, 720);
    assert_eq!(count(&c, "select count(*) from csv_file").await, 1, "se registra una sola vez");

    // horario: la hora ya tenía datos crudos -> no se mezcla
    let h = aggregate_hourly(&d.rows, "2021-10-17 00:00:00").rows;
    let r = upload(&mut c, &d.file_name, &h, Resolution::Hour).await.unwrap();
    assert_eq!((r.rows_inserted, r.rows_skipped), (0, 1));

    // fallo a mitad: valor que no cabe en la columna int -> no queda nada
    c.batch_execute("truncate metrics; truncate csv_file;").await.unwrap();
    let mut bad = d.clone();
    bad.file_name = "2021-10-17.txt".into();
    for r in bad.rows.iter_mut() { r[0] = r[0].replace("2021-10-16", "2021-10-17"); }
    bad.rows[10][2] = "12.5".into();
    assert!(matches!(upload(&mut c, &bad.file_name, &bad.rows, Resolution::Original).await, Err(ImportError::Db(_))));
    assert_eq!(count(&c, "select count(*) from csv_file").await, 0);
    assert_eq!(count(&c, "select count(*) from metrics").await, 0);
}

#[tokio::test]
#[ignore]
async fn offline_queue_flushes_in_order_when_db_returns() {
    let mut c = connect(&Url(url())).await.unwrap();
    c.batch_execute(DDL).await.unwrap();
    let q = Queue::open_in_memory().unwrap();
    for date in ["2021-10-18", "2021-10-16", "2021-10-17"] {
        let mut p = day();
        p.file_name = format!("{date}.txt");
        p.date = date.into();
        for r in p.rows.iter_mut() { r[0] = r[0].replace("2021-10-16", date); r[17] = p.file_name.clone(); }
        q.enqueue(&p).unwrap();
    }
    // BD caída: puerto cerrado -> todo sigue pendiente
    let down = Url("postgresql://postgres@127.0.0.1:1/postgres".into());
    assert!(matches!(flush(&q, &down, Resolution::Hour, "2021-10-19 08:00:00").await, Err(ImportError::Connect(_))));
    assert_eq!(q.pending(Resolution::Hour).unwrap().len(), 3);
    // vuelve la BD
    let rep = flush(&q, &Url(url()), Resolution::Hour, "2021-10-19 08:00:00").await.unwrap();
    assert_eq!(rep.uploaded, ["2021-10-16.txt", "2021-10-17.txt", "2021-10-18.txt"]);
    assert_eq!(rep.rows_inserted, 3);
    assert!(q.pending(Resolution::Hour).unwrap().is_empty());
    assert_eq!(count(&c, "select count(*) from metrics").await, 3);
    // segunda pasada: nada pendiente; reencolar lo mismo no cambia nada
    assert!(flush(&q, &Url(url()), Resolution::Hour, "2021-10-19 08:00:00").await.unwrap().uploaded.is_empty());
    // hora en curso: no se sube hasta que termina
    let q2 = Queue::open_in_memory().unwrap();
    q2.enqueue(&day()).unwrap();
    c.batch_execute("truncate metrics").await.unwrap();
    let rep = flush(&q2, &Url(url()), Resolution::Hour, "2021-10-16 00:30:00").await.unwrap();
    assert_eq!(rep.rows_inserted, 0);
    assert_eq!(q2.list().unwrap()[0].status, "partial");
}

#[tokio::test]
#[ignore]
async fn half_hour_is_sent_once_and_complete() {
    let c = connect(&Url(url())).await.unwrap();
    c.batch_execute(DDL).await.unwrap();
    let full = day(); // 00:00:00 – 00:59:55
    let mut half = full.clone();
    half.rows.truncate(360);

    // llega a medias: no se sube; al llegar el resto sube la hora entera
    let q = Queue::open_in_memory().unwrap();
    q.enqueue(&half).unwrap();
    let rep = flush(&q, &Url(url()), Resolution::Hour, "2021-10-16 05:00:00").await.unwrap();
    assert_eq!((rep.rows_inserted, rep.uploaded.len()), (0, 0));
    assert_eq!(q.list().unwrap()[0].status, "partial");
    q.enqueue(&full).unwrap();
    assert_eq!(flush(&q, &Url(url()), Resolution::Hour, "2021-10-16 05:00:00").await.unwrap().rows_inserted, 1);
    let want: f32 = aggregate_hourly(&full.rows, "2021-10-17 00:00:00").rows[0][8].parse().unwrap();
    let got: f32 = c.query_one("select temperature from metrics", &[]).await.unwrap().get(0);
    assert_eq!(got, want);

    // el archivo no vuelve a cambiar: el parcial sale solo al pasar el día
    c.batch_execute("truncate metrics").await.unwrap();
    let q = Queue::open_in_memory().unwrap();
    q.enqueue(&half).unwrap();
    flush(&q, &Url(url()), Resolution::Hour, "2021-10-16 05:00:00").await.unwrap();
    assert_eq!(flush(&q, &Url(url()), Resolution::Hour, "2021-10-17 08:00:00").await.unwrap().rows_inserted, 1);
    assert_eq!(q.list().unwrap()[0].status, "uploaded");
}

#[tokio::test]
#[ignore]
async fn two_stations_dedupe_apart_and_errors_go_again() {
    let mut c = connect(&Url(url())).await.unwrap();
    c.batch_execute(DDL).await.unwrap();
    let mut d = day();
    d.rows.truncate(2);
    upload(&mut c, &d.file_name, &d.rows, Resolution::Original).await.unwrap();
    let mut other = d.rows.clone();
    other.iter_mut().for_each(|r| r[1] = "otra".into());
    d.rows.extend(other);
    let r = upload(&mut c, &d.file_name, &d.rows, Resolution::Original).await.unwrap();
    assert_eq!((r.rows_inserted, r.rows_skipped), (2, 2));

    // falla la subida (no hay tabla); al arreglarse, el siguiente envío la recoge solo
    let q = Queue::open_in_memory().unwrap();
    q.enqueue(&day()).unwrap();
    c.batch_execute("drop table metrics").await.unwrap();
    let rep = flush(&q, &Url(url()), Resolution::Hour, "2021-10-19 08:00:00").await.unwrap();
    assert_eq!(rep.failed.len(), 1);
    c.batch_execute(DDL).await.unwrap();
    let rep = flush(&q, &Url(url()), Resolution::Hour, "2021-10-19 08:00:00").await.unwrap();
    assert_eq!(rep.rows_inserted, 1);
    assert_eq!(q.list().unwrap()[0].status, "uploaded");
}
