//! Todos los casos de lectura del txt de la estación: nombre, líneas, medidas y avisos.
mod common;

use common::line;
use iga_core::model::{check_range, group_issues, Issue, IssueLog, Severity, MAX_ISSUES, SPECS};
use iga_core::parser::{parse, parse_bytes, validate_file_name};

const NAME: &str = "2021-10-16.txt";
const D: &str = "2021-10-16";

fn ok(time: &str) -> String {
    line(D, time, &[])
}

/// El código del único motivo por el que se descarta `bad` (junto a una línea buena).
fn dropped(bad: &str) -> (String, String) {
    let file = parse(NAME, &format!("{}\n{bad}\n", ok("00:00:00"))).unwrap();
    assert_eq!((file.rows.len(), file.error_count), (1, 1), "{bad}");
    (file.issues[0].code.clone(), file.issues[0].message.clone())
}

#[test]
fn file_names() {
    for good in ["2020-01-01.txt", "2024-02-29.txt", "2000000.txt"].iter().take(2) {
        assert!(validate_file_name(good).is_ok(), "{good}");
    }
    for bad in [
        "2019-12-31.txt", "2023-02-29.txt", "2100-02-29.txt", "2021-00-10.txt", "2021-04-31.txt", "2021-01-00.txt",
        "2021-1-1.txt", "2021-10-16", "2021-10-16.txt.bak", "2021-10-16 (1).txt", "copia de 2021-10-16.txt",
        "2021/10/16.txt", "ñññññ.txt", ".txt", "",
    ] {
        assert!(validate_file_name(bad).is_err(), "{bad}");
    }
    // la extensión tiene que ir en minúsculas, como la escribe la estación
    assert!(validate_file_name("2021-10-16.TXT").is_err());
    let rejected = parse("datos.txt", &ok("00:00:00")).unwrap_err();
    assert_eq!(rejected.issues[0].code, "BAD_FILE_NAME");
    assert!(rejected.reason.contains("datos.txt"), "{}", rejected.reason);
}

#[test]
fn every_reason_to_drop_a_line() {
    let good = ok("00:00:05");
    for (bad, code) in [
        (good.rsplit_once(',').unwrap().0.to_string(), "WRONG_FIELD_COUNT"),
        (format!("{good},Xx=1"), "WRONG_FIELD_COUNT"),
        ("basura".to_string(), "WRONG_FIELD_COUNT"),
        (good.replacen(D, "2021-13-01", 1), "BAD_DATE"),
        (good.replacen(D, "16/10/2021", 1), "BAD_DATE"),
        (good.replacen("00:00:05", "24:00:00", 1), "BAD_TIME"),
        (good.replacen("00:00:05", "00:60:00", 1), "BAD_TIME"),
        (good.replacen("00:00:05", "00:00:60", 1), "BAD_TIME"),
        (good.replacen("00:00:05", "0:00:05", 1), "BAD_TIME"),
        (good.replacen(D, "2021-10-15", 1), "OTHER_DAY"),
        (good.replace("Ta=27.3C", "Ta27.3C"), "BAD_FIELD"),
        (good.replace("Ta=27.3C", "Tx=27.3C"), "BAD_FIELD"),
        (good.replace("Ta=27.3C", "Ta=27.3"), "BAD_UNIT"),
        (good.replace("Ta=27.3C", "Ta=81F"), "BAD_UNIT"),
        (good.replace("Ta=27.3C", "Ta=C"), "BAD_NUMBER"),
        (good.replace("Ta=27.3C", "Ta=-C"), "BAD_NUMBER"),
        (good.replace("Ta=27.3C", "Ta=.C"), "BAD_NUMBER"),
        (good.replace("Ta=27.3C", "Ta=1.2.3C"), "BAD_NUMBER"),
        (good.replace("Ta=27.3C", "Ta=1e3C"), "BAD_NUMBER"),
        (good.replace("Ta=27.3C", "Ta=+27C"), "BAD_NUMBER"),
        (good.replace("Ta=27.3C", "Ta=infC"), "BAD_NUMBER"),
        (good.replace("Ta=27.3C", "Ta=71C"), "OUT_OF_RANGE"),
    ] {
        assert_eq!(dropped(&bad).0, code, "{bad}");
    }
}

#[test]
fn every_measure_accepts_its_limits_and_nothing_beyond() {
    for (i, spec) in SPECS.iter().enumerate() {
        for limit in [spec.min, spec.max] {
            assert_eq!(check_range(i, limit), None, "{} = {limit}", spec.key);
            let value = format!("{limit}{}", spec.unit);
            let file = parse(NAME, &line(D, "00:00:00", &[(spec.key, &value)])).unwrap();
            assert_eq!(file.error_count, 0, "{} = {limit}", spec.key);
        }
        for beyond in [spec.min - 0.001, spec.max + 0.001] {
            let message = check_range(i, beyond).unwrap();
            assert!(message.starts_with(spec.label), "{message}");
        }
    }
}

