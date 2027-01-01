//! Todos los casos de lectura de un CSV.
mod common;

use common::{csv_row, CSV_HEADER, CSV_VALUES};
use iga_core::csv_input::{normalize_datetime, parse_csv};
use iga_core::model::{Rejection, SPECS, STATION_ID};
use iga_core::ParsedFile;

const AT: &str = "2021-10-16 00:00:00";

fn read(text: &str) -> Result<Vec<ParsedFile>, Rejection> {
    parse_csv("x.csv", text.as_bytes())
}

fn with_header(rows: &[String]) -> String {
    format!("{CSV_HEADER}\n{}\n", rows.join("\n"))
}

#[test]
fn files_that_cannot_be_read_say_why() {
    for (bytes, code) in [
        (&b""[..], "EMPTY"),
        (b"\n \r\n\t\n", "EMPTY"),
        (b"\xef\xbb\xbf", "EMPTY"),
        (b"a,b\0c", "NOT_TEXT"),
        (b"fecha,temperatura\n2021-10-16 00:00:00,2\xf3\n", "NOT_UTF8"),
        (b"solo una columna\notra\n", "NOT_CSV"),
        (b"fecha,temperatura\n", "MISSING_COLUMN"),
        (b"1,2,3\n", "WRONG_FIELD_COUNT"),
        (b"2021-10-16 00:00:00,meteo_IGA,1\n", "WRONG_FIELD_COUNT"),
    ] {
        let rejected = parse_csv("x.csv", bytes).unwrap_err();
        assert_eq!(rejected.issues[0].code, code, "{:?}", String::from_utf8_lossy(bytes));
    }
    // cabecera correcta y ninguna fila
    let rejected = read(CSV_HEADER).unwrap_err();
    assert_eq!((rejected.error_count, rejected.reason.contains("ninguna fila utilizable")), (1, true));
}

#[test]
fn missing_columns_are_named() {
    let rejected = read("fecha;Dn\n16/10/2021 03:00;1\n").unwrap_err();
    for column in ["wind_ave_dir", "temperature", "hail_intensity"] {
        assert!(rejected.reason.contains(column), "{}", rejected.reason);
    }
    assert!(!rejected.reason.contains("wind_min_dir"), "{}", rejected.reason);
}

#[test]
fn every_header_name_is_understood() {
    // por nombre de columna de la BD
    let names: Vec<&str> = SPECS.iter().map(|s| s.column).collect();
    let file = read(&format!("date_time,{}\n{AT},{CSV_VALUES}\n", names.join(","))).unwrap();
    assert_eq!(file[0].rows[0][1], STATION_ID);
    // alias en español e inglés, con tildes, mayúsculas, comillas y espacios
    let rest = "Dn,Dm,Dx,Sn,Sm,Sx,Rc,Rd,Ri,Hc,Hd,Hi";
    let values = "021,080,108,0.2,0.4,0.6,0.00,0,0.0,0.0,0,0.0";
    for [date, station, temperature, humidity, pressure, source] in [
        ["fecha", "estacion", "temperatura", "humedad", "presion", "archivo"],
        ["\"Fecha y Hora\"", "ID-Estación", "Temp", "Humidity", "Presión", "Nombre.Archivo"],
        ["Timestamp", "Station", "TEMPERATURE", "HUMEDAD", "pressure", "file"],
        ["datetime", "id_station", "Ta", "Ua", "Pa", "file_name"],
        ["date", "id estacion", "temp", "humedad", "presion", "archivo"],
        ["fecha-hora", "estación", "temperature", "humidity", "pressure", "file"],
    ] {
        let text = format!("{date},{station},{temperature},{humidity},{pressure},{source},{rest}\n{AT},e1,27.3,76.7,1.0094,viejo.txt,{values}\n");
        let file = read(&text).unwrap_or_else(|r| panic!("{date}: {}", r.reason));
        let row = &file[0].rows[0];
        assert_eq!((row[1].as_str(), row[8].as_str(), row[17].as_str()), ("e1", "27.3", "2021-10-16.txt"));
        assert_eq!(file[0].warning_count, 0, "{date}");
    }
}

