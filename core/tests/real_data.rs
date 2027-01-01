//! Prueba con archivos reales de la estación si existen en IGA_SAMPLES_DIR.
use iga_core::{aggregate_hourly, ingest::{enqueue_bytes, EnqueueReport}, queue::Queue};
use std::fs;

#[test]
fn real_station_files() {
    let Ok(dir) = std::env::var("IGA_SAMPLES_DIR") else { return };
    let q = Queue::open_in_memory().unwrap();
    let mut rep = EnqueueReport::default();
    for name in ["2021-10-15.txt", "2021-10-16.txt", "2021-10-17.txt"] {
        let b = fs::read(format!("{dir}/{name}")).unwrap();
        enqueue_bytes(&q, name, &b, &mut rep);
    }
    for a in &rep.accepted { println!("{a:?}"); }
    for r in &rep.rejected { println!("RECHAZADO {} {}", r.name, r.reason); }
    assert!(rep.rejected.is_empty());
    for it in q.list().unwrap() {
        println!("{} rows={} err={} warn={}", it.file_name, it.rows, it.error_count, it.warning_count);
        for i in it.issues.iter().take(5) { println!("   {:?} L{} {}", i.severity, i.line, i.message); }
        let rows = q.load_rows(&it.file_name).unwrap();
        let a = aggregate_hourly(&rows, "2030-01-01 00:00:00");
        println!("   horas={} notas={:?}", a.rows.len(), a.notes);
        if let Some(r) = a.rows.first() { println!("   {}", r.join(",")); }
    }
}
