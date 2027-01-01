//! Resumen por hora, vista previa, CSV de salida y ajustes.
mod common;

use common::{row, temp_dir, DAY};
use iga_core::aggregate::circular_mean;
use iga_core::model::ParsedFile;
use iga_core::output::{output_rows, preview, write_csv};
use iga_core::parser::parse;
use iga_core::queue::Queue;
use iga_core::settings::Settings;
use iga_core::{aggregate_hourly, Resolution};

const D: &str = "2021-10-16";
const LATER: &str = "2021-10-20 00:00:00";

fn queued(rows: Vec<iga_core::Row>) -> (Queue, String) {
    let queue = Queue::open_in_memory().unwrap();
    let file = ParsedFile { rows, ..parse("2021-10-16.txt", DAY).unwrap() };
    queue.enqueue(&file).unwrap();
    (queue, file.file_name)
}

#[test]
fn each_measure_is_summarized_its_own_way() {
    let rows = vec![
        row(D, "00:00:00", &[("Dn", "350D"), ("Dm", "350D"), ("Dx", "350D"), ("Sn", "1.0M"), ("Sm", "1.0M"), ("Sx", "1.0M"),
            ("Ta", "-1.0C"), ("Rc", "0.10M"), ("Rd", "10s"), ("Hc", "0.5M"), ("Hd", "3s"), ("Ri", "2.0M")]),
        row(D, "00:00:05", &[("Dn", "010D"), ("Dm", "010D"), ("Dx", "010D"), ("Sn", "3.0M"), ("Sm", "3.0M"), ("Sx", "3.0M"),
            ("Ta", "-3.0C"), ("Rc", "0.20M"), ("Rd", "20s"), ("Hc", "0.5M"), ("Hd", "4s"), ("Ri", "4.0M")]),
    ];
    let hour = aggregate_hourly(&rows, LATER).rows.remove(0);
    // dirección mín/máx numéricas; media circular: entre 350° y 10° da el norte, no 180°
    assert_eq!((hour[2].as_str(), hour[4].as_str()), ("010", "350"));
    assert!(["000", "360"].contains(&hour[3].as_str()), "{}", hour[3]);
    // velocidad mín, media y máx
    assert_eq!((hour[5].as_str(), hour[6].as_str(), hour[7].as_str()), ("1.0", "2.0", "3.0"));
    assert_eq!(hour[8], "-2.0");
    // lluvia y granizo se suman; la intensidad se promedia
    assert_eq!((hour[11].as_str(), hour[12].as_str(), hour[13].as_str()), ("0.30", "30", "3.0"));
    assert_eq!((hour[14].as_str(), hour[15].as_str()), ("1.0", "7"));
    assert_eq!((hour[0].as_str(), hour[17].as_str()), ("2021-10-16 00:00:00", "2021-10-16.txt"));
}

#[test]
fn circular_mean_stays_in_range() {
    for angles in [[0.0, 0.0], [359.0, 359.0], [360.0, 360.0], [90.0, 270.0], [0.0, 180.0]] {
        let mean = circular_mean(&angles);
        assert!((0.0..=360.0).contains(&mean), "{angles:?} -> {mean}");
    }
}

#[test]
fn which_hours_are_ready() {
    let half = vec![row(D, "10:00:00", &[]), row(D, "10:00:05", &[])];
    // hora en curso, hora futura (reloj de la estación adelantado) y hora pasada a medias
    for now in ["2021-10-16 10:30:00", "2021-10-16 09:00:00", "2021-10-16 23:00:00"] {
        let out = aggregate_hourly(&half, now);
        assert!(out.rows.is_empty() && out.open_hour.as_deref() == Some("2021-10-16 10"), "{now}");
    }
    // al día siguiente ya no va a llegar más
    assert_eq!(aggregate_hourly(&half, "2021-10-17 00:00:00").rows.len(), 1);
    // llega al final de la hora
    let full = vec![row(D, "10:59:50", &[]), row(D, "10:59:55", &[])];
    assert_eq!(aggregate_hourly(&full, "2021-10-16 11:00:00").rows.len(), 1);
    // una sola lectura: se supone una cada 5 s y se avisa de lo que falta
    let single = aggregate_hourly(&[row(D, "10:00:00", &[])], LATER);
    assert_eq!(single.notes, ["2021-10-16 10:00 tiene 1 de 720 muestras posibles"]);
    // una estación que mide cada hora o cada dos horas no deja avisos
    for step in [1, 2] {
        let slow: Vec<_> = (0..4).map(|i| row(D, &format!("{:02}:00:00", i * step), &[])).collect();
        let out = aggregate_hourly(&slow, LATER);
        assert_eq!((out.rows.len(), out.notes.len()), (4, 0), "cada {step} h");
    }
    assert_eq!(aggregate_hourly(&[], LATER).rows.len(), 0);
}

