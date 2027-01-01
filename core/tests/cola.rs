//! La cola local: estados, reintentos, persistencia y entrada de archivos.
mod common;

use common::{csv_row, row, temp_dir, CSV_HEADER, DAY};
use iga_core::ingest::{enqueue_bytes, enqueue_paths, EnqueueReport};
use iga_core::parser::parse;
use iga_core::queue::{Enqueued, Queue};
use iga_core::Resolution;

const NAME: &str = "2021-10-16.txt";

fn queue_with_day() -> Queue {
    let queue = Queue::open_in_memory().unwrap();
    queue.enqueue(&parse(NAME, DAY).unwrap()).unwrap();
    queue
}

#[test]
fn a_new_day_and_what_each_mark_changes() {
    let queue = queue_with_day();
    let item = &queue.list().unwrap()[0];
    assert_eq!((item.status.as_str(), item.source.as_str(), item.attempts, item.uploaded_at.as_str()), ("pending", "txt", 0, ""));

    queue.mark(NAME, "error", "sin tabla", 0, 0).unwrap();
    let item = &queue.list().unwrap()[0];
    assert_eq!((item.attempts, item.message.as_str(), item.uploaded_at.as_str()), (1, "sin tabla", ""));

    queue.retry(NAME).unwrap();
    let item = &queue.list().unwrap()[0];
    assert_eq!((item.status.as_str(), item.message.as_str(), item.attempts), ("pending", "", 1));

    queue.mark(NAME, "partial", "", 2, 1).unwrap();
    queue.mark(NAME, "uploaded", "", 3, 4).unwrap();
    // lo insertado se acumula; lo omitido es lo del último envío
    let item = &queue.list().unwrap()[0];
    assert_eq!((item.inserted, item.skipped, item.attempts), (5, 4, 3));
    assert!(!item.uploaded_at.is_empty());
    assert!(queue.pending(Resolution::Hour).unwrap().is_empty());
}

#[test]
fn removing_and_unknown_names() {
    let queue = queue_with_day();
    queue.remove("no-esta.txt").unwrap();
    queue.retry("no-esta.txt").unwrap();
    queue.mark("no-esta.txt", "uploaded", "", 1, 0).unwrap();
    assert_eq!(queue.list().unwrap().len(), 1);
    assert!(queue.load_rows("no-esta.txt").is_err());
    queue.remove(NAME).unwrap();
    assert!(queue.list().unwrap().is_empty() && queue.pending(Resolution::Hour).unwrap().is_empty());
}

#[test]
fn reloading_a_file_never_overwrites_a_reading() {
    let queue = queue_with_day();
    queue.mark(NAME, "uploaded", "", 1, 0).unwrap();
    // misma hora con otra temperatura: se queda la primera y el día sigue subido
    let changed = parse(NAME, &common::line("2021-10-16", "00:00:00", &[("Ta", "30.0C")])).unwrap();
    assert_eq!(queue.enqueue(&changed).unwrap(), Enqueued::Unchanged);
    assert_eq!(queue.load_rows(NAME).unwrap()[0][8], "27.3");
    assert_eq!(queue.list().unwrap()[0].status, "uploaded");
}

#[test]
fn the_queue_survives_closing_the_app() {
    let path = temp_dir("cola").join("queue.db");
    let queue = Queue::open(&path).unwrap();
    queue.enqueue(&parse(NAME, DAY).unwrap()).unwrap();
    queue.set_setting("auto_upload", "0").unwrap();
    drop(queue);
    let queue = Queue::open(&path).unwrap();
    assert_eq!(queue.list().unwrap()[0].rows, 720);
    assert_eq!(queue.setting("auto_upload").unwrap().as_deref(), Some("0"));
    assert_eq!(queue.setting("nada").unwrap(), None);
}

