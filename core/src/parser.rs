//! Parser del txt de la estación (sustituye al `tr | sed | awk` del script).
//!
//! Formato real (comprobado con archivos de la estación):
//! `2021-10-16,00:00:05,0R0,Dn=021D,Dm=080D,Dx=108D,Sn=0.2M,Sm=0.4M,Sx=0.6M,Ta=27.3C,
//! Ua=76.7P,Pa=1.0094B,Rc=0.00M,Rd=0s,Ri=0.0M,Hc=0.0M,Hd=0s,Hi=0.0M` (una línea cada 5 s).
use crate::model::*;
use std::collections::BTreeMap;

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum ParseError {
    #[error("el nombre del archivo debe ser AAAA-MM-DD.txt (recibido: {0})")]
    BadFileName(String),
}

/// Valida `AAAA-MM-DD.txt` y devuelve la fecha.
pub fn validate_file_name(name: &str) -> Result<String, ParseError> {
    let stem = name.strip_suffix(".txt").ok_or_else(|| ParseError::BadFileName(name.into()))?;
    if is_valid_date(stem) && stem[..4].parse::<u32>().unwrap_or(0) >= 2020 {
        Ok(stem.to_string())
    } else {
        Err(ParseError::BadFileName(name.into()))
    }
}

/// Convierte una línea ya limpia en una fila de 18 campos.
fn parse_record(line: &str, date: &str, file_name: &str, rounded: &mut usize) -> Result<Row, (&'static str, String)> {
    let f: Vec<&str> = line.split(',').collect();
    if f.len() != 18 {
        return Err((
            "WRONG_FIELD_COUNT",
            format!("la línea está incompleta o dañada (tiene {} campos y se esperaban 18)", f.len()),
        ));
    }
    if !is_valid_date(f[0]) {
        return Err(("BAD_DATE", format!("la fecha «{}» no es válida", f[0])));
    }
    if !is_valid_time(f[1]) {
        return Err(("BAD_TIME", format!("la hora «{}» no es válida", f[1])));
    }
    if f[0] != date {
        return Err(("OTHER_DAY", format!("la fila es del {} y el archivo es del {}", f[0], date)));
    }
    let mut row: Row = Vec::with_capacity(18);
    row.push(format!("{} {}", f[0], f[1]));
    row.push(STATION_ID.to_string());
    for (i, spec) in SPECS.iter().enumerate() {
        let cell = f[3 + i];
        let (k, val) = cell.split_once('=').ok_or(("BAD_FIELD", format!("falta «{}=» en «{}»", spec.key, cell)))?;
        if k != spec.key {
            return Err(("BAD_FIELD", format!("se esperaba {} y llegó {}", spec.key, k)));
        }
        let num = val.strip_suffix(spec.unit).ok_or((
            "BAD_UNIT",
            format!("{}: unidad inesperada en «{}» (se esperaba «{}»)", spec.label, val, spec.unit),
        ))?;
        if !is_plain_number(num) {
            return Err(("BAD_NUMBER", format!("{}: «{}» no es un número", spec.label, num)));
        }
        let v: f64 = num.parse().map_err(|_| ("BAD_NUMBER", format!("{}: «{}» no es un número", spec.label, num)))?;
        if let Some(msg) = check_range(i, v) {
            return Err(("OUT_OF_RANGE", msg));
        }
        row.push(match round_integer(i, num) {
            Some(whole) => {
                *rounded += 1;
                whole
            }
            None => num.to_string(),
        });
    }
    row.push(file_name.to_string());
    Ok(row)
}

/// Procesa el contenido (bytes) de un `AAAA-MM-DD.txt`.
pub fn parse_bytes(file_name: &str, bytes: &[u8]) -> Result<ParsedFile, Rejection> {
    let date = validate_file_name(file_name)
        .map_err(|e| Rejection::simple("BAD_FILE_NAME", e.to_string()))?;
    let mut log = IssueLog::default();

    // Bytes nulos: los deja la estación al cortarse la luz. Cada racha se trata
    // como salto de línea para no pegar un registro roto con el siguiente.
    let nul = bytes.iter().filter(|b| **b == 0).count();
    if nul > 0 {
        log.push(Issue::new(
            0,
            Severity::Warning,
            "NUL_BYTES",
            format!("El archivo tenía {nul} caracteres vacíos (corrupción, por ejemplo por un corte eléctrico); se ignoraron."),
        ));
    }
    let cleaned: Vec<u8> = bytes.iter().map(|b| if *b == 0 { b'\n' } else { *b }).collect();
    let text = String::from_utf8_lossy(&cleaned);

    let mut by_time: BTreeMap<String, Row> = BTreeMap::new();
    let (mut dup, mut rounded) = (0usize, 0usize);
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        match parse_record(line, &date, file_name, &mut rounded) {
            Ok(row) => {
                if by_time.contains_key(&row[0]) {
                    dup += 1;
                } else {
                    by_time.insert(row[0].clone(), row);
                }
            }
            Err((code, msg)) => log.push(Issue::new(i + 1, Severity::Error, code, format!("{msg}."))),
        }
    }
    if dup > 0 {
        log.push(Issue::new(0, Severity::Warning, "DUPLICATE_ROWS", format!("{dup} filas repetidas (misma fecha y hora) se ignoraron.")));
    }
    if rounded > 0 {
        log.push(rounded_issue(rounded));
    }
    if by_time.is_empty() {
        return Err(Rejection {
            reason: "El archivo no contiene ninguna línea válida.".into(),
            issues: log.items,
            error_count: log.errors.max(1),
        });
    }
    let rows: Vec<Row> = by_time.into_values().collect();
    Ok(ParsedFile {
        file_name: file_name.into(),
        date,
        source: "txt".into(),
        rows,
        issues: log.items,
        error_count: log.errors,
        warning_count: log.warnings,
    })
}

