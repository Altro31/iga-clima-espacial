//! Envío a Postgres, con todos sus fallos. Requiere `IGA_TEST_DATABASE_URL` (usuario con
//! permiso para crear roles y bases):
//! `cargo test -p iga-core -- --include-ignored --test-threads=1`.
mod common;

use common::{count, db_url, fresh_db, row, Url, DDL};
use iga_core::parser::parse;
use iga_core::queue::Queue;
use iga_core::sync::flush;
use iga_core::{connect, upload, ImportError, Resolution, Row};

const NOW: &str = "2021-10-25 00:00:00";
const D: &str = "2021-10-16";

fn enqueue(queue: &Queue, date: &str, lines: &[String]) -> String {
    let file = parse(&format!("{date}.txt"), &lines.join("\n")).unwrap();
    queue.enqueue(&file).unwrap();
    file.file_name
}

fn hour_of(date: &str, hour: u32, set: &[(&str, &str)]) -> String {
    common::line(date, &format!("{hour:02}:00:00"), set) + "\n" + &common::line(date, &format!("{hour:02}:59:55"), set)
}

fn state(queue: &Queue) -> Vec<(String, String)> {
    queue.list().unwrap().into_iter().rev().map(|i| (i.status, i.message)).collect()
}

/// La dirección de pruebas cambiando usuario o base.
fn url_with(user: Option<&str>, database: Option<&str>) -> String {
    let base = db_url();
    let (head, rest) = base.split_once("://").unwrap();
    let (auth, path) = rest.split_once('@').unwrap();
    let (host, db) = path.split_once('/').unwrap();
    format!("{head}://{}@{host}/{}", user.unwrap_or(auth), database.unwrap_or(db))
}

#[tokio::test]
async fn nothing_pending_does_not_even_connect() {
    let queue = Queue::open_in_memory().unwrap();
    let report = flush(&queue, &Url("no es una url".into()), Resolution::Hour, NOW).await.unwrap();
    assert!(report.uploaded.is_empty() && report.failed.is_empty() && report.rows_inserted == 0);
}

#[tokio::test]
async fn without_credentials_or_network_everything_stays_pending() {
    struct Missing;
    impl iga_core::ConnectionProvider for Missing {
        fn connection_string(&self) -> Result<String, String> {
            Err("falta IGA_DATABASE_URL".into())
        }
    }
    let queue = Queue::open_in_memory().unwrap();
    enqueue(&queue, D, &[hour_of(D, 0, &[])]);
    let error = flush(&queue, &Missing, Resolution::Hour, NOW).await.unwrap_err();
    assert!(matches!(&error, ImportError::Credentials(_)), "{error}");
    let unreachable = Url("postgresql://u:secreto@servidor.que.no.existe.invalid/d".into());
    let error = flush(&queue, &unreachable, Resolution::Hour, NOW).await.unwrap_err().to_string();
    assert!(error.contains("no se puede llegar") && !error.contains("secreto"), "{error}");
    assert_eq!(state(&queue), [("pending".into(), String::new())]);
    assert_eq!(queue.list().unwrap()[0].attempts, 0);
}

#[tokio::test]
async fn something_that_is_not_postgres() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        use std::io::{Read, Write};
        let (mut socket, _) = listener.accept().unwrap();
        let _ = socket.read(&mut [0; 512]);
        let _ = socket.write_all(b"HTTP/1.1 400 Bad Request\r\n\r\n");
    });
    let url = Url(format!("postgresql://u:secreto@127.0.0.1:{port}/d"));
    let error = connect(&url).await.unwrap_err().to_string();
    assert!(error.starts_with("no se pudo conectar") && !error.contains("secreto"), "{error}");
}

#[tokio::test]
#[ignore]
async fn the_server_says_no() {
    let admin = fresh_db().await;
    admin
        .batch_execute("drop role if exists iga_lleno; create role iga_lleno login password 'x' connection limit 0;")
        .await
        .unwrap();
    admin.batch_execute("drop database if exists iga_cerrada").await.unwrap();
    admin.batch_execute("create database iga_cerrada allow_connections false").await.unwrap();
    for (url, why) in [
        (url_with(None, Some("no_existe")), "no existe en el servidor"),
        (url_with(Some("nadie:secreto"), None), "usuario o la contraseña"),
        (url_with(Some("iga_lleno:x"), None), "demasiadas conexiones"),
        (url_with(None, Some("iga_cerrada")), "código 55000"),
    ] {
        let error = connect(&Url(url)).await.unwrap_err().to_string();
        assert!(error.contains(why) && !error.contains("secreto"), "{why}: {error}");
    }
    admin.batch_execute("drop database iga_cerrada").await.unwrap();
    admin.batch_execute("drop role iga_lleno").await.unwrap();
}

