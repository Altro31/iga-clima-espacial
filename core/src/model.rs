//! Tipos comunes: columnas de `metrics`, especificación de cada medida y
//! diagnósticos legibles por personas.
use serde::{Deserialize, Serialize};

/// Columnas de `metrics`, en el orden del `\copy` del script original.
pub const COLUMNS: [&str; 18] = [
    "date_time", "id_station", "wind_min_dir", "wind_ave_dir", "wind_max_dir",
    "wind_min_speed", "wind_ave_speed", "wind_max_speed", "temperature", "humidity",
    "pressure", "rain_accum", "rain_duration", "rain_intensity", "hail_accum",
    "hail_duration", "hail_intensity", "file_name",
];

/// Identificador por defecto de la estación (el `awk` del script fuerza `$2="meteo_IGA"`).
pub const STATION_ID: &str = "meteo_IGA";

/// Una fila normalizada = 18 campos de texto, en el orden de [`COLUMNS`].
pub type Row = Vec<String>;

/// Especificación de una medida (columnas 2..=16 de la fila).
pub struct Spec {
    /// Clave en el txt de la estación (`Dn`, `Ta`…).
    pub key: &'static str,
    /// Unidad que acompaña al número en el txt.
    pub unit: char,
    pub column: &'static str,
    /// Nombre legible (para mensajes).
    pub label: &'static str,
    pub min: f64,
    pub max: f64,
    /// Decimales al formatear resultados agregados.
    pub dec: usize,
}

macro_rules! spec {
    ($k:expr, $u:expr, $c:expr, $l:expr, $mn:expr, $mx:expr, $d:expr) => {
        Spec { key: $k, unit: $u, column: $c, label: $l, min: $mn, max: $mx, dec: $d }
    };
}

pub const SPECS: [Spec; 15] = [
    spec!("Dn", 'D', "wind_min_dir", "dirección del viento (mín.)", 0.0, 360.0, 3),
    spec!("Dm", 'D', "wind_ave_dir", "dirección del viento (media)", 0.0, 360.0, 3),
    spec!("Dx", 'D', "wind_max_dir", "dirección del viento (máx.)", 0.0, 360.0, 3),
    spec!("Sn", 'M', "wind_min_speed", "velocidad del viento (mín.)", 0.0, 100.0, 1),
    spec!("Sm", 'M', "wind_ave_speed", "velocidad del viento (media)", 0.0, 100.0, 1),
    spec!("Sx", 'M', "wind_max_speed", "velocidad del viento (máx.)", 0.0, 100.0, 1),
    spec!("Ta", 'C', "temperature", "temperatura", -60.0, 70.0, 1),
    spec!("Ua", 'P', "humidity", "humedad", 0.0, 105.0, 1),
    spec!("Pa", 'B', "pressure", "presión (en bar)", 0.5, 1.2, 4),
    spec!("Rc", 'M', "rain_accum", "lluvia acumulada", 0.0, 1000.0, 2),
    spec!("Rd", 's', "rain_duration", "duración de la lluvia", 0.0, 86400.0, 0),
    spec!("Ri", 'M', "rain_intensity", "intensidad de la lluvia", 0.0, 1000.0, 1),
    spec!("Hc", 'M', "hail_accum", "granizo acumulado", 0.0, 1000.0, 1),
    spec!("Hd", 's', "hail_duration", "duración del granizo", 0.0, 86400.0, 0),
    spec!("Hi", 'M', "hail_intensity", "intensidad del granizo", 0.0, 1000.0, 1),
];

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// La fila se conserva, pero hay algo que revisar.
    Warning,
    /// La fila (o el archivo) no se puede usar y se descarta.
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Issue {
    pub line: usize,
    pub severity: Severity,
    /// Código técnico estable (para soporte); el texto humano va en `message`.
    pub code: String,
    pub message: String,
    /// Tramos de líneas `(desde, hasta)` con este mismo motivo; vacío si es de todo el archivo.
    #[serde(default)]
    pub lines: Vec<(usize, usize)>,
}

impl Issue {
    pub fn new(line: usize, severity: Severity, code: &str, message: impl Into<String>) -> Self {
        let lines = if line > 0 { vec![(line, line)] } else { vec![] };
        Self { line, severity, code: code.into(), message: message.into(), lines }
    }
}

/// Los datos de un día, ya normalizados.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ParsedFile {
    /// `AAAA-MM-DD.txt` (nombre lógico que se registra en `csv_file`).
    pub file_name: String,
    /// AAAA-MM-DD
    pub date: String,
    /// "txt" | "csv"
    pub source: String,
    pub rows: Vec<Row>,
    /// Máx. 200 incidencias; los totales van en `error_count` / `warning_count`.
    pub issues: Vec<Issue>,
    pub error_count: usize,
    pub warning_count: usize,
}

/// Un archivo que no se puede usar, con el porqué.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Rejection {
    pub reason: String,
    pub issues: Vec<Issue>,
    pub error_count: usize,
}

