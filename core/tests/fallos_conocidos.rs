//! Fallos que las pruebas destaparon y que aún no se han arreglado. Cada prueba describe el
//! comportamiento correcto y va marcada con `should_panic`: pasa mientras el fallo exista.
//! Al arreglar uno, `cargo test` fallará aquí: quita la marca (y muévela a su archivo).
mod common;

use common::{count, csv_row, db_url, fresh_db, line, Url, CSV_HEADER, DAY};
use iga_core::csv_input::parse_csv;
use iga_core::parser::parse;
use iga_core::queue::Queue;
use iga_core::sync::flush;
use iga_core::Resolution;

const NOW: &str = "2021-10-25 00:00:00";

/// `u32::parse` admite un «+»: «+1:00:00» pasa por una hora válida.
#[test]
#[should_panic(expected = "se aceptó una hora con signo")]
fn a_time_with_a_sign_is_not_a_time() {
    let text = format!("{}\n{}", line("2021-10-16", "00:00:00", &[]), line("2021-10-16", "+1:00:00", &[]));
    let file = parse("2021-10-16.txt", &text).unwrap();
    assert_eq!(file.error_count, 1, "se aceptó una hora con signo: {}", file.rows[1][0]);
}

/// Una línea cortada entre las cinco primeras hace que no se reconozca el «;».
#[test]
#[should_panic(expected = "se rechazó todo el archivo")]
fn one_broken_line_does_not_reject_a_semicolon_csv() {
    let good = csv_row("2021-10-16 00:00:00", "e1").replace(',', ";");
    let text = format!("{}\n{good}\n2021-10-16 00:00:05;e1\n", CSV_HEADER.replace(',', ";"));
    let files = parse_csv("x.csv", text.as_bytes())
        .unwrap_or_else(|r| panic!("se rechazó todo el archivo: {}", r.reason));
    assert_eq!((files[0].rows.len(), files[0].error_count), (1, 1));
}

/// Sin cabecera, una primera fila dañada se toma por la cabecera.
#[test]
#[should_panic(expected = "se rechazó todo el archivo")]
fn a_broken_first_row_does_not_reject_a_headerless_csv() {
    let text = format!("2021-1\u{1a}-16,e1\n{}\n", csv_row("2021-10-16 00:00:00", "e1"));
    let files = parse_csv("x.csv", text.as_bytes())
        .unwrap_or_else(|r| panic!("se rechazó todo el archivo: {}", r.reason));
    assert_eq!(files[0].rows.len(), 1);
}

/// El CSV redondea direcciones y duraciones con decimales; el txt las deja pasar y en
/// resolución original la BD rechaza el día entero.
#[tokio::test]
#[ignore]
#[should_panic(expected = "el día entero quedó sin subir")]
async fn a_decimal_direction_in_a_txt_does_not_block_the_whole_day() {
    fresh_db().await;
    let queue = Queue::open_in_memory().unwrap();
    let text = format!("{DAY}{}\n", line("2021-10-16", "01:00:00", &[("Dm", "21.5D")]));
    queue.enqueue(&parse("2021-10-16.txt", &text).unwrap()).unwrap();
    let report = flush(&queue, &Url(db_url()), Resolution::Original, NOW).await.unwrap();
    assert!(report.rows_inserted >= 720, "el día entero quedó sin subir: {:?}", report.failed);
}

/// Un día ya subido «Cada hora» que vuelve a pendiente (filas nuevas o «Reintentar») se envía
/// en «Original» encima de los resúmenes: quedan mezclados.
#[tokio::test]
#[ignore]
#[should_panic(expected = "se mezclaron las dos resoluciones")]
async fn original_does_not_add_readings_over_hourly_summaries() {
    let client = fresh_db().await;
    let queue = Queue::open_in_memory().unwrap();
    queue.enqueue(&parse("2021-10-16.txt", DAY).unwrap()).unwrap();
    flush(&queue, &Url(db_url()), Resolution::Hour, NOW).await.unwrap();
    queue.retry("2021-10-16.txt").unwrap();
    flush(&queue, &Url(db_url()), Resolution::Original, NOW).await.unwrap();
    let rows = count(&client, "select count(*) from metrics").await;
    assert_eq!(rows, 1, "se mezclaron las dos resoluciones: {rows} filas en la misma hora");
}