#[test]
fn unknown_columns_are_ignored_with_a_warning() {
    let file = read(&format!("{CSV_HEADER},nota\n{},hola\n", csv_row(AT, "e1"))).unwrap();
    assert_eq!((file[0].rows.len(), file[0].warning_count, file[0].issues[0].code.as_str()), (1, 1, "UNKNOWN_COLUMN"));
}

#[test]
fn delimiters_and_quotes() {
    for delimiter in [",", ";", "\t"] {
        let text = with_header(&[csv_row(AT, "e1")]).replace(',', delimiter);
        assert_eq!(read(&text).unwrap()[0].rows[0][8], "27.3", "{delimiter:?}");
    }
    let quoted = format!("\"{}\"", csv_row(AT, "e1").replace(',', "\",\""));
    assert_eq!(read(&with_header(&[quoted])).unwrap()[0].rows[0][1], "e1");
    // comilla doble dentro de comillas: se lee como una comilla, y esa estación no vale
    let rejected = read(&with_header(&[csv_row(AT, "\"e\"\"1\"")])).unwrap_err();
    assert!(rejected.issues[0].message.contains("e\"1"), "{:?}", rejected.issues);
    // una coma decimal solo vale si la coma no separa columnas
    let text = with_header(&[csv_row(AT, "e1")]).replace(',', ";").replace("27.3", "27,3");
    assert_eq!(read(&text).unwrap()[0].rows[0][8], "27.3");
    let text = with_header(&[csv_row(AT, "e1").replace("27.3", "\"27,3\"")]);
    assert_eq!(read(&text).unwrap_err().issues[0].code, "BAD_NUMBER");
}

#[test]
fn every_reason_to_drop_a_row() {
    let good = csv_row(AT, "e1");
    let long = "e".repeat(65);
    for (bad, code) in [
        (format!("{good},1"), "WRONG_FIELD_COUNT"),
        (good.rsplit_once(',').unwrap().0.to_string(), "WRONG_FIELD_COUNT"),
        (csv_row("ayer", "e1"), "BAD_DATE"),
        (csv_row("", "e1"), "BAD_DATE"),
        (csv_row(AT, "estación"), "BAD_STATION"),
        (csv_row(AT, "dos palabras"), "BAD_STATION"),
        (csv_row(AT, &long), "BAD_STATION"),
        (csv_row(AT, "\"a,b\""), "BAD_STATION"),
        (good.replace(",27.3,", ",,"), "EMPTY_VALUE"),
        (good.replace(",27.3,", ",n/a,"), "BAD_NUMBER"),
        (good.replace(",27.3,", ",99,"), "OUT_OF_RANGE"),
    ] {
        let file = read(&with_header(&[csv_row("2021-10-16 00:00:05", "e1"), bad.clone()])).unwrap();
        assert_eq!((file[0].rows.len(), file[0].error_count), (1, 1), "{bad}");
        assert_eq!((file[0].issues[0].code.as_str(), file[0].issues[0].line), (code, 3), "{bad}");
    }
    for station in ["e".repeat(64), "Est_1.b-2".to_string(), String::new()] {
        assert!(read(&with_header(&[csv_row(AT, &station)])).is_ok(), "{station}");
    }
}

#[test]
fn headerless_files() {
    // 17 columnas: sin el nombre de archivo
    let file = read(&format!("{}\n", csv_row(AT, "e1"))).unwrap();
    assert_eq!((file[0].rows[0].len(), file[0].rows[0][17].as_str()), (18, "2021-10-16.txt"));
}