/// Atajo para texto ya decodificado (tests).
pub fn parse(file_name: &str, content: &str) -> Result<ParsedFile, Rejection> {
    parse_bytes(file_name, content.as_bytes())
}

/// CSV sin cabecera, igual que el que generaba el script (listo para `\copy`).
pub fn rows_to_csv(rows: &[Row]) -> String {
    let mut out = String::with_capacity(rows.len() * 128);
    for r in rows {
        out.push_str(&r.join(","));
        out.push('\n');
    }
    out
}

pub fn to_csv(p: &ParsedFile) -> String {
    rows_to_csv(&p.rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    const REAL: &str = include_str!("../tests/fixtures/2021-10-16.txt");

    #[test]
    fn file_name_validation() {
        assert!(validate_file_name("2021-10-16.txt").is_ok());
        for bad in ["2021-10-16.csv", "16-10-2021.txt", "2019-01-01.txt", "2021-13-01.txt", "2021-02-30.txt", "x.txt"] {
            assert!(validate_file_name(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn real_sample_matches_script_output() {
        // Salida exacta del script original para la primera línea.
        let p = parse("2021-10-16.txt", REAL).unwrap();
        assert_eq!(p.error_count, 0);
        assert_eq!(
            to_csv(&p).lines().next().unwrap(),
            "2021-10-16 00:00:00,meteo_IGA,022,017,347,0.1,0.2,0.2,27.3,76.7,1.0094,0.00,0,0.0,0.0,0,0.0,2021-10-16.txt"
        );
    }

    #[test]
    fn truncated_line_is_dropped_not_shifted() {
        let txt = format!("{}2021-10-16,19:57:30,\n", REAL);
        let p = parse("2021-10-16.txt", &txt).unwrap();
        assert_eq!(p.error_count, 1);
        assert_eq!(p.rows.len(), REAL.lines().count());
        assert!(p.issues[0].message.contains("incompleta"));
    }

    #[test]
    fn lines_with_the_same_reason_are_grouped() {
        let l = REAL.lines().next().unwrap();
        let cut = "2021-10-16,19:57:30,\n";
        let p = parse("2021-10-16.txt", &format!("{l}\n{cut}{cut}{cut}{l}\n{cut}")).unwrap();
        assert_eq!(p.error_count, 4);
        let dropped: Vec<&Issue> = p.issues.iter().filter(|i| i.code == "WRONG_FIELD_COUNT").collect();
        assert_eq!(dropped.len(), 1);
        assert_eq!(dropped[0].lines, [(2, 4), (6, 6)]);

        // lo que quedó en la cola línea a línea se agrupa igual
        let saved = |n: usize| {
            let mut i = Issue::new(n, Severity::Error, "X", "Línea descartada: rota.");
            i.lines.clear();
            i
        };
        let old = group_issues(vec![saved(7), saved(8)]);
        assert_eq!((old.len(), old[0].message.as_str()), (1, "rota."));
        assert_eq!(old[0].lines, [(7, 8)]);
        assert_eq!(group_issues(old.clone()), old);
    }

    #[test]
    fn nul_run_glued_to_next_record_is_recovered() {
        let mut b = Vec::new();
        for (i, l) in REAL.lines().enumerate() {
            b.extend_from_slice(l.as_bytes());
            b.extend_from_slice(b"\r\n");
            if i == 1 {
                b.extend(std::iter::repeat(0u8).take(50)); // racha de NULs, sin salto de línea
            }
        }
        let p = parse_bytes("2021-10-16.txt", &b).unwrap();
        assert_eq!(p.rows.len(), REAL.lines().count());
        assert_eq!(p.error_count, 0);
        assert_eq!(p.warning_count, 1);
    }

    #[test]
    fn bad_unit_and_range_are_rejected() {
        let l = REAL.lines().next().unwrap();
        let hpa = l.replace("Pa=1.0094B", "Pa=1009.4H");
        let hum = l.replace("Ua=76.7P", "Ua=176.7P");
        let nan = l.replace("Ta=27.3C", "Ta=NaNC");
        for bad in [hpa, hum, nan] {
            assert_eq!(parse("2021-10-16.txt", &bad).unwrap_err().error_count, 1, "{bad}");
        }
    }

    #[test]
    fn other_day_rows_and_duplicates() {
        let l = REAL.lines().next().unwrap();
        let other = l.replace("2021-10-16", "2021-10-17");
        let txt = format!("{l}\n{l}\n{other}\n");
        let p = parse("2021-10-16.txt", &txt).unwrap();
        assert_eq!(p.rows.len(), 1);
        assert_eq!((p.error_count, p.warning_count), (1, 1));
    }

    #[test]
    fn empty_file_rejected() {
        assert!(parse("2021-10-16.txt", "\r\n  \n").is_err());
    }
}