#[test]
fn a_damaged_store_is_reported_not_overwritten() {
    let path = temp_dir("rota").join("queue.db");
    std::fs::write(&path, [0x41u8; 4096]).unwrap();
    let error = Queue::open(&path).err().unwrap().to_string();
    assert!(error.starts_with("error en el almacén local"), "{error}");
    assert_eq!(std::fs::read(&path).unwrap().len(), 4096);
    assert!(Queue::open(std::path::Path::new("/no/existe/queue.db")).is_err());
}

#[test]
fn newest_day_first_in_the_list() {
    let queue = Queue::open_in_memory().unwrap();
    for date in ["2021-10-17", "2021-10-19", "2021-10-18"] {
        queue.enqueue(&parse(&format!("{date}.txt"), &common::line(date, "00:00:00", &[])).unwrap()).unwrap();
    }
    let dates: Vec<String> = queue.list().unwrap().into_iter().map(|i| i.date).collect();
    assert_eq!(dates, ["2021-10-19", "2021-10-18", "2021-10-17"]);
}

#[test]
fn any_mix_of_files_reports_each_one() {
    let queue = Queue::open_in_memory().unwrap();
    let dir = temp_dir("entrada");
    let csv = format!("{CSV_HEADER}\n{}\n{}\n", csv_row("2021-10-17 00:00:00", "e1"), csv_row("2021-10-18 00:00:00", "e1"));
    let files: [(&str, &[u8]); 5] = [
        (NAME, DAY.as_bytes()),
        ("Datos.CSV", csv.as_bytes()),
        ("foto.png", b"\x89PNG"),
        ("sin_extension", b"x"),
        ("2021-10-20.txt", b""),
    ];
    let mut paths: Vec<_> = files
        .iter()
        .map(|(name, bytes)| {
            std::fs::write(dir.join(name), bytes).unwrap();
            dir.join(name)
        })
        .collect();
    paths.push(dir.join("no-existe.txt"));
    paths.push(dir.clone()); // una carpeta soltada
    let report = enqueue_paths(&queue, &paths);
    let accepted: Vec<(&str, &str)> = report.accepted.iter().map(|a| (a.file_name.as_str(), a.outcome.as_str())).collect();
    assert_eq!(accepted, [(NAME, "added"), ("2021-10-17.txt", "added"), ("2021-10-18.txt", "added")]);
    assert_eq!(report.rejected.len(), 5);
    assert!(report.rejected.iter().all(|r| !r.reason.is_empty()));
    assert!(report.rejected[3].reason.starts_with("No se pudo leer el archivo"), "{}", report.rejected[3].reason);
    assert_eq!(queue.list().unwrap().len(), 3);

    let mut again = EnqueueReport::default();
    enqueue_bytes(&queue, NAME, DAY.as_bytes(), &mut again);
    let more = format!("{DAY}{}\n", common::line("2021-10-16", "01:00:00", &[]));
    enqueue_bytes(&queue, NAME, more.as_bytes(), &mut again);
    let seen: Vec<(&str, usize)> = again.accepted.iter().map(|a| (a.outcome.as_str(), a.new_rows)).collect();
    assert_eq!(seen, [("unchanged", 0), ("merged", 1)]);
}

#[test]
fn pending_by_state_and_resolution() {
    let queue = Queue::open_in_memory().unwrap();
    for (i, status) in ["pending", "partial", "uploaded", "duplicate", "error"].iter().enumerate() {
        let date = format!("2021-10-1{i}");
        let mut file = parse(NAME, DAY).unwrap();
        file.file_name = format!("{status}.txt");
        file.date = date;
        file.rows = vec![row("2021-10-16", "00:00:00", &[])];
        queue.enqueue(&file).unwrap();
        queue.mark(&file.file_name, status, "", 0, 0).unwrap();
    }
    assert_eq!(queue.pending(Resolution::Hour).unwrap(), ["pending.txt", "partial.txt", "error.txt"]);
    assert_eq!(queue.pending(Resolution::Original).unwrap(), ["pending.txt", "error.txt"]);
}
