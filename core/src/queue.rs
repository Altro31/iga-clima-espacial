//! Cola local (SQLite): acumula los datos hasta poder subirlos.
use crate::aggregate::Resolution;
use crate::model::{group_issues, Issue, ParsedFile, Row};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;

#[derive(Debug, thiserror::Error)]
#[error("error en el almacén local: {0}")]
pub struct QueueError(String);
impl From<rusqlite::Error> for QueueError {
    fn from(e: rusqlite::Error) -> Self { QueueError(e.to_string()) }
}
type R<T> = Result<T, QueueError>;

pub struct Queue {
    conn: Mutex<Connection>,
}

/// Estados: pending (por subir) · partial (falta una hora por completarse) ·
/// uploaded · duplicate (todo estaba ya en la BD) · error.
#[derive(Debug, Clone, Serialize)]
pub struct QueueItem {
    pub file_name: String,
    pub date: String,
    pub rows: i64,
    pub status: String,
    pub message: String,
    pub source: String,
    pub added_at: String,
    pub uploaded_at: String,
    pub attempts: i64,
    pub inserted: i64,
    pub skipped: i64,
    pub error_count: i64,
    pub warning_count: i64,
    pub issues: Vec<Issue>,
    /// Ya se subieron horas resumidas de este día: en «original» no se envía.
    pub hourly: bool,
}

#[derive(Debug, PartialEq)]
pub enum Enqueued { Added(usize), Merged(usize), Unchanged }

fn to_text(rows: &[Row]) -> String {
    rows.iter().map(|r| r.join(",")).collect::<Vec<_>>().join("\n")
}
fn from_text(t: &str) -> Vec<Row> {
    t.lines().filter(|l| !l.is_empty()).map(|l| l.split(',').map(str::to_string).collect()).collect()
}

