//! Resumen por hora de los registros (la estación mide cada 5 s: 17 280 filas/día).
use crate::model::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Resolution {
    /// Un registro por hora (valor por defecto).
    #[default]
    Hour,
    /// Todos los registros tal como llegan.
    Original,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Aggregated {
    pub rows: Vec<Row>,
    /// Hora (`AAAA-MM-DD HH`) que aún no está completa: no se incluye.
    pub open_hour: Option<String>,
    /// Horas con pocas muestras, en lenguaje llano.
    pub notes: Vec<String>,
}

fn secs(dt: &str) -> u32 {
    let p = |r: std::ops::Range<usize>| dt[r].parse::<u32>().unwrap_or(0);
    p(11..13) * 3600 + p(14..16) * 60 + p(17..19)
}

/// Media circular (vectorial) en grados: 350° y 10° dan 0°, no 180°.
pub fn circular_mean(deg: &[f64]) -> f64 {
    let (s, c) = deg.iter().fold((0.0, 0.0), |(s, c), d| {
        let r = d.to_radians();
        (s + r.sin(), c + r.cos())
    });
    let m = s.atan2(c).to_degrees();
    if m < 0.0 { m + 360.0 } else { m }
}

fn fmt(v: f64, dec: usize, width_dir: bool) -> String {
    let s = format!("{:.*}", dec, v);
    if width_dir {
        // direcciones como 3 dígitos (022), igual que el txt; 360 se queda en 360.
        let n = v.round() as i64;
        format!("{:03}", n)
    } else {
        s
    }
}

/// Paso típico entre muestras (mediana), para detectar horas con huecos.
fn typical_step(rows: &[&Row]) -> u32 {
    let mut deltas: Vec<u32> = Vec::new();
    let mut prev: Option<(&str, u32)> = None;
    for r in rows {
        let t = secs(&r[0]);
        if let Some((d, pt)) = prev {
            if d == &r[0][..10] && t > pt {
                deltas.push(t - pt);
            }
        }
        prev = Some((&r[0][..10], t));
    }
    deltas.sort_unstable();
    deltas.get(deltas.len() / 2).copied().unwrap_or(5).max(1)
}

/// La fila que resume las muestras `g` de una hora y estación.
fn summarize_hour(hour: &str, station: &str, g: &[&Row]) -> Row {
    let col = |c: usize| -> Vec<f64> { g.iter().filter_map(|r| r[c].parse::<f64>().ok()).collect() };
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let mut row: Row = vec![format!("{hour}:00:00"), station.to_string()];
    for (i, spec) in SPECS.iter().enumerate() {
        let v = col(2 + i);
        let (value, dir) = match spec.key {
            "Dn" | "Sn" => (v.iter().cloned().fold(f64::INFINITY, f64::min), spec.key == "Dn"),
            "Dx" | "Sx" => (v.iter().cloned().fold(f64::NEG_INFINITY, f64::max), spec.key == "Dx"),
            "Dm" => (circular_mean(&v), true),
            // Los contadores (lluvia/granizo y sus duraciones) se reinician en cada
            // mensaje de la estación: el total de la hora es la suma. (Supuesto a confirmar.)
            "Rc" | "Rd" | "Hc" | "Hd" => (v.iter().sum(), false),
            _ => (mean(&v), false),
        };
        row.push(fmt(value, spec.dec, dir));
    }
    row.push(g[0][17].clone());
    row
}

/// Resume a una fila por hora. `now` = "AAAA-MM-DD HH:MM:SS" local. La hora en
/// curso (y las futuras) no se incluyen. Una hora pasada se da por completa solo si
/// sus muestras llegan al final, hay datos posteriores de su estación o ya pasó su día: así un
/// archivo a medias no sube un promedio parcial que luego no se puede corregir.
pub fn aggregate_hourly(rows: &[Row], now: &str) -> Aggregated {
    let mut groups: BTreeMap<(String, String), Vec<&Row>> = BTreeMap::new();
    let mut stations: BTreeMap<&str, Vec<&Row>> = BTreeMap::new();
    for r in rows {
        groups.entry((r[0][..13].to_string(), r[1].clone())).or_default().push(r);
        stations.entry(r[1].as_str()).or_default().push(r);
    }
    // Cada estación mide a su ritmo y llega hasta donde llega: (paso, última hora).
    let pace: BTreeMap<&str, (u32, &str)> = stations
        .iter()
        .map(|(s, r)| (*s, (typical_step(r), r.iter().map(|r| &r[0][..13]).max().unwrap_or(""))))
        .collect();

    let now_hour = now.get(..13).unwrap_or("9999-99-99 99");
    let today = now.get(..10).unwrap_or("9999-99-99");
    let mut out = Vec::new();
    let mut open_hour = None;
    let mut notes = Vec::new();

    for ((hour, station), g) in &groups {
        let (step, last_hour) = pace[station.as_str()];
        let expected = (3600 / step) as usize;
        let reaches_end = g.iter().any(|r| secs(&r[0]) % 3600 >= 3600u32.saturating_sub(step));
        let complete = reaches_end || hour.as_str() < last_hour || &hour[..10] < today;
        if hour.as_str() >= now_hour || !complete {
            open_hour = Some(hour.clone());
            continue;
        }
        if g.len() * 10 < expected * 9 {
            notes.push(format!("{}:00 tiene {} de {} muestras posibles", hour, g.len(), expected));
        }
        out.push(summarize_hour(hour, station, g));
    }
    Aggregated { rows: out, open_hour, notes }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse;

    #[test]
    fn circular_mean_wraps() {
        let m = circular_mean(&[350.0, 10.0]);
        assert!(m < 1.0 || m > 359.0, "{m}");
    }

    #[test]
    fn real_hour_collapses_to_one_row() {
        let p = parse("2021-10-16.txt", include_str!("../tests/fixtures/2021-10-16.txt")).unwrap();
        assert_eq!(p.rows.len(), 720);
        let a = aggregate_hourly(&p.rows, "2021-10-16 05:00:00");
        assert_eq!(a.rows.len(), 1);
        assert_eq!(a.rows[0].len(), 18);
        assert_eq!(a.rows[0][0], "2021-10-16 00:00:00");
        assert!(a.notes.is_empty() && a.open_hour.is_none());
        // temperatura media entre mín y máx de la hora
        let t: Vec<f64> = p.rows.iter().map(|r| r[8].parse().unwrap()).collect();
        let tm: f64 = a.rows[0][8].parse().unwrap();
        assert!(tm >= t.iter().cloned().fold(f64::MAX, f64::min) && tm <= t.iter().cloned().fold(f64::MIN, f64::max));
    }

    #[test]
    fn half_hour_waits_for_more_data_or_the_next_day() {
        let mut rows = parse("2021-10-16.txt", include_str!("../tests/fixtures/2021-10-16.txt")).unwrap().rows;
        rows.truncate(360); // 00:00:00 – 00:29:55
        let a = aggregate_hourly(&rows, "2021-10-16 05:00:00");
        assert!(a.rows.is_empty(), "el reloj pasó, pero faltan datos");
        assert_eq!(a.open_hour.as_deref(), Some("2021-10-16 00"));
        assert_eq!(aggregate_hourly(&rows, "2021-10-17 00:00:00").rows.len(), 1);
        let mut later = rows[0].clone();
        later[0] = "2021-10-16 01:00:00".into();
        rows.push(later);
        let a = aggregate_hourly(&rows, "2021-10-16 05:00:00");
        assert_eq!(a.rows.len(), 1);
        assert_eq!(a.open_hour.as_deref(), Some("2021-10-16 01"));
    }

    #[test]
    fn each_station_closes_its_own_hours() {
        let mut rows = parse("2021-10-16.txt", include_str!("../tests/fixtures/2021-10-16.txt")).unwrap().rows;
        // la otra estación mide desfasada 2 s y va por delante: no cierra la hora de la primera
        let mut other = rows.clone();
        other.iter_mut().for_each(|r| {
            r[1] = "otra".into();
            let s = r[0][17..19].parse::<u32>().unwrap() + 2;
            r[0].replace_range(17..19, &format!("{s:02}"));
        });
        let mut later = other[0].clone();
        later[0] = "2021-10-16 01:00:02".into();
        rows.truncate(360);
        rows.extend(other);
        rows.push(later);
        let a = aggregate_hourly(&rows, "2021-10-16 05:00:00");
        assert_eq!(a.rows.len(), 1);
        assert_eq!(a.rows[0][1], "otra");
        assert!(a.notes.is_empty(), "{:?}", a.notes);
    }

    #[test]
    fn current_hour_is_left_open_and_gaps_noted() {
        let p = parse("2021-10-16.txt", include_str!("../tests/fixtures/2021-10-16.txt")).unwrap();
        let a = aggregate_hourly(&p.rows, "2021-10-16 00:30:00");
        assert!(a.rows.is_empty());
        assert_eq!(a.open_hour.as_deref(), Some("2021-10-16 00"));
        let few: Vec<Row> = p.rows.iter().step_by(3).cloned().collect();
        let a = aggregate_hourly(&few, "2021-10-17 00:00:00");
        assert_eq!(a.rows.len(), 1);
        assert_eq!(a.notes.len(), 0); // el paso pasa a ser 15 s: sigue "completa"
        let mut gap = p.rows.clone();
        gap.truncate(300);
        assert_eq!(aggregate_hourly(&gap, "2021-10-17 00:00:00").notes.len(), 1);
    }
}