#[tokio::test]
#[ignore]
async fn no_rows_and_rows_already_there() {
    let mut client = fresh_db().await;
    let empty = upload(&mut client, "x.txt", &[], Resolution::Hour).await;
    assert!(matches!(empty, Err(ImportError::NothingToUpload)));
    // repetidas dentro del mismo envío: entran una vez
    let rows: Vec<Row> = vec![row(D, "00:00:00", &[]), row(D, "00:00:00", &[])];
    let report = upload(&mut client, "2021-10-16.txt", &rows, Resolution::Original).await.unwrap();
    assert_eq!((report.rows_inserted, report.rows_skipped), (1, 1));
    // el mismo instante de otro día no cuenta como repetido
    let next = vec![row("2021-10-17", "00:00:00", &[])];
    assert_eq!(upload(&mut client, "2021-10-17.txt", &next, Resolution::Hour).await.unwrap().rows_inserted, 1);
}

#[tokio::test]
#[ignore]
async fn two_computers_sending_the_same_day_at_once() {
    let mut first = fresh_db().await;
    let mut second = connect(&Url(db_url())).await.unwrap();
    let rows = parse("2021-10-16.txt", common::DAY).unwrap().rows;
    let (a, b) = tokio::join!(
        upload(&mut first, "2021-10-16.txt", &rows, Resolution::Original),
        upload(&mut second, "2021-10-16.txt", &rows, Resolution::Original),
    );
    assert_eq!(a.unwrap().rows_inserted + b.unwrap().rows_inserted, 720);
    assert_eq!(count(&first, "select count(*) from metrics").await, 720);
    assert_eq!(count(&first, "select count(*) from csv_file").await, 1);
}

#[tokio::test]
#[ignore]
async fn the_connection_dies_before_sending() {
    let mut client = fresh_db().await;
    let admin = connect(&Url(db_url())).await.unwrap();
    let pid: i32 = client.query_one("select pg_backend_pid()", &[]).await.unwrap().get(0);
    admin.execute("select pg_terminate_backend($1)", &[&pid]).await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let rows = vec![row(D, "00:00:00", &[])];
    let error = upload(&mut client, "2021-10-16.txt", &rows, Resolution::Original).await.unwrap_err();
    assert!(matches!(error, ImportError::Db(_)), "{error}");
    assert_eq!(count(&admin, "select count(*) from metrics").await, 0);
}

#[tokio::test]
#[ignore]
async fn a_day_that_fails_does_not_stop_the_others() {
    let client = fresh_db().await;
    client.batch_execute("alter table metrics add constraint sin_calor check (temperature < 50)").await.unwrap();
    let queue = Queue::open_in_memory().unwrap();
    enqueue(&queue, "2021-10-16", &[hour_of("2021-10-16", 0, &[])]);
    enqueue(&queue, "2021-10-17", &[hour_of("2021-10-17", 0, &[("Ta", "60.0C")])]);
    enqueue(&queue, "2021-10-18", &[hour_of("2021-10-18", 0, &[])]);
    let report = flush(&queue, &Url(db_url()), Resolution::Hour, NOW).await.unwrap();
    assert_eq!(report.uploaded, ["2021-10-16.txt", "2021-10-18.txt"]);
    assert_eq!((report.failed.len(), report.rows_inserted), (1, 2));
    assert!(report.failed[0].1.contains("sin_calor"), "{:?}", report.failed);
    let states = state(&queue);
    assert_eq!((states[0].0.as_str(), states[1].0.as_str(), states[2].0.as_str()), ("uploaded", "error", "uploaded"));
    // nada del día que falló, ni su registro
    assert_eq!(count(&client, "select count(*) from csv_file").await, 2);
}