impl Queue {
    pub fn open(path: &Path) -> R<Self> {
        Self::init(Connection::open(path)?)
    }
    pub fn open_in_memory() -> R<Self> {
        Self::init(Connection::open_in_memory()?)
    }
    fn init(conn: Connection) -> R<Self> {
        conn.execute_batch(
            "create table if not exists queue(
               file_name text primary key, date text not null, data text not null, rows integer not null,
               status text not null, message text not null default '', source text not null default '',
               added_at text not null, updated_at text not null, uploaded_at text not null default '',
               attempts integer not null default 0, inserted integer not null default 0,
               skipped integer not null default 0, error_count integer not null default 0,
               warning_count integer not null default 0, issues text not null default '[]');
             create table if not exists settings(key text primary key, value text not null);
             create table if not exists sent_hourly(file_name text primary key);",
        )?;
        Ok(Self { conn: Mutex::new(conn) })
    }

    /// Añade o fusiona un día. Idempotente: reenviar lo mismo no cambia nada.
    pub fn enqueue(&self, p: &ParsedFile) -> R<Enqueued> {
        let c = self.conn.lock().unwrap();
        let issues = serde_json::to_string(&p.issues).unwrap_or_else(|_| "[]".into());
        let old: Option<String> = c
            .query_row("select data from queue where file_name=?1", [&p.file_name], |r| r.get(0))
            .optional()?;
        match old {
            None => {
                c.execute(
                    "insert into queue(file_name,date,data,rows,status,source,added_at,updated_at,error_count,warning_count,issues)
                     values(?1,?2,?3,?4,'pending',?5,datetime('now'),datetime('now'),?6,?7,?8)",
                    params![p.file_name, p.date, to_text(&p.rows), p.rows.len(), p.source, p.error_count, p.warning_count, issues],
                )?;
                Ok(Enqueued::Added(p.rows.len()))
            }
            Some(old) => {
                let key = |r: &Row| (r[0].clone(), r[1].clone());
                let mut map: BTreeMap<(String, String), Row> = from_text(&old).into_iter().map(|r| (key(&r), r)).collect();
                let before = map.len();
                for r in &p.rows {
                    map.entry(key(r)).or_insert_with(|| r.clone());
                }
                let added = map.len() - before;
                if added == 0 {
                    return Ok(Enqueued::Unchanged);
                }
                let rows: Vec<Row> = map.into_values().collect();
                c.execute(
                    "update queue set data=?2, rows=?3, status='pending', message='', updated_at=datetime('now'),
                       error_count=?4, warning_count=?5, issues=?6 where file_name=?1",
                    params![p.file_name, to_text(&rows), rows.len(), p.error_count, p.warning_count, issues],
                )?;
                Ok(Enqueued::Merged(added))
            }
        }
    }

    pub fn list(&self) -> R<Vec<QueueItem>> {
        let c = self.conn.lock().unwrap();
        let mut st = c.prepare(
            "select file_name,date,rows,status,message,source,added_at,uploaded_at,attempts,inserted,skipped,error_count,warning_count,issues,
                    file_name in (select file_name from sent_hourly)
             from queue order by date desc",
        )?;
        let it = st.query_map([], |r| {
            let issues: String = r.get(13)?;
            Ok(QueueItem {
                file_name: r.get(0)?, date: r.get(1)?, rows: r.get(2)?, status: r.get(3)?, message: r.get(4)?,
                source: r.get(5)?, added_at: r.get(6)?, uploaded_at: r.get(7)?, attempts: r.get(8)?,
                inserted: r.get(9)?, skipped: r.get(10)?, error_count: r.get(11)?, warning_count: r.get(12)?,
                issues: group_issues(serde_json::from_str(&issues).unwrap_or_default()),
                hourly: r.get(14)?,
            })
        })?;
        Ok(it.collect::<Result<_, _>>()?)
    }

    /// Lo que toca enviar, errores incluidos (se reintentan solos). En modo «original» quedan
    /// fuera los parciales, los errores con filas ya subidas y los días subidos «Cada hora»:
    /// sus lecturas se mezclarían con las horas resumidas.
    pub fn pending(&self, resolution: Resolution) -> R<Vec<String>> {
        let c = self.conn.lock().unwrap();
        let mut st = c.prepare(
            "select file_name from queue
             where (status='pending' or (?1 and status='partial') or (status='error' and (?1 or inserted=0)))
               and (?1 or file_name not in (select file_name from sent_hourly))
             order by date asc",
        )?;
        let v = st.query_map([resolution == Resolution::Hour], |r| r.get(0))?.collect::<Result<_, _>>()?;
        Ok(v)
    }

    /// Apunta que este día tiene horas resumidas en la BD. Se conserva aunque se quite de la cola.
    // shortcut: solo cuenta lo subido desde este equipo y desde esta versión; si hace falta más,
    // la BD tendrá que decir de qué resolución es cada fila.
    pub fn mark_hourly(&self, file_name: &str) -> R<()> {
        self.conn.lock().unwrap().execute("insert or ignore into sent_hourly values(?1)", [file_name])?;
        Ok(())
    }

    pub fn load_rows(&self, file_name: &str) -> R<Vec<Row>> {
        let c = self.conn.lock().unwrap();
        let t: String = c.query_row("select data from queue where file_name=?1", [file_name], |r| r.get(0))?;
        Ok(from_text(&t))
    }

    pub fn mark(&self, file_name: &str, status: &str, message: &str, inserted: u64, skipped: u64) -> R<()> {
        let c = self.conn.lock().unwrap();
        let up = if matches!(status, "uploaded" | "partial" | "duplicate") { "datetime('now')" } else { "uploaded_at" };
        c.execute(
            &format!(
                "update queue set status=?2, message=?3, attempts=attempts+1, updated_at=datetime('now'),
                   uploaded_at={up}, inserted=inserted+?4, skipped=?5 where file_name=?1"
            ),
            params![file_name, status, message, inserted as i64, skipped as i64],
        )?;
        Ok(())
    }

    pub fn retry(&self, file_name: &str) -> R<()> {
        self.conn.lock().unwrap().execute("update queue set status='pending', message='' where file_name=?1", [file_name])?;
        Ok(())
    }
    pub fn remove(&self, file_name: &str) -> R<()> {
        self.conn.lock().unwrap().execute("delete from queue where file_name=?1", [file_name])?;
        Ok(())
    }
    pub fn setting(&self, key: &str) -> R<Option<String>> {
        Ok(self.conn.lock().unwrap().query_row("select value from settings where key=?1", [key], |r| r.get(0)).optional()?)
    }
    pub fn set_setting(&self, key: &str, value: &str) -> R<()> {
        self.conn.lock().unwrap().execute(
            "insert into settings(key,value) values(?1,?2) on conflict(key) do update set value=excluded.value",
            [key, value],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse;

    fn day() -> ParsedFile {
        parse("2021-10-16.txt", include_str!("../tests/fixtures/2021-10-16.txt")).unwrap()
    }

    #[test]
    fn enqueue_is_idempotent_and_merges_new_rows() {
        let q = Queue::open_in_memory().unwrap();
        let mut d = day();
        assert_eq!(q.enqueue(&d).unwrap(), Enqueued::Added(720));
        assert_eq!(q.enqueue(&d).unwrap(), Enqueued::Unchanged);
        q.mark("2021-10-16.txt", "uploaded", "", 720, 0).unwrap();
        assert!(q.pending(Resolution::Hour).unwrap().is_empty());
        // el archivo del día crece: llegan filas nuevas -> vuelve a pendiente
        let mut extra = d.rows[719].clone();
        extra[0] = "2021-10-16 01:00:00".into();
        d.rows.push(extra);
        assert_eq!(q.enqueue(&d).unwrap(), Enqueued::Merged(1));
        assert_eq!(q.pending(Resolution::Hour).unwrap(), vec!["2021-10-16.txt".to_string()]);
        let it = &q.list().unwrap()[0];
        assert_eq!((it.rows, it.status.as_str()), (721, "pending"));
        assert_eq!(q.load_rows("2021-10-16.txt").unwrap().len(), 721);
    }

    #[test]
    fn partial_is_resent_only_in_hourly_mode() {
        let q = Queue::open_in_memory().unwrap();
        q.enqueue(&day()).unwrap();
        q.mark("2021-10-16.txt", "partial", "", 0, 0).unwrap();
        assert_eq!(q.pending(Resolution::Hour).unwrap(), ["2021-10-16.txt"]);
        assert!(q.pending(Resolution::Original).unwrap().is_empty());
    }

    #[test]
    fn errors_are_sent_again_unless_they_would_mix_resolutions() {
        let q = Queue::open_in_memory().unwrap();
        q.enqueue(&day()).unwrap();
        q.mark("2021-10-16.txt", "error", "fallo de comunicación", 0, 0).unwrap();
        assert_eq!(q.pending(Resolution::Hour).unwrap(), ["2021-10-16.txt"]);
        assert_eq!(q.pending(Resolution::Original).unwrap(), ["2021-10-16.txt"]);
        q.mark("2021-10-16.txt", "error", "fallo de comunicación", 1, 0).unwrap();
        assert_eq!(q.pending(Resolution::Hour).unwrap(), ["2021-10-16.txt"]);
        assert!(q.pending(Resolution::Original).unwrap().is_empty());
    }

    #[test]
    fn two_stations_at_the_same_time_are_both_kept() {
        let q = Queue::open_in_memory().unwrap();
        let mut d = day();
        d.rows.truncate(1);
        q.enqueue(&d).unwrap();
        d.rows[0][1] = "otra".into();
        assert_eq!(q.enqueue(&d).unwrap(), Enqueued::Merged(1));
        assert_eq!(q.load_rows("2021-10-16.txt").unwrap().len(), 2);
    }

    #[test]
    fn pending_is_ordered_by_date_and_settings_persist() {
        let q = Queue::open_in_memory().unwrap();
        for d in ["2021-10-18", "2021-10-16", "2021-10-17"] {
            let mut p = day();
            p.file_name = format!("{d}.txt");
            p.date = d.into();
            q.enqueue(&p).unwrap();
        }
        assert_eq!(q.pending(Resolution::Hour).unwrap(), ["2021-10-16.txt", "2021-10-17.txt", "2021-10-18.txt"]);
        q.set_setting("auto", "1").unwrap();
        q.set_setting("auto", "0").unwrap();
        assert_eq!(q.setting("auto").unwrap().as_deref(), Some("0"));
    }
}