impl Rejection {
    pub fn simple(code: &str, reason: impl Into<String>) -> Self {
        let reason = reason.into();
        Self {
            reason: reason.clone(),
            issues: vec![Issue::new(0, Severity::Error, code, reason)],
            error_count: 1,
        }
    }
}

pub const MAX_ISSUES: usize = 200;

/// Añade una incidencia; si otra línea ya dio el mismo motivo, solo amplía sus tramos.
fn add_grouped(items: &mut Vec<Issue>, issue: Issue) {
    let same = items.iter().position(|g| {
        g.line > 0 && issue.line > 0 && g.severity == issue.severity && g.code == issue.code && g.message == issue.message
    });
    match same {
        Some(i) => {
            let group = &mut items[i];
            for (from, to) in issue.lines {
                match group.lines.last_mut() {
                    Some(last) if from == last.1 + 1 => last.1 = to,
                    _ => group.lines.push((from, to)),
                }
            }
        }
        None if items.len() < MAX_ISSUES => items.push(issue),
        None => {}
    }
}

/// Agrupa incidencias ya guardadas, también las de versiones que las guardaban línea a línea.
pub fn group_issues(saved: Vec<Issue>) -> Vec<Issue> {
    let mut items = Vec::new();
    for mut issue in saved {
        if issue.line > 0 && issue.lines.is_empty() {
            issue.lines = vec![(issue.line, issue.line)];
            for prefix in ["Línea descartada: ".to_string(), format!("Fila {} descartada: ", issue.line)] {
                if let Some(rest) = issue.message.strip_prefix(&prefix) {
                    issue.message = rest.to_string();
                }
            }
        }
        add_grouped(&mut items, issue);
    }
    items
}

/// Acumula incidencias con tope, contando todas.
#[derive(Default)]
pub struct IssueLog {
    pub items: Vec<Issue>,
    pub errors: usize,
    pub warnings: usize,
}

impl IssueLog {
    pub fn push(&mut self, i: Issue) {
        match i.severity {
            Severity::Error => self.errors += 1,
            Severity::Warning => self.warnings += 1,
        }
        add_grouped(&mut self.items, i);
    }
}

/// `u32::parse` admite un «+»: aquí solo valen dígitos.
fn digits(s: &str) -> Option<u32> {
    s.bytes().all(|c| c.is_ascii_digit()).then(|| s.parse().ok()).flatten()
}

/// Direcciones y duraciones son enteras en la BD y un decimal haría fallar todo el día:
/// el valor redondeado, si la medida `idx` lo necesita.
pub fn round_integer(idx: usize, number: &str) -> Option<String> {
    let unit = SPECS[idx].unit;
    if !matches!(unit, 'D' | 's') || !number.contains('.') {
        return None;
    }
    let width = if unit == 'D' { 3 } else { 1 };
    Some(format!("{:0width$}", number.parse::<f64>().ok()?.round() as i64))
}

pub fn rounded_issue(values: usize) -> Issue {
    Issue::new(0, Severity::Warning, "ROUNDED", format!("{values} valores de dirección o duración tenían decimales y se redondearon."))
}

/// Valida `AAAA-MM-DD`.
pub fn is_valid_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let n = |r: std::ops::Range<usize>| digits(&s[r]);
    match (n(0..4), n(5..7), n(8..10)) {
        (Some(y), Some(m), Some(d)) => {
            let dim = match m {
                1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
                4 | 6 | 9 | 11 => 30,
                2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
                2 => 28,
                _ => return false,
            };
            y >= 2000 && d >= 1 && d <= dim
        }
        _ => false,
    }
}

/// Valida `HH:MM:SS`.
pub fn is_valid_time(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 8 || b[2] != b':' || b[5] != b':' {
        return false;
    }
    let n = |r: std::ops::Range<usize>| digits(&s[r]);
    matches!((n(0..2), n(3..5), n(6..8)), (Some(h), Some(m), Some(sec)) if h < 24 && m < 60 && sec < 60)
}

/// ¿El texto es un número decimal sencillo (sin notación científica ni NaN)?
pub fn is_plain_number(s: &str) -> bool {
    let t = s.strip_prefix('-').unwrap_or(s);
    !t.is_empty()
        && t.bytes().all(|c| c.is_ascii_digit() || c == b'.')
        && t.bytes().filter(|c| *c == b'.').count() <= 1
        && t != "."
}

/// Comprueba el rango de la medida `idx` (0..15). Devuelve el mensaje si no cumple.
pub fn check_range(idx: usize, v: f64) -> Option<String> {
    let s = &SPECS[idx];
    if v < s.min || v > s.max {
        Some(format!(
            "{} = {} está fuera de lo esperable ({} a {})",
            s.label, v, s.min, s.max
        ))
    } else {
        None
    }
}

/// Estación válida: letras, números, `_`, `.` y `-` (evita comas/saltos en el CSV).
pub fn is_valid_station(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.bytes().all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(&c))
}
