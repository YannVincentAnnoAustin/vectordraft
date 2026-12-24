//! Measures from Excel workbooks. The workbooks are built here; all names and numbers are made up.

use std::fmt::Write as _;
use std::io::Write as _;

use schnitt_kern::recipe::{FormulaError, Measures, MeasuresError};

/// A zip archive of the files, packed.
fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut out, mut list) = (vec![], vec![]);
    let short = |v: &mut Vec<u8>, n: usize| v.extend(u16::try_from(n).unwrap_or(u16::MAX).to_le_bytes());
    let long = |v: &mut Vec<u8>, n: usize| v.extend(u32::try_from(n).unwrap_or(u32::MAX).to_le_bytes());
    for (name, content) in files {
        let mut packer = flate2::write::DeflateEncoder::new(vec![], flate2::Compression::default());
        assert!(packer.write_all(content).is_ok());
        let packed = packer.finish().unwrap_or_default();
        let mut sum = flate2::Crc::new();
        sum.update(content);
        let at = out.len();
        let head = |v: &mut Vec<u8>| {
            short(v, 20);
            short(v, 0);
            short(v, 8);
            long(v, 0);
            v.extend(sum.sum().to_le_bytes());
            long(v, packed.len());
            long(v, content.len());
            short(v, name.len());
            short(v, 0);
        };
        out.extend(b"PK\x03\x04");
        head(&mut out);
        out.extend(name.as_bytes());
        out.extend(&packed);
        list.extend(b"PK\x01\x02");
        short(&mut list, 20);
        head(&mut list);
        list.extend([0; 10]);
        long(&mut list, at);
        list.extend(name.as_bytes());
    }
    let start = out.len();
    out.extend(&list);
    out.extend(b"PK\x05\x06\0\0\0\0");
    short(&mut out, files.len());
    short(&mut out, files.len());
    long(&mut out, list.len());
    long(&mut out, start);
    short(&mut out, 0);
    out
}

