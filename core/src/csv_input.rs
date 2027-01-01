//! Lectura de cualquier CSV: detecta formato, normaliza lo necesario y, si no se
//! puede usar, explica exactamente por qué.
use crate::model::*;
use std::collections::BTreeMap;

fn norm_key(s: &str) -> String {
    let lower: String = s
        .trim()
        .trim_matches('"')
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'á' => 'a', 'é' => 'e', 'í' => 'i', 'ó' => 'o', 'ú' => 'u', 'ñ' => 'n',
            ' ' | '-' | '.' => '_',
            c => c,
        })
        .collect();
    lower
}

/// Nombre de columna (admite alias en español) → índice 0..=17 en `COLUMNS`.
fn column_index(h: &str) -> Option<usize> {
    let k = norm_key(h);
    if let Some(i) = COLUMNS.iter().position(|c| *c == k) {
        return Some(i);
    }
    // por clave del txt (Dn, Ta…)
    if let Some(i) = SPECS.iter().position(|s| s.key.to_lowercase() == k) {
        return Some(2 + i);
    }
    let alias = match k.as_str() {
        "fecha_hora" | "fecha" | "timestamp" | "datetime" | "date" | "fecha_y_hora" => 0,
        "estacion" | "station" | "id_estacion" => 1,
        "temperatura" | "temp" => 8,
        "humedad" => 9,
        "presion" => 10,
        "archivo" | "file" | "nombre_archivo" => 17,
        _ => return None,
    };
    Some(alias)
}

fn split_line(line: &str, d: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut q = false;
    let mut it = line.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' if q && it.peek() == Some(&'"') => {
                cur.push('"');
                it.next();
            }
            '"' => q = !q,
            c if c == d && !q => out.push(std::mem::take(&mut cur)),
            c => cur.push(c),
        }
    }
    out.push(cur);
    out.into_iter().map(|s| s.trim().to_string()).collect()
}

/// El separador que deja más líneas, de las cinco primeras, con las mismas columnas (así una
/// línea cortada no lo esconde); a igualdad, el que da más columnas y, si no, la coma.
fn detect_delimiter(lines: &[&str]) -> Option<char> {
    ['\t', ';', ',']
        .into_iter()
        .filter_map(|d| {
            let counts: Vec<usize> = lines.iter().take(5).map(|l| split_line(l, d).len()).filter(|n| *n > 1).collect();
            let best = counts.iter().map(|n| (counts.iter().filter(|m| *m == n).count(), *n)).max()?;
            Some((best, d))
        })
        .max_by_key(|(best, _)| *best)
        .map(|(_, d)| d)
}

/// Fecha/hora en formatos habituales → `AAAA-MM-DD HH:MM:SS`.
pub fn normalize_datetime(s: &str) -> Option<String> {
    let s = s.trim().trim_end_matches('Z');
    let s = s.split('.').next().unwrap_or(s); // fracción de segundo
    let (d, t) = match s.split_once(|c| c == ' ' || c == 'T') {
        Some((d, t)) => (d, t.trim()),
        None => return None,
    };
    let date = if is_valid_date(d) {
        d.to_string()
    } else {
        let sep = if d.contains('/') { '/' } else { '-' };
        let p: Vec<&str> = d.split(sep).collect();
        if p.len() != 3 {
            return None;
        }
        let cand = if p[0].len() == 4 {
            format!("{}-{:0>2}-{:0>2}", p[0], p[1], p[2])
        } else {
            format!("{}-{:0>2}-{:0>2}", p[2], p[1], p[0]) // DD/MM/AAAA
        };
        if !is_valid_date(&cand) { return None; }
        cand
    };
    let time = if is_valid_time(t) {
        t.to_string()
    } else if t.len() <= 5 {
        let c = format!("{:0>5}:00", t);
        if is_valid_time(&c) { c } else { return None; }
    } else {
        return None;
    };
    Some(format!("{date} {time}"))
}

/// Número en formato simple (acepta coma decimal).
fn normalize_number(s: &str, comma_decimal_ok: bool) -> Option<String> {
    let t = s.trim();
    let t = if comma_decimal_ok { t.replace(',', ".") } else { t.to_string() };
    if is_plain_number(&t) { Some(t) } else { None }
}

