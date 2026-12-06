use serde::Serialize;

/// Columnas de `metrics`, en el orden del `\copy` del script original.
pub const COLUMNS: [&str; 18] = [
    "date_time", "id_station", "wind_min_dir", "wind_ave_dir", "wind_max_dir",
    "wind_min_speed", "wind_ave_speed", "wind_max_speed", "temperature", "humidity",
    "pressure", "rain_accum", "rain_duration", "rain_intensity", "hail_accum",
    "hail_duration", "hail_intensity", "file_name",
];

/// Identificador fijo de la estación (el `awk` del script fuerza `$2="meteo_IGA"`).
pub const STATION_ID: &str = "meteo_IGA";

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum ParseError {
    #[error("el nombre del archivo debe ser AAAA-MM-DD.txt (recibido: {0})")]
    BadFileName(String),
    #[error("el archivo no contiene registros")]
    Empty,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Warning,
    Error,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Issue {
    pub line: usize,
    pub severity: Severity,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ParsedFile {
    pub file_name: String,
    /// AAAA-MM-DD
    pub date: String,
    pub rows: Vec<Vec<String>>,
    pub issues: Vec<Issue>,
}

impl ParsedFile {
    pub fn has_errors(&self) -> bool {
        self.issues.iter().any(|i| i.severity == Severity::Error)
    }
}

/// Valida `AAAA-MM-DD.txt` y devuelve la fecha.
pub fn validate_file_name(name: &str) -> Result<String, ParseError> {
    let bad = || ParseError::BadFileName(name.to_string());
    let stem = name.strip_suffix(".txt").ok_or_else(bad)?;
    let p: Vec<&str> = stem.split('-').collect();
    if p.len() != 3 || p[0].len() != 4 || p[1].len() != 2 || p[2].len() != 2 {
        return Err(bad());
    }
    let n: Vec<u32> = p
        .iter()
        .map(|s| s.parse::<u32>().map_err(|_| bad()))
        .collect::<Result<_, _>>()?;
    if n[0] < 2020 || !(1..=12).contains(&n[1]) || !(1..=31).contains(&n[2]) {
        return Err(bad());
    }
    Ok(stem.to_string())
}

/// Equivale a `tr -d 'aA-zZ = [:blank:] # \r'` del script: elimina letras
/// (y el rango ASCII A–z), `=`, espacios/tabs, `#` y retornos de carro.
fn tr_delete(c: char) -> bool {
    matches!(c, 'A'..='z' | 'Z' | '=' | ' ' | '\t' | '#' | '\r')
}

/// Transforma una línea cruda en los 18 campos (equivale a `tr | sed | awk`).
fn transform_line(line: &str, file_name: &str) -> Vec<String> {
    let cleaned: String = line.chars().filter(|c| !tr_delete(*c)).collect();
    // sed "s/,/ /1": la primera coma pasa a espacio (fecha + hora en una columna).
    let joined = cleaned.replacen(',', " ", 1);
    let mut fields: Vec<String> = format!("{joined},{file_name}")
        .split(',')
        .map(str::to_string)
        .collect();
    // awk '$2="meteo_IGA"'
    if fields.len() >= 2 {
        fields[1] = STATION_ID.to_string();
    }
    fields
}

pub fn parse(file_name: &str, content: &str) -> Result<ParsedFile, ParseError> {
    let date = validate_file_name(file_name)?;
    let mut rows = Vec::new();
    let mut issues = Vec::new();

    for (i, line) in content.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let fields = transform_line(line, file_name);
        if fields.len() != COLUMNS.len() {
            issues.push(Issue {
                line: i + 1,
                severity: Severity::Error,
                message: format!("se esperaban {} campos y hay {}", COLUMNS.len(), fields.len()),
            });
        } else if !fields[0].starts_with(&date) {
            issues.push(Issue {
                line: i + 1,
                severity: Severity::Warning,
                message: format!("la fecha de la fila ({}) no coincide con el archivo", fields[0]),
            });
        }
        rows.push(fields);
    }
    if rows.is_empty() {
        return Err(ParseError::Empty);
    }
    Ok(ParsedFile { file_name: file_name.into(), date, rows, issues })
}

/// CSV sin cabecera, igual que el generado por el script (listo para `\copy`).
pub fn to_csv(p: &ParsedFile) -> String {
    let mut out = String::new();
    for r in &p.rows {
        out.push_str(&r.join(","));
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIX: &str = include_str!("../tests/fixtures/2024-03-05.txt");

    #[test]
    fn file_name_validation() {
        assert!(validate_file_name("2024-03-05.txt").is_ok());
        for bad in ["2024-03-05.csv", "03-05-2024.txt", "2019-01-01.txt", "2024-13-01.txt", "x.txt"] {
            assert!(validate_file_name(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn golden_row() {
        let p = parse("2024-03-05.txt", FIX).unwrap();
        assert_eq!(p.rows.len(), 3);
        assert!(p.issues.is_empty());
        assert_eq!(
            to_csv(&p).lines().next().unwrap(),
            "2024-03-05 00:00:00,meteo_IGA,090,120,150,1.2,2.4,3.6,24.1,65.0,1012.3,0.00,0,0.0,0.0,0,0.0,2024-03-05.txt"
        );
    }

    #[test]
    fn flags_bad_rows_and_skips_blank_lines() {
        let p = parse("2024-03-05.txt", "\n2024-03-05,00:00:00,Dn=1D\n").unwrap();
        assert!(p.has_errors());
        assert_eq!(p.issues[0].line, 2);
    }

    #[test]
    fn empty_file_rejected() {
        assert_eq!(parse("2024-03-05.txt", "\r\n  \n"), Err(ParseError::Empty));
    }
}