fn escaped(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// One sheet from rows of cells. A cell is nothing, a number, or by its first character: `=12` a
/// formula with a kept value, `=` alone one without, `~` a formula that shows nothing, `#` an error,
/// `'` an inline text, `r` + `a|b` a shared rich text, anything else a shared text.
fn sheet(rows: &[&[&str]], shared: &mut Vec<String>) -> String {
    let mut xml = String::from(r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>"#);
    for (y, row) in rows.iter().enumerate() {
        let _ = write!(xml, r#"<row r="{}">"#, y + 1);
        for (x, cell) in row.iter().enumerate() {
            if cell.is_empty() {
                continue;
            }
            let r = format!("{}{}", char::from(b'A' + u8::try_from(x).unwrap_or_default()), y + 1);
            let mut text = |t: String| {
                shared.push(t);
                format!(r#"<c r="{r}" t="s"><v>{}</v></c>"#, shared.len() - 1)
            };
            let one = if *cell == "=" {
                format!(r#"<c r="{r}"><f>1+1</f><v></v></c>"#)
            } else if let Some(v) = cell.strip_prefix('=') {
                format!(r#"<c r="{r}"><f>A1</f><v>{v}</v></c>"#)
            } else if *cell == "~" {
                format!(r#"<c r="{r}" t="str"><f>""</f><v></v></c>"#)
            } else if cell.starts_with('#') {
                format!(r#"<c r="{r}" t="e"><f>A0</f><v>{cell}</v></c>"#)
            } else if let Some(t) = cell.strip_prefix('\'') {
                format!(r#"<c r="{r}" t="inlineStr"><is><t>{}</t></is></c>"#, escaped(t))
            } else if let Some(runs) = cell.strip_prefix("r:") {
                let runs: String = runs.split('|').map(|t| format!("<r><rPr><b/></rPr><t>{}</t></r>", escaped(t))).collect();
                text(format!("{runs}<rPh><t>x</t></rPh>"))
            } else if cell.parse::<f64>().is_ok() {
                format!(r#"<c r="{r}"><v>{cell}</v></c>"#)
            } else {
                text(format!("<t>{}</t>", escaped(cell)))
            };
            xml.push_str(&one);
        }
        xml.push_str("</row>");
    }
    xml + "</sheetData></worksheet>"
}

/// A workbook of the named sheets.
fn book(sheets: &[(&str, &[&[&str]])]) -> Vec<u8> {
    let mut shared = vec![];
    let mut files: Vec<(String, String)> = vec![];
    let (mut listed, mut links) = (String::new(), String::new());
    for (i, (name, rows)) in sheets.iter().enumerate() {
        let n = i + 1;
        let _ = write!(listed, r#"<sheet name="{name}" sheetId="{n}" r:id="rId{n}"/>"#);
        let _ = write!(links, r#"<Relationship Id="rId{n}" Type="http://x/relationships/worksheet" Target="worksheets/sheet{n}.xml"/>"#);
        files.push((format!("xl/worksheets/sheet{n}.xml"), sheet(rows, &mut shared)));
    }
    let workbook = format!(
        r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://x/relationships"><sheets>{listed}</sheets></workbook>"#
    );
    files.push(("xl/workbook.xml".into(), workbook));
    files.push(("xl/_rels/workbook.xml.rels".into(), format!("<Relationships>{links}</Relationships>")));
    let strings: String = shared.iter().map(|s| format!("<si>{s}</si>")).collect();
    files.push(("xl/sharedStrings.xml".into(), format!("<sst>{strings}</sst>")));
    let files: Vec<(&str, &[u8])> = files.iter().map(|(n, c)| (n.as_str(), c.as_bytes())).collect();
    zip(&files)
}

fn one(rows: &[&[&str]]) -> Measures {
    let read = Measures::read_xlsx(&book(&[("Maße", rows)]));
    assert!(read.is_ok(), "{read:?}");
    read.unwrap_or_default()
}

fn of(m: &Measures, name: &str) -> Option<f64> {
    m.get(name).and_then(schnitt_kern::recipe::Measure::given)
}

const HEADS: &[&str] = &["Kürzel", "Name", "Körpermaß", "Zugabe", "Konstruktionsmaß", "Bemerkung"];

#[test]
fn a_table_below_titles_is_read_with_its_inputs() {
    let m = one(&[
        &["Maßsatz Probe"],
        &[],
        &["Passformklasse", "3"],
        &["'Position im Zugabenbereich (0 bis 1)", "", "0,25"],
        &[],
        &["", "r:Kür|zel", "'Name", " körper maß ", "ZUGABE", "Konstruktions-nein", "@Konstruktionsmaß (cm)", "Bemerkung"],
        &["", "Oberkörper"],
        &["", "@Zz", "r:Zett |lang", "81", "=2.5", "", "=83.5", "ein Hinweis"],
        &["", "Qq", "Ku", "16,5"],
        &[],
        &["", "Noch ein Titel"],
        &["", "Leer", "Nicht gemessen", "0", "", "~"],
    ]);
    let names: Vec<&str> = m.list.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["Zz", "Qq", "Leer", "Zugabe_Zz", "Konstr_Zz", "Konstr_Qq", "Passformklasse", "Zugabenposition"]);
    let zz = m.get("@Zz").unwrap();
    assert_eq!((zz.full_name.as_str(), zz.note.as_str()), ("Zett lang", "ein Hinweis"));
    assert_eq!((of(&m, "Zz"), of(&m, "Konstr_Zz"), of(&m, "Zugabe_Zz")), (Some(83.5), Some(83.5), Some(2.5)));
    assert_eq!((of(&m, "Qq"), of(&m, "Leer")), (Some(16.5), None));
    assert_eq!((of(&m, "Passformklasse"), of(&m, "Zugabenposition")), (Some(3.0), Some(0.25)));
    assert!(m.troubles.is_empty(), "{:?}", m.troubles);
    assert!((m.scale - 1.0).abs() < 1e-12);
}

#[test]
fn fitted_measures_keep_the_body_and_others_take_the_construction() {
    let m = one(&[
        HEADS,
        &["Bu", "", "80", "7", "=87"],
        // The construction measure counts, also when it is not body plus ease.
        &["Tu", "", "60", "4", "65"],
        &["Zz", "", "30", "2", "=32"],
        &["Yy", "", "30", "2"],
        &["Ww", "", "", "", "44"],
        &["Hu", "", "", "", "99"],
        &["Vv", "", "", "3"],
        // Worked out without a body measure: nothing but the ease.
        &["Rb", "", "", "1.5", "=1.5"],
    ]);
    let both = |n: &str| (of(&m, n), of(&m, &format!("Konstr_{n}")));
    assert_eq!(both("Bu"), (Some(80.0), Some(87.0)));
    assert_eq!(both("Tu"), (Some(60.0), Some(65.0)));
    assert_eq!(both("Zz"), (Some(32.0), Some(32.0)));
    assert_eq!(both("Yy"), (Some(32.0), Some(32.0)));
    assert_eq!(both("Ww"), (Some(44.0), Some(44.0)));
    assert_eq!(both("Hu"), (Some(99.0), Some(99.0)));
    assert_eq!(both("Vv"), (None, None));
    assert_eq!(both("Rb"), (None, None));
}

#[test]
fn a_row_of_the_table_counts_instead_of_the_one_worked_out() {
    let m = one(&[HEADS, &["Bu", "", "80", "7"], &["Konstr_Bu", "", "", "", "90"], &["Zugabe_Bu", "", "", "", "10"], &["Bu", "", "81"]]);
    assert_eq!((of(&m, "Bu"), of(&m, "Konstr_Bu"), of(&m, "Zugabe_Bu")), (Some(80.0), Some(90.0), Some(10.0)));
    assert_eq!(m.troubles, [("Bu".to_owned(), FormulaError::Several("Bu".to_owned()))]);
}

#[test]
fn what_cannot_be_read_is_not_given_and_named() {
    let m = one(&[
        &["Passformklasse", "="],
        HEADS,
        &["Aa", "", "=", "1", "="],
        &["Bu", "", "#REF!", "2", "90"],
        &["Cc", "", "viel"],
        // A date Excel made of a typed number.
        &["Dd", "", "46158"],
        &["Ee", "", "12", "#DIV/0!"],
        &["Ff", "", "-", "", "20"],
    ]);
    for name in ["Aa", "Konstr_Aa", "Bu", "Cc", "Dd", "Ee", "Passformklasse"] {
        assert_eq!(of(&m, name), None, "{name}");
    }
    assert_eq!((of(&m, "Konstr_Bu"), of(&m, "Ff")), (Some(90.0), Some(20.0)));
    let why = |name: &str| m.troubles.iter().find(|t| t.0 == name).unwrap().1.clone();
    assert_eq!(why("Aa"), FormulaError::NotCalculated { cell: "E3".into() });
    assert!(why("Aa").to_string().contains("save it once"));
    assert_eq!(why("Passformklasse"), FormulaError::NotCalculated { cell: "B1".into() });
    assert_eq!(why("Bu"), FormulaError::CellError { cell: "C4".into(), error: "#REF!".into() });
    assert_eq!(why("Cc"), FormulaError::NotANumber { cell: "C5".into(), text: "viel".into() });
    assert!(matches!(why("Dd"), FormulaError::NotANumber { .. }));
    assert_eq!(why("Ee"), FormulaError::CellError { cell: "D7".into(), error: "#DIV/0!".into() });
}

#[test]
fn a_table_of_construction_measures_alone_is_enough() {
    let m = one(&[&["KÜRZEL", "Konstruktionsmaß"], &["Bu", "104"], &["Zz", "7"]]);
    assert_eq!((of(&m, "Bu"), of(&m, "Konstr_Bu"), of(&m, "Zz")), (Some(104.0), Some(104.0), Some(7.0)));
}

#[test]
fn ten_centimetres_stay_ten_whatever_the_units() {
    for rows in [
        &[&["Einheit", "mm"][..], &["Kürzel", "Körpermaß"], &["Zz", "100"]][..],
        &[&["Kürzel", "Körpermaß (mm)"], &["Zz", "100"]],
        &[&["Einheit: cm"], &["Kürzel", "Körpermaß in mm"], &["Zz", "10"]],
        &[&["Kürzel", "Körpermaß"], &["Zz", "10"]],
        &[&["Kürzel", "Körpermaß [inch]"], &["Zz", "3.937007874015748"]],
    ] {
        let m = one(rows);
        assert!((of(&m, "Zz").unwrap() * m.scale - 10.0).abs() < 1e-9, "{rows:?}");
    }
    for rows in [&[&["Einheit", "Elle"][..], HEADS][..], &[&["Kürzel", "Körpermaß (mm)", "Zugabe (cm)"]]] {
        assert!(matches!(Measures::read_xlsx(&book(&[("M", rows)])), Err(MeasuresError::Unit(_))), "{rows:?}");
    }
}

#[test]
fn the_first_of_two_tables_is_read_and_both_are_told() {
    let classes: &[&[&str]] = &[&["Maß", "Klasse", "von", "bis"], &["Bu", "1", "1", "3"]];
    let first: &[&[&str]] = &[&["Kürzel", "Körpermaß"], &["Zz", "11"]];
    let second: &[&[&str]] = &[&["Kürzel", "Körpermaß"], &["Zz", "22"]];
    let m = Measures::read_xlsx(&book(&[("Passformklassen", classes), ("Anna", first), ("Berta", second)])).unwrap();
    assert_eq!((of(&m, "Zz"), m.sheets.as_slice()), (Some(11.0), ["Anna".to_owned(), "Berta".to_owned()].as_slice()));
    assert_eq!(Measures::read_xlsx(&book(&[("Passformklassen", classes)])), Err(MeasuresError::NoTable));
}

#[test]
fn either_kind_of_file_is_read_by_what_is_in_it() {
    let xlsx = book(&[("M", &[&["Kürzel", "Körpermaß"], &["Zz", "11"]])]);
    let smis = "\u{feff}<smis><unit>cm</unit><body-measurements><m name=\"@Zz\" value=\"11\"/></body-measurements></smis>";
    for (bytes, name) in [(xlsx.as_slice(), "a.xlsx"), (&xlsx, "without ending"), (smis.as_bytes(), "a.smis")] {
        assert_eq!(of(&Measures::read(bytes, name).unwrap(), "Zz"), Some(11.0), "{name}");
    }
    let old = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1];
    for (bytes, name) in [(&old[..], "a.xlsx"), (&old, "a"), (b"whatever", "A.XLS")] {
        assert_eq!(Measures::read(bytes, name), Err(MeasuresError::OldExcel), "{name}");
    }
    assert!(Measures::read(b"nothing", "a.xlsx").is_err());
    assert!(Measures::read(&[0xff, 0xfe, 0], "a.smis").is_err());
}

#[test]
fn a_broken_or_cut_file_is_an_error() {
    let good = book(&[("M", &[HEADS, &["Zz", "", "11"]])]);
    for cut in [0, 3, 30, good.len() / 2, good.len() - 1] {
        assert!(Measures::read_xlsx(&good[..cut]).is_err(), "{cut}");
    }
    // A spoiled byte anywhere gives an error or the same measures, never others and never a panic.
    let before = Measures::read_xlsx(&good).unwrap();
    for at in 0..good.len() {
        let mut bad = good.clone();
        bad[at] ^= 0x55;
        if let Ok(m) = Measures::read_xlsx(&bad) {
            assert_eq!(m.list, before.list, "{at}");
        }
    }
    assert!(Measures::read_xlsx(&zip(&[("xl/workbook.xml", b"<workbook>")])).is_err());
}

#[test]
fn a_bomb_is_stopped() {
    let large = vec![b' '; 17_000_000];
    let bomb = zip(&[("xl/workbook.xml", large.as_slice()), ("xl/_rels/workbook.xml.rels", b"<a/>")]);
    assert!(bomb.len() < 100_000);
    assert_eq!(Measures::read_xlsx(&bomb), Err(MeasuresError::TooBig));
    // Too many cells in a small file.
    let row: Vec<&str> = vec!["1"; 26];
    let rows: Vec<&[&str]> = vec![&row; 8000];
    assert_eq!(Measures::read_xlsx(&book(&[("M", &rows)])), Err(MeasuresError::TooBig));
    // Elements in each other without end.
    let deep = "<a>".repeat(100_000);
    let _ = Measures::read_xlsx(&zip(&[("xl/workbook.xml", deep.as_bytes()), ("xl/_rels/workbook.xml.rels", b"<a/>")]));
}