#[tokio::test]
#[ignore]
async fn messages_for_each_outcome() {
    let client = fresh_db().await;
    let queue = Queue::open_in_memory().unwrap();
    let send = || async { flush(&queue, &Url(db_url()), Resolution::Hour, NOW).await.unwrap() };

    // una hora entera y otra a medias del día en curso
    let today = "2021-10-25";
    enqueue(&queue, today, &[hour_of(today, 0, &[]), common::line(today, "01:00:00", &[])]);
    let now = "2021-10-25 01:30:00";
    let report = flush(&queue, &Url(db_url()), Resolution::Hour, now).await.unwrap();
    assert_eq!((report.rows_inserted, report.uploaded.len()), (1, 1));
    assert_eq!(state(&queue), [("partial".into(), "Subido; falta completar una hora.".into())]);
    // reintento sin nada nuevo: no cuenta como envío
    let report = flush(&queue, &Url(db_url()), Resolution::Hour, now).await.unwrap();
    assert_eq!((report.rows_inserted, report.uploaded.len()), (0, 0));

    // solo una hora a medias: ni se intenta subir
    queue.remove("2021-10-25.txt").unwrap();
    enqueue(&queue, today, &[common::line(today, "02:00:00", &[])]);
    flush(&queue, &Url(db_url()), Resolution::Hour, "2021-10-25 02:10:00").await.unwrap();
    assert_eq!(state(&queue), [("partial".into(), "Esperando a que se complete la hora.".into())]);
    queue.remove("2021-10-25.txt").unwrap();

    enqueue(&queue, D, &[hour_of(D, 0, &[])]);
    send().await;
    // una hora más: la que ya estaba se cuenta
    enqueue(&queue, D, &[hour_of(D, 1, &[])]);
    send().await;
    assert_eq!(state(&queue), [("uploaded".into(), "1 filas ya existían y no se repitieron.".into())]);
    // quitar y volver a cargar lo mismo
    queue.remove("2021-10-16.txt").unwrap();
    enqueue(&queue, D, &[hour_of(D, 0, &[]), hour_of(D, 1, &[])]);
    let report = send().await;
    assert_eq!((report.rows_inserted, report.uploaded.len()), (0, 1));
    assert_eq!(state(&queue), [("duplicate".into(), "Todo esto ya estaba en la base de datos.".into())]);
    // reintentar un duplicado no repite filas
    queue.retry("2021-10-16.txt").unwrap();
    send().await;
    assert_eq!(count(&client, "select count(*) from metrics where date_time < '2021-10-17'").await, 2);
}

#[tokio::test]
#[ignore]
async fn the_tables_are_missing_then_appear() {
    let client = fresh_db().await;
    client.batch_execute("drop table metrics; drop table csv_file").await.unwrap();
    let queue = Queue::open_in_memory().unwrap();
    enqueue(&queue, D, &[hour_of(D, 0, &[])]);
    let report = flush(&queue, &Url(db_url()), Resolution::Original, NOW).await.unwrap();
    assert_eq!(report.failed.len(), 1);
    client.batch_execute(DDL).await.unwrap();
    let report = flush(&queue, &Url(db_url()), Resolution::Original, NOW).await.unwrap();
    assert_eq!(report.rows_inserted, 2);
}

#[tokio::test]
#[ignore]
async fn a_decimal_direction_in_a_txt_does_not_block_the_whole_day() {
    fresh_db().await;
    let queue = Queue::open_in_memory().unwrap();
    enqueue(&queue, D, &[common::DAY.to_string(), common::line(D, "01:00:00", &[("Dm", "21.5D")])]);
    let report = flush(&queue, &Url(db_url()), Resolution::Original, NOW).await.unwrap();
    assert_eq!((report.rows_inserted, report.failed.len()), (721, 0), "{:?}", report.failed);
}

#[tokio::test]
#[ignore]
async fn original_does_not_add_readings_over_hourly_summaries() {
    let client = fresh_db().await;
    let queue = Queue::open_in_memory().unwrap();
    let send = |resolution| {
        let queue = &queue;
        async move { flush(queue, &Url(db_url()), resolution, NOW).await.unwrap() }
    };
    let rows = || count(&client, "select count(*) from metrics");
    let name = enqueue(&queue, D, &[common::DAY.to_string()]);
    send(Resolution::Hour).await;
    // reintentar, llegar filas nuevas o quitar y volver a cargar: nada de eso mezcla
    queue.retry(&name).unwrap();
    send(Resolution::Original).await;
    enqueue(&queue, D, &[common::line(D, "01:00:00", &[])]);
    send(Resolution::Original).await;
    queue.remove(&name).unwrap();
    enqueue(&queue, D, &[common::DAY.to_string()]);
    send(Resolution::Original).await;
    assert_eq!(rows().await, 1);
    assert!(queue.pending(Resolution::Original).unwrap().is_empty() && queue.list().unwrap()[0].hourly);
    // con «Cada hora» sí se envía
    assert_eq!(queue.pending(Resolution::Hour).unwrap(), [name.as_str()]);
}

#[tokio::test]
#[ignore]
async fn a_day_sent_original_can_keep_growing_in_original() {
    fresh_db().await;
    let queue = Queue::open_in_memory().unwrap();
    enqueue(&queue, D, &[common::line(D, "00:00:00", &[])]);
    flush(&queue, &Url(db_url()), Resolution::Original, NOW).await.unwrap();
    enqueue(&queue, D, &[common::line(D, "00:00:05", &[])]);
    let report = flush(&queue, &Url(db_url()), Resolution::Original, NOW).await.unwrap();
    assert_eq!((report.rows_inserted, queue.list().unwrap()[0].hourly), (1, false));
}