/// Qué es cada columna (posición en el CSV → índice destino) y en qué línea empiezan los datos.
fn read_header(first: &[String], lines: &[&str], delim: char, log: &mut IssueLog) -> Result<(Vec<Option<usize>>, usize), Rejection> {
    // ¿Hay cabecera? No, si la primera celda es una fecha; tampoco si es una fila dañada: empieza
    // por una cifra y no nombra ninguna columna.
    let has_header = normalize_datetime(&first[0]).is_none()
        && (first.iter().any(|h| column_index(h).is_some()) || !first[0].starts_with(|c: char| c.is_ascii_digit()));
    let map: Vec<Option<usize>>;
    let data_start;
    if has_header {
        map = first.iter().map(|h| column_index(h)).collect();
        data_start = 1;
        let present: Vec<usize> = map.iter().flatten().copied().collect();
        let mut missing: Vec<&str> = Vec::new();
        for need in std::iter::once(0usize).chain(2..17) {
            if !present.contains(&need) {
                missing.push(COLUMNS[need]);
            }
        }
        if !missing.is_empty() {
            let msg = format!("Faltan columnas obligatorias: {}.", missing.join(", "));
            return Err(Rejection::simple("MISSING_COLUMN", msg));
        }
        for (i, m) in map.iter().enumerate() {
            if m.is_none() {
                log.push(Issue::new(1, Severity::Warning, "UNKNOWN_COLUMN", format!("La columna «{}» no se reconoce y se ignora.", first[i])));
            }
        }
    } else {
        data_start = 0;
        // el ancho lo marca la primera línea entera, no una que esté dañada
        let Some(width) = lines.iter().map(|l| split_line(l, delim).len()).find(|n| matches!(n, 17 | 18)) else {
            let msg = format!("Sin cabecera se esperaban 17 o 18 columnas y hay {}. Añade una cabecera con los nombres de columna.", first.len());
            return Err(Rejection::simple("WRONG_FIELD_COUNT", msg));
        };
        map = (0..width).map(Some).collect();
    }
    Ok((map, data_start))
}

/// Convierte las celdas de la línea `ln` en una fila; si no sirve, anota por qué.
fn parse_row(ln: usize, cells: &[String], map: &[Option<usize>], comma_dec: bool, rounded: &mut usize, log: &mut IssueLog) -> Option<Row> {
    if cells.len() != map.len() {
        log.push(Issue::new(ln, Severity::Error, "WRONG_FIELD_COUNT", format!("tiene {} columnas y se esperaban {}.", cells.len(), map.len())));
        return None;
    }
    let mut dst: Vec<Option<&str>> = vec![None; 18];
    for (c, m) in cells.iter().zip(map) {
        if let Some(i) = m { dst[*i] = Some(c.as_str()); }
    }
    let mut row: Row = vec![String::new(); 18];
    let mut ok = true;
    let fail = |code: &str, msg: String, log: &mut IssueLog, ok: &mut bool| {
        log.push(Issue::new(ln, Severity::Error, code, msg));
        *ok = false;
    };
    match dst[0].and_then(normalize_datetime) {
        Some(dt) => row[0] = dt,
        None => fail("BAD_DATE", format!("la fecha «{}» no se entiende (usa AAAA-MM-DD HH:MM:SS).", dst[0].unwrap_or("")), log, &mut ok),
    }
    row[1] = match dst[1] {
        Some(s) if !s.is_empty() => {
            if is_valid_station(s) { s.to_string() } else { fail("BAD_STATION", format!("la estación «{s}» tiene caracteres no permitidos."), log, &mut ok); String::new() }
        }
        _ => STATION_ID.to_string(),
    };
    for (i, spec) in SPECS.iter().enumerate() {
        let raw = dst[2 + i].unwrap_or("");
        if raw.is_empty() {
            fail("EMPTY_VALUE", format!("falta el valor de {}.", spec.label), log, &mut ok);
            continue;
        }
        match normalize_number(raw, comma_dec) {
            Some(n) => {
                let v: f64 = n.parse().unwrap();
                if let Some(m) = check_range(i, v) {
                    fail("OUT_OF_RANGE", format!("{m}."), log, &mut ok);
                } else if let Some(whole) = round_integer(i, &n) {
                    row[2 + i] = whole;
                    *rounded += 1;
                } else {
                    row[2 + i] = n;
                }
            }
            None => fail("BAD_NUMBER", format!("{}: «{raw}» no es un número.", spec.label), log, &mut ok),
        }
    }
    ok.then_some(row)
}