#[test]
fn preview_by_resolution() {
    let (queue, name) = queued(parse("2021-10-16.txt", DAY).unwrap().rows);
    let hour = preview(&queue, name.clone(), Resolution::Hour).unwrap();
    assert_eq!((hour.rows_total, hour.rows_out, hour.preview.len()), (720, 1, 1));
    let original = preview(&queue, name, Resolution::Original).unwrap();
    assert_eq!((original.rows_total, original.rows_out, original.preview.len()), (720, 720, 50));
    assert!(original.temp_min.unwrap() <= hour.temp_min.unwrap());
    assert!(original.temp_max.unwrap() >= hour.temp_max.unwrap());
    assert_eq!(original.rain_total, Some(0.0));
    assert!(original.notes.is_empty() && original.issues.is_empty());
}

#[test]
fn preview_and_csv_while_the_hour_is_open() {
    // una lectura de un día que aún no ha llegado: nunca está completa
    let (queue, name) = queued(vec![row("2099-01-01", "10:00:00", &[])]);
    let shown = preview(&queue, name.clone(), Resolution::Hour).unwrap();
    assert_eq!((shown.rows_total, shown.rows_out), (1, 0));
    assert_eq!((shown.temp_min, shown.temp_max, shown.rain_total), (None, None, None));
    assert!(shown.notes[0].contains("aún no está completa"), "{:?}", shown.notes);
    let dest = temp_dir("abierta").join("x.csv");
    let error = write_csv(&queue, &name, Resolution::Hour, &dest).unwrap_err();
    assert!(error.contains("horas completas") && !dest.exists(), "{error}");
    assert_eq!(write_csv(&queue, &name, Resolution::Original, &dest), Ok(1));
}

#[test]
fn csv_export_writes_what_will_be_sent() {
    let (queue, name) = queued(parse("2021-10-16.txt", DAY).unwrap().rows);
    let dir = temp_dir("csv");
    for (resolution, rows) in [(Resolution::Hour, 1), (Resolution::Original, 720)] {
        let dest = dir.join("día con espacios.csv");
        assert_eq!(write_csv(&queue, &name, resolution, &dest), Ok(rows));
        let text = std::fs::read_to_string(&dest).unwrap();
        assert_eq!(text.lines().count(), rows as usize);
        let (out, _) = output_rows(queue.load_rows(&name).unwrap(), resolution);
        assert_eq!(text.lines().next().unwrap(), out[0].join(","));
        // lo exportado se puede volver a cargar
        assert_eq!(iga_core::csv_input::parse_csv("x.csv", text.as_bytes()).unwrap()[0].rows, out);
    }
    let error = write_csv(&queue, &name, Resolution::Hour, &dir.join("no/existe/x.csv")).unwrap_err();
    assert!(error.starts_with("No se pudo escribir el CSV"), "{error}");
    assert!(write_csv(&queue, "otro.txt", Resolution::Hour, &dir.join("x.csv")).is_err());
    assert!(preview(&queue, "otro.txt".into(), Resolution::Hour).is_err());
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
}

#[test]
fn settings_defaults_and_saving() {
    let queue = Queue::open_in_memory().unwrap();
    let defaults = Settings::load(&queue);
    assert_eq!((defaults.auto_upload, defaults.resolution, defaults.watch_dir), (true, Resolution::Hour, None));
    let custom = Settings { auto_upload: false, resolution: Resolution::Original, watch_dir: Some("/tmp/x".into()) };
    custom.save(&queue).unwrap();
    let back = Settings::load(&queue);
    assert_eq!((back.auto_upload, back.resolution, back.watch_dir.as_deref()), (false, Resolution::Original, Some("/tmp/x")));
    Settings { watch_dir: None, ..back }.save(&queue).unwrap();
    assert_eq!(Settings::load(&queue).watch_dir, None);
    queue.set_setting("resolution", "algo raro").unwrap();
    queue.set_setting("auto_upload", "sí").unwrap();
    let back = Settings::load(&queue);
    assert_eq!((back.auto_upload, back.resolution), (false, Resolution::Hour));
}