#[test]
fn date_formats() {
    for (input, want) in [
        ("2021-10-16 03:04:05", "2021-10-16 03:04:05"),
        ("  2021-10-16T03:04:05Z ", "2021-10-16 03:04:05"),
        ("2021-10-16 03:04:05.999", "2021-10-16 03:04:05"),
        ("2021-10-16 03:04", "2021-10-16 03:04:00"),
        ("2021-10-16 3:04", "2021-10-16 03:04:00"),
        ("16/10/2021 03:04", "2021-10-16 03:04:00"),
        ("6/1/2021 03:04", "2021-01-06 03:04:00"),
        ("16-10-2021 03:04", "2021-10-16 03:04:00"),
        ("2021/10/6 03:04", "2021-10-06 03:04:00"),
    ] {
        assert_eq!(normalize_datetime(input).as_deref(), Some(want), "{input}");
    }
    for bad in [
        "", "2021-10-16", "2021-10-16 ", "03:04:05", "2021-10-16 25:00", "2021-10-16 03", "2021-10-16 03:04:05+00:00",
        "31/02/2021 00:00", "10/16/2021 00:00", "16.10.2021 00:00", "16/10/21 00:00", "2021-10 00:00",
    ] {
        assert_eq!(normalize_datetime(bad), None, "{bad}");
    }
}

#[test]
fn days_stations_duplicates_and_order() {
    let file = read(&with_header(&[
        csv_row("2021-10-17 00:00:00", "e1"),
        csv_row("2021-10-16 00:00:05", "e1"),
        csv_row("2021-10-16 00:00:00", "e1"),
        csv_row("2021-10-16 00:00:00", "e2"),
        csv_row("16/10/2021 00:00", "e1"), // la misma lectura escrita de otra forma
        "roto".to_string(),
    ]))
    .unwrap();
    assert_eq!(file.iter().map(|f| f.date.as_str()).collect::<Vec<_>>(), ["2021-10-16", "2021-10-17"]);
    assert_eq!(file[0].rows.len(), 3);
    assert!(file[0].rows.windows(2).all(|w| w[0][0] <= w[1][0]));
    // los avisos del archivo van una sola vez, en el primer día
    assert_eq!((file[0].error_count, file[0].warning_count), (1, 1));
    assert_eq!((file[1].error_count, file[1].warning_count, file[1].issues.len()), (0, 0, 0));
}

#[test]
fn integer_measures_with_decimals_are_rounded() {
    let row = csv_row(AT, "e1").replace(",021,", ",21.5,").replace(",0,0.0,0.0,0,", ",0.6,0.0,0.0,1.4,");
    let file = read(&with_header(&[row])).unwrap();
    let r = &file[0].rows[0];
    assert_eq!((r[2].as_str(), r[12].as_str(), r[15].as_str()), ("022", "1", "1"));
    assert!(file[0].issues[0].message.starts_with("3 valores"), "{:?}", file[0].issues);
}

#[test]
fn one_broken_line_does_not_hide_the_delimiter() {
    for delimiter in [";", "\t"] {
        let good = csv_row(AT, "e1").replace(',', delimiter);
        let broken = format!("2021-10-16 00:00:05{delimiter}e1");
        let header = CSV_HEADER.replace(',', delimiter);
        for text in [format!("{header}\n{good}\n{broken}\n"), format!("{header}\n{broken}\n{good}\n")] {
            let files = read(&text).unwrap_or_else(|r| panic!("{delimiter:?}: {}", r.reason));
            assert_eq!((files[0].rows.len(), files[0].error_count), (1, 1), "{delimiter:?}");
        }
    }
    // con «;», coma decimal y sin cabecera, la coma no se toma por separador
    let row = csv_row(AT, "e1").replace(',', ";").replace('.', ",");
    let files = read(&format!("{row}\n2021-10-16 00:00:05;e1;0,2\n")).unwrap();
    assert_eq!((files[0].rows[0][8].as_str(), files[0].error_count), ("27.3", 1));
}

#[test]
fn a_broken_first_row_does_not_reject_a_headerless_file() {
    let good = csv_row(AT, "e1");
    for broken in ["2021-1\u{1a}-16,e1", "2021-10", "2021-13-45 00:00:00,e1,1"] {
        let files = read(&format!("{broken}\n{good}\n")).unwrap_or_else(|r| panic!("{broken}: {}", r.reason));
        assert_eq!((files[0].rows.len(), files[0].error_count, files[0].issues[0].line), (1, 1, 1), "{broken}");
    }
    // una cabecera que no se reconoce sigue siendo una cabecera: no se adivina el orden
    let unknown = vec!["col"; 17].join(",");
    assert_eq!(read(&format!("{unknown}\n{good}\n")).unwrap_err().issues[0].code, "MISSING_COLUMN");
}