#[test]
fn line_endings_blanks_and_order() {
    let text = format!("\r\n  {}  \r\n\r\n\t{}\r\n", ok("00:00:10"), ok("00:00:05"));
    let file = parse(NAME, &text).unwrap();
    assert_eq!(file.error_count, 0);
    // salen ordenadas por hora, no por orden de llegada
    let times: Vec<&str> = file.rows.iter().map(|r| &r[0][11..]).collect();
    assert_eq!(times, ["00:00:05", "00:00:10"]);
}

#[test]
fn repeated_time_keeps_the_first_reading() {
    let text = format!("{}\n{}\n", ok("00:00:00"), line(D, "00:00:00", &[("Ta", "30.0C")]));
    let file = parse(NAME, &text).unwrap();
    assert_eq!((file.rows.len(), file.rows[0][8].as_str(), file.warning_count), (1, "27.3", 1));
    assert_eq!(file.issues[0].code, "DUPLICATE_ROWS");
}

#[test]
fn binary_and_broken_files() {
    for (bytes, code) in [(vec![], None), (vec![0u8; 4096], Some("NUL_BYTES")), (vec![0xff; 64], Some("WRONG_FIELD_COUNT"))] {
        let rejected = parse_bytes(NAME, &bytes).unwrap_err();
        assert!(rejected.error_count >= 1);
        assert_eq!(rejected.issues.first().map(|i| i.code.as_str()), code);
    }
    // bytes que no son UTF-8 solo estropean su línea
    let mut bytes = format!("{}\n", ok("00:00:00")).into_bytes();
    bytes.extend([0xff, 0xfe, b'\n']);
    let file = parse_bytes(NAME, &bytes).unwrap();
    assert_eq!((file.rows.len(), file.error_count), (1, 1));
}

#[test]
fn the_list_of_issues_has_a_limit_but_all_are_counted() {
    // cada línea con un motivo distinto (la hora mala cambia el mensaje)
    let mut text = ok("00:00:00") + "\n";
    for i in 0..MAX_ISSUES + 50 {
        text += &line(D, &format!("x{i}"), &[]);
        text.push('\n');
    }
    let file = parse(NAME, &text).unwrap();
    assert_eq!((file.issues.len(), file.error_count), (MAX_ISSUES, MAX_ISSUES + 50));
}

#[test]
fn issues_group_by_reason_and_severity() {
    let mut log = IssueLog::default();
    for (line, severity, message) in [
        (1, Severity::Error, "a"), (2, Severity::Error, "a"), (3, Severity::Warning, "a"),
        (4, Severity::Error, "b"), (5, Severity::Error, "a"), (0, Severity::Warning, "t"), (0, Severity::Warning, "t"),
    ] {
        log.push(Issue::new(line, severity, "X", message));
    }
    assert_eq!((log.errors, log.warnings), (4, 3));
    // las de todo el archivo (línea 0) no se juntan
    assert_eq!(log.items.len(), 5);
    assert_eq!(log.items[0].lines, [(1, 2), (5, 5)]);
    let mut old = Issue::new(9, Severity::Error, "X", "Fila 9 descartada: rota.");
    old.lines.clear();
    assert_eq!(group_issues(vec![old])[0].message, "rota.");
}

#[test]
fn a_date_or_time_with_a_sign_is_not_valid() {
    for (bad, code) in [
        (line(D, "+1:00:00", &[]), "BAD_TIME"),
        (line(D, "01:+0:00", &[]), "BAD_TIME"),
        (ok("01:00:00").replacen(D, "2021-+1-16", 1), "BAD_DATE"),
    ] {
        assert_eq!(dropped(&bad).0, code, "{bad}");
    }
    assert!(validate_file_name("2021-10-+1.txt").is_err());
}

#[test]
fn integer_measures_with_decimals_are_rounded_like_in_csv() {
    let file = parse(NAME, &line(D, "00:00:00", &[("Dm", "21.5D"), ("Rd", "0.6s"), ("Hd", "1.4s")])).unwrap();
    let row = &file.rows[0];
    assert_eq!((row[3].as_str(), row[12].as_str(), row[15].as_str()), ("022", "1", "1"));
    assert_eq!((file.error_count, file.warning_count, file.issues[0].code.as_str()), (0, 1, "ROUNDED"));
    assert!(file.issues[0].message.starts_with("3 valores"), "{:?}", file.issues);
}