pub fn parse_csv(source_name: &str, bytes: &[u8]) -> Result<Vec<ParsedFile>, Rejection> {
    let rej = |code: &str, msg: &str| Rejection::simple(code, msg);
    if bytes.is_empty() {
        return Err(rej("EMPTY", "El archivo está vacío."));
    }
    if bytes.iter().filter(|b| **b == 0).count() > 0 {
        return Err(rej("NOT_TEXT", "No parece un CSV: contiene datos binarios."));
    }
    let text = match std::str::from_utf8(bytes) {
        Ok(t) => t,
        Err(_) => return Err(rej("NOT_UTF8", "El texto no está en UTF-8. Guárdalo como «CSV UTF-8» y vuelve a intentarlo.")),
    };
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let lines: Vec<(usize, &str)> = text.lines().enumerate().map(|(i, l)| (i + 1, l.trim())).filter(|(_, l)| !l.is_empty()).collect();
    if lines.is_empty() {
        return Err(rej("EMPTY", "El archivo no tiene ninguna fila."));
    }
    let just: Vec<&str> = lines.iter().map(|(_, l)| *l).collect();
    let Some(delim) = detect_delimiter(&just) else {
        return Err(rej("NOT_CSV", "No se reconoce el separador de columnas (se esperaba coma, punto y coma o tabulador)."));
    };
    let first = split_line(lines[0].1, delim);
    let comma_dec = delim != ',';

    let mut log = IssueLog::default();
    let (map, data_start) = read_header(&first, &just, delim, &mut log)?;

    let mut days: BTreeMap<String, BTreeMap<(String, String), Row>> = BTreeMap::new();
    let (mut dup, mut rounded) = (0usize, 0usize);
    for (ln, line) in &lines[data_start..] {
        let Some(mut row) = parse_row(*ln, &split_line(line, delim), &map, comma_dec, &mut rounded, &mut log) else {
            continue;
        };
        let date = row[0][..10].to_string();
        row[17] = format!("{date}.txt");
        let day = days.entry(date).or_default();
        let key = (row[0].clone(), row[1].clone());
        if day.contains_key(&key) { dup += 1; } else { day.insert(key, row); }
    }
    if dup > 0 {
        log.push(Issue::new(0, Severity::Warning, "DUPLICATE_ROWS", format!("{dup} filas repetidas (misma estación, fecha y hora) se ignoraron.")));
    }
    if rounded > 0 {
        log.push(rounded_issue(rounded));
    }
    if days.is_empty() {
        return Err(Rejection {
            reason: format!("«{source_name}» no tiene ninguna fila utilizable."),
            issues: log.items,
            error_count: log.errors.max(1),
        });
    }
    let (errors, warnings) = (log.errors, log.warnings);
    let mut files: Vec<ParsedFile> = days
        .into_iter()
        .map(|(date, rows)| ParsedFile {
            file_name: format!("{date}.txt"),
            date,
            source: "csv".into(),
            rows: rows.into_values().collect(),
            issues: Vec::new(),
            error_count: 0,
            warning_count: 0,
        })
        .collect();
    files[0].issues = log.items;
    files[0].error_count = errors;
    files[0].warning_count = warnings;
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::{parse, to_csv, rows_to_csv};

    fn real() -> crate::ParsedFile {
        parse("2021-10-16.txt", include_str!("../tests/fixtures/2021-10-16.txt")).unwrap()
    }

    #[test]
    fn roundtrip_app_csv_without_header() {
        let p = real();
        let back = parse_csv("x.csv", to_csv(&p).as_bytes()).unwrap();
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].rows, p.rows);
        assert_eq!(back[0].error_count, 0);
    }

    #[test]
    fn semicolon_decimal_comma_header_permuted_bom_and_spanish_dates() {
        let csv = "\u{feff}fecha;estacion;Dn;Dm;Dx;Sn;Sm;Sx;temperatura;humedad;presion;Rc;Rd;Ri;Hc;Hd;Hi\r\n\
                   16/10/2021 03:00;;022;017;347;0,1;0,2;0,2;27,3;76,7;1,0094;0,00;0;0,0;0,0;0;0,0\r\n";
        let f = parse_csv("x.csv", csv.as_bytes()).unwrap();
        assert_eq!(f[0].rows[0][0], "2021-10-16 03:00:00");
        assert_eq!(f[0].rows[0][1], "meteo_IGA");
        assert_eq!(f[0].rows[0][5], "0.1");
        assert_eq!(f[0].file_name, "2021-10-16.txt");
    }

    #[test]
    fn two_stations_keep_their_rows() {
        let mut rows = real().rows[..2].to_vec();
        let mut other = rows.clone();
        other.iter_mut().for_each(|r| r[1] = "otra".into());
        rows.extend(other);
        let f = parse_csv("x.csv", rows_to_csv(&rows).as_bytes()).unwrap();
        assert_eq!(f[0].rows.len(), 4);
        assert_eq!(f[0].warning_count, 0);
    }

    #[test]
    fn decimal_integers_are_rounded_and_reported() {
        let mut row = real().rows[0].clone();
        row[3] = "21.6".into(); // dirección media
        row[12] = "9.4".into(); // duración de la lluvia
        let f = parse_csv("x.csv", rows_to_csv(&[row]).as_bytes()).unwrap();
        assert_eq!((f[0].rows[0][3].as_str(), f[0].rows[0][12].as_str()), ("022", "9"));
        assert_eq!(f[0].issues[0].code, "ROUNDED");
    }

    #[test]
    fn multi_day_splits() {
        let p = real();
        let mut rows = p.rows[..2].to_vec();
        let mut other = rows[0].clone();
        other[0] = "2021-10-17 00:00:00".into();
        rows.push(other);
        let f = parse_csv("x.csv", rows_to_csv(&rows).as_bytes()).unwrap();
        assert_eq!(f.len(), 2);
    }

    #[test]
    fn explains_why_it_cannot_be_used() {
        let e = parse_csv("x.csv", b"fecha,temperatura\n2021-10-16 00:00:00,20\n").unwrap_err();
        assert!(e.reason.contains("Faltan columnas"), "{}", e.reason);
        assert!(parse_csv("x.csv", b"").is_err());
        assert!(parse_csv("x.csv", &[0u8, 1, 2]).is_err());
        assert!(parse_csv("x.csv", b"a,b,c\n1,2,3\n").is_err()); // sin columnas válidas
        let hpa = to_csv(&real()).lines().next().unwrap().replace("1.0094", "1009.4");
        let e = parse_csv("x.csv", hpa.as_bytes()).unwrap_err();
        assert!(e.issues[0].message.contains("presión"), "{:?}", e.issues);
        let short = "2021-10-16 00:00:00,meteo_IGA,1,2\n";
        assert_eq!(parse_csv("x.csv", short.as_bytes()).unwrap_err().issues[0].code, "WRONG_FIELD_COUNT");
        let badnum = to_csv(&real()).lines().next().unwrap().replace(",27.3,", ",abc,");
        assert!(parse_csv("x.csv", badnum.as_bytes()).unwrap_err().issues[0].message.contains("temperatura"));
    }

    #[test]
    fn bad_rows_are_skipped_good_kept() {
        let mut csv = to_csv(&real());
        csv.push_str("2021-13-45 00:00:00,meteo_IGA,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,x.txt\n");
        let f = parse_csv("x.csv", csv.as_bytes()).unwrap();
        assert_eq!(f[0].rows.len(), 720);
        assert_eq!(f[0].error_count, 1);
    }
}
