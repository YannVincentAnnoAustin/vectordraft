//! Tables of measures kept in Excel workbooks (`.xlsx`): a zip of XML files.
//!
//! The table may stand on any sheet, at any place: it begins with a row of headings that has
//! “Kürzel” and “Körpermaß” and/or “Konstruktionsmaß”; “Name”, “Zugabe” and “Bemerkung” are read
//! too. Every row below it with a short name is a measure, until the sheet ends. Above the table the
//! sheet may hold “Passformklasse” and “Position im Zugabenbereich”, each with its value to the
//! right; they become the measures `Passformklasse` and `Zugabenposition`. The unit is cm unless a
//! heading says otherwise (“Körpermaß (mm)”) or a cell “Einheit” with `mm` next to it.
//!
//! **What a row means.** Pattern files ask for `X` and for `Konstr_X`. With the body measure B, the
//! ease Z and the construction measure K of the row `X`:
//!
//! * `Konstr_X` is K; without K it is B+Z; without both it is not given.
//! * `X` is B for the measures of the table of fit classes ([`FITTED`]), whose ease the patterns
//!   take through `Konstr_X`; without B it is K. Every other measure is the same as `Konstr_X`.
//! * A row `Konstr_X` of the table itself counts instead of the one worked out here. The same goes
//!   for `Zugabe_X`, which is otherwise the Zugabe of the row `X`.
//!
//! A cell that is empty or 0 is not given. A K that is nothing but the ease, with no body measure,
//! is not given either. A formula is read by the value Excel kept of it.

use std::collections::{BTreeMap, HashMap};
use std::io::Read as _;
use std::rc::Rc;

use roxmltree::{Document, Node as Element};

use super::formula::FormulaError;
use super::measures::{MOST_MEASURES, Measure, Measures, MeasuresError, bare};

/// The measures that have an ease in the table of fit classes.
pub const FITTED: [&str; 7] = ["Bu", "Tu", "Hu", "Rh", "Rb", "Ad", "Bb"];

/// The largest workbook that is read (bytes).
const LARGEST: usize = 20_000_000;
/// The most one file inside it may unpack to, and all of them together.
const LARGEST_PART: u64 = 16_000_000;
const LARGEST_ALL: u64 = 40_000_000;
/// The most files inside a workbook.
const MOST_PARTS: usize = 2000;
/// The most sheets, filled cells of all sheets together, and shared texts.
const MOST_SHEETS: usize = 64;
const MOST_CELLS: usize = 200_000;
const MOST_TEXTS: usize = 100_000;
/// The longest text of a cell that is kept (characters).
const LONGEST_TEXT: usize = 500;
/// The last column Excel knows.
const COLUMNS: usize = 16_384;
/// No measure of a person is longer (cm). Excel turns a typed “16.5” into a date in German, which
/// is a number in the tens of thousands.
const LONGEST_MEASURE: f64 = 1000.0;

fn broken(what: &str) -> MeasuresError {
    MeasuresError::NotExcel(what.to_owned())
}

/// The files inside a zip archive, unpacked only when asked for.
struct Zip<'a> {
    bytes: &'a [u8],
    /// Name to method, checksum, packed size and place of its header.
    parts: HashMap<String, (u16, u32, usize, usize)>,
    /// How much may still be unpacked.
    left: u64,
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    b.get(at..at.checked_add(2)?)?.try_into().ok().map(u16::from_le_bytes)
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    b.get(at..at.checked_add(4)?)?.try_into().ok().map(u32::from_le_bytes)
}

fn size_at(b: &[u8], at: usize) -> Option<usize> {
    u32_at(b, at).and_then(|v| usize::try_from(v).ok())
}

impl<'a> Zip<'a> {
    fn open(bytes: &'a [u8]) -> Result<Self, MeasuresError> {
        let cut = || broken("it is cut off or damaged");
        // The record at the end may be followed by a comment.
        let from = bytes.len().saturating_sub(22 + usize::from(u16::MAX));
        let tail = bytes.get(from..).ok_or_else(cut)?;
        let end = from + tail.windows(4).rposition(|w| w == b"PK\x05\x06").ok_or_else(cut)?;
        let count = usize::from(u16_at(bytes, end + 10).ok_or_else(cut)?);
        // The record has to be there to its end.
        let comment = usize::from(u16_at(bytes, end + 20).ok_or_else(cut)?);
        if end + 22 + comment > bytes.len() {
            return Err(cut());
        }
        if count > MOST_PARTS {
            return Err(MeasuresError::TooBig);
        }
        let mut at = size_at(bytes, end + 16).ok_or_else(cut)?;
        let mut parts = HashMap::new();
        for _ in 0..count {
            if bytes.get(at..at.saturating_add(4)) != Some(b"PK\x01\x02") {
                return Err(cut());
            }
            let short = |o: usize| u16_at(bytes, at.saturating_add(o)).ok_or_else(cut);
            let long = |o: usize| size_at(bytes, at.saturating_add(o)).ok_or_else(cut);
            let method = short(10)?;
            let sum = u32_at(bytes, at.saturating_add(16)).ok_or_else(cut)?;
            let (packed, name_len) = (long(20)?, usize::from(short(28)?));
            let next = 46 + name_len + usize::from(short(30)?) + usize::from(short(32)?);
            let header = long(42)?;
            let name = bytes.get(at.saturating_add(46)..at.saturating_add(46 + name_len)).ok_or_else(cut)?;
            parts.insert(String::from_utf8_lossy(name).into_owned(), (method, sum, packed, header));
            at = at.saturating_add(next);
        }
        Ok(Self { bytes, parts, left: LARGEST_ALL })
    }

    /// The text of the file `name`, None when there is none.
    fn text(&mut self, name: &str) -> Result<Option<String>, MeasuresError> {
        let Some(&(method, sum, packed, header)) = self.parts.get(name) else { return Ok(None) };
        let cut = || broken("it is cut off or damaged");
        let skip = |o: usize| u16_at(self.bytes, header.saturating_add(o)).map(usize::from).ok_or_else(cut);
        let start = header.saturating_add(30 + skip(26)? + skip(28)?);
        let data = self.bytes.get(start..start.saturating_add(packed)).ok_or_else(cut)?;
        let most = LARGEST_PART.min(self.left);
        let mut out = vec![];
        // One more than allowed tells a file that is too large from one that just fits. The sizes the
        // archive claims are not believed.
        match method {
            0 => data.take(most + 1).read_to_end(&mut out),
            8 => flate2::read::DeflateDecoder::new(data).take(most + 1).read_to_end(&mut out),
            _ => return Err(broken("it is packed in an unknown way")),
        }
        .map_err(|_| cut())?;
        let size = out.len() as u64;
        if size > most {
            return Err(MeasuresError::TooBig);
        }
        self.left -= size;
        let mut check = flate2::Crc::new();
        check.update(&out);
        if check.sum() != sum {
            return Err(cut());
        }
        String::from_utf8(out).map(Some).map_err(|_| broken("its text is not UTF-8"))
    }
}

fn parse(text: &str) -> Result<Document<'_>, MeasuresError> {
    Document::parse(text).map_err(|e| broken(&e.to_string()))
}

/// What a cell holds. Empty ones are not kept.
#[derive(Clone, Debug)]
enum Value {
    Number(f64),
    Text(Rc<str>),
    /// An error such as `#REF!`.
    Error(Rc<str>),
    /// A formula that was never worked out.
    Uncalculated,
}

/// The filled cells of one sheet, by row and column, from 0.
type Cells = BTreeMap<(usize, usize), Value>;

/// The text of a shared or inline string. Rich text is split into runs; the reading aid of East Asian
/// text (`rPh`) is not part of it.
fn rich_text(e: Element<'_, '_>) -> Rc<str> {
    let runs = e.children().flat_map(|c| if c.has_tag_name("r") { c.children().collect() } else { vec![c] });
    let text = runs.filter(|n| n.has_tag_name("t")).filter_map(|n| n.text()).flat_map(str::chars);
    text.take(LONGEST_TEXT).collect::<String>().into()
}

/// The column of a cell reference such as `AB12`.
fn column(reference: &str) -> Option<usize> {
    let mut column = 0usize;
    for letter in reference.chars().take_while(char::is_ascii_alphabetic) {
        column = column.checked_mul(26)?.checked_add(usize::try_from(u32::from(letter.to_ascii_uppercase()) - u32::from('A') + 1).ok()?)?;
        if column > COLUMNS {
            return None;
        }
    }
    column.checked_sub(1)
}

/// The address of a cell, such as `C7`.
fn address((row, mut column): (usize, usize)) -> String {
    let mut letters = vec![];
    loop {
        letters.push(char::from(b'A' + u8::try_from(column % 26).unwrap_or_default()));
        let Some(next) = (column / 26).checked_sub(1) else { break };
        column = next;
    }
    format!("{}{}", letters.iter().rev().collect::<String>(), row.saturating_add(1))
}

fn read_sheet(text: &str, shared: &[Rc<str>], left: &mut usize) -> Result<Cells, MeasuresError> {
    let document = parse(text)?;
    let mut cells = Cells::new();
    let rows = document.root_element().children().filter(|n| n.has_tag_name("sheetData")).flat_map(|d| d.children());
    let mut row = 0usize;
    for r in rows.filter(|n| n.has_tag_name("row")) {
        // Rows and cells may leave out where they are: then they follow the one before.
        row = r.attribute("r").and_then(|n| n.parse::<usize>().ok()).map_or(row, |n| n.saturating_sub(1));
        let mut next = 0;
        for c in r.children().filter(|n| n.has_tag_name("c")) {
            let at = c.attribute("r").and_then(column).unwrap_or(next);
            next = at.saturating_add(1);
            let child = |tag: &str| c.children().find(|n| n.has_tag_name(tag));
            let formula = child("f").is_some();
            let v = child("v").map(|v| v.text().unwrap_or_default());
            let kind = c.attribute("t").unwrap_or("n");
            let value = match (kind, v) {
                ("inlineStr", _) => child("is").map(|s| Value::Text(rich_text(s))),
                // An empty text is the result of a formula that shows nothing.
                ("str", Some(v)) => Some(Value::Text(v.chars().take(LONGEST_TEXT).collect::<String>().into())),
                (_, None | Some("")) => formula.then_some(Value::Uncalculated),
                ("s", Some(v)) => {
                    let text = v.trim().parse::<usize>().ok().and_then(|i| shared.get(i));
                    Some(Value::Text(text.ok_or_else(|| broken("a text of a cell is missing"))?.clone()))
                }
                ("e", Some(v)) => Some(Value::Error(v.chars().take(20).collect::<String>().into())),
                ("n" | "b", Some(v)) => Some(Value::Number(v.trim().parse().map_err(|_| broken("a number cannot be read"))?)),
                (_, Some(v)) => Some(Value::Text(v.chars().take(LONGEST_TEXT).collect::<String>().into())),
            };
            let empty = matches!(&value, Some(Value::Text(t)) if t.trim().is_empty());
            let Some(value) = value.filter(|_| !empty) else { continue };
            *left = left.checked_sub(1).ok_or(MeasuresError::TooBig)?;
            cells.insert((row, at), value);
        }
        row = row.saturating_add(1);
    }
    Ok(cells)
}

/// The sheets of a workbook with their names, in their order, hidden ones last.
fn sheets(bytes: &[u8]) -> Result<Vec<(String, Cells)>, MeasuresError> {
    let mut zip = Zip::open(bytes)?;
    let no_book = || broken("there is no workbook in it");
    let book = zip.text("xl/workbook.xml")?.ok_or_else(no_book)?;
    let links = zip.text("xl/_rels/workbook.xml.rels")?.ok_or_else(no_book)?;
    let links = parse(&links)?;
    let inside = |target: &str| target.strip_prefix('/').map_or_else(|| format!("xl/{target}"), str::to_owned);
    let links: Vec<(&str, &str, String)> = links
        .root_element()
        .children()
        .filter_map(|r| Some((r.attribute("Id")?, r.attribute("Type").unwrap_or_default(), inside(r.attribute("Target")?))))
        .collect();
    let texts = links.iter().find(|l| l.1.ends_with("/sharedStrings")).map_or("xl/sharedStrings.xml", |l| l.2.as_str());
    let mut shared: Vec<Rc<str>> = vec![];
    if let Some(text) = zip.text(texts)? {
        let document = parse(&text)?;
        for item in document.root_element().children().filter(|n| n.has_tag_name("si")) {
            if shared.len() >= MOST_TEXTS {
                return Err(MeasuresError::TooBig);
            }
            shared.push(rich_text(item));
        }
    }
    let book = parse(&book)?;
    let mut listed: Vec<Element<'_, '_>> = book.descendants().filter(|n| n.has_tag_name("sheet")).collect();
    if listed.len() > MOST_SHEETS {
        return Err(MeasuresError::TooBig);
    }
    listed.sort_by_key(|s| s.attribute("state").is_some_and(|state| state != "visible"));
    let mut left = MOST_CELLS;
    let mut sheets = vec![];
    for sheet in listed {
        let id = sheet.attributes().find(|a| a.name() == "id").map(|a| a.value());
        let Some(link) = links.iter().find(|l| Some(l.0) == id && l.1.ends_with("/worksheet")) else { continue };
        let text = zip.text(&link.2)?.ok_or_else(|| broken("a sheet is missing"))?;
        sheets.push((sheet.attribute("name").unwrap_or_default().to_owned(), read_sheet(&text, &shared, &mut left)?));
    }
    Ok(sheets)
}

/// A heading or a label as it is compared: small letters without spaces, `@`, umlauts and what
/// stands in brackets; and the unit it names.
fn plain(text: &str) -> (String, Option<&'static str>) {
    let lower = text.to_lowercase();
    let (mut name, mut aside, mut deep) = (String::new(), String::new(), 0usize);
    for c in lower.chars() {
        match c {
            '(' | '[' => deep += 1,
            ')' | ']' => deep = deep.saturating_sub(1),
            c if c.is_whitespace() || "@:*".contains(c) => {}
            c if deep > 0 => aside.push(c),
            'ä' => name.push_str("ae"),
            'ö' => name.push_str("oe"),
            'ü' => name.push_str("ue"),
            'ß' => name.push_str("ss"),
            '\u{308}' => name.push('e'),
            c => name.push(c),
        }
    }
    let mut unit = ["cm", "mm", "inch"].into_iter().find(|u| aside == *u || aside.strip_prefix("in") == Some(*u));
    for (end, u) in [("incm", "cm"), ("inmm", "mm"), ("ininch", "inch")] {
        if let Some(rest) = name.strip_suffix(end) {
            unit = Some(u);
            name.truncate(rest.len());
        }
    }
    (name, unit)
}

fn text_at(cells: &Cells, at: (usize, usize)) -> String {
    match cells.get(&at) {
        Some(Value::Text(t)) => t.trim().to_owned(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

/// The number of a cell, None for an empty one.
fn number(cells: &Cells, at: (usize, usize)) -> Result<Option<f64>, FormulaError> {
    let cell = || address(at);
    let number = match cells.get(&at) {
        None => return Ok(None),
        Some(Value::Uncalculated) => return Err(FormulaError::NotCalculated { cell: cell() }),
        Some(Value::Error(e)) => return Err(FormulaError::CellError { cell: cell(), error: e.to_string() }),
        Some(Value::Number(n)) => Some(*n),
        Some(Value::Text(t)) => {
            let t = t.trim();
            // A dash stands for nothing.
            if ["", "-", "–", "—"].contains(&t) {
                return Ok(None);
            }
            let digits = t.chars().all(|c| c.is_ascii_digit() || ".,+-".contains(c));
            digits.then(|| t.replace(',', ".").parse().ok()).flatten()
        }
    };
    let wrong = || FormulaError::NotANumber { cell: cell(), text: text_at(cells, at).chars().take(40).collect() };
    number.filter(|n| n.is_finite()).map(Some).ok_or_else(wrong)
}

/// Where the headings of a table stand.
struct Table {
    row: usize,
    name: usize,
    full_name: Option<usize>,
    body: Option<usize>,
    ease: Option<usize>,
    built: Option<usize>,
    note: Option<usize>,
    units: Vec<&'static str>,
}

/// The column of a heading, its word and its unit.
type Heading = (usize, String, Option<&'static str>);

/// The first row of headings of a sheet.
fn table(cells: &Cells) -> Option<Table> {
    let mut rows: BTreeMap<usize, Vec<Heading>> = BTreeMap::new();
    for (&(row, column), value) in cells {
        let Value::Text(text) = value else { continue };
        let (word, unit) = plain(text);
        if ["kuerzel", "name", "koerpermass", "zugabe", "konstruktionsmass", "bemerkung"].contains(&word.as_str()) {
            rows.entry(row).or_default().push((column, word, unit));
        }
    }
    rows.into_iter().find_map(|(row, heads)| {
        let of = |word: &str| heads.iter().find(|h| h.1 == word).map(|h| h.0);
        let (body, built) = (of("koerpermass"), of("konstruktionsmass"));
        let name = of("kuerzel").filter(|_| body.is_some() || built.is_some())?;
        let units = heads.iter().filter_map(|h| h.2).collect();
        Some(Table { row, name, full_name: of("name"), body, ease: of("zugabe"), built, note: of("bemerkung"), units })
    })
}

/// Centimetres to one unit of the sheet: what a cell “Einheit” says, or else the headings.
fn scale(cells: &Cells, table: &Table) -> Result<f64, MeasuresError> {
    let said = cells.iter().find_map(|(&(row, column), value)| {
        let Value::Text(text) = value else { return None };
        let text = text.trim();
        let (word, rest) = text.split_once(':').unwrap_or((text, ""));
        if plain(word).0 != "einheit" {
            return None;
        }
        let beside = || cells.range((row, column + 1)..(row, COLUMNS)).next().map(|(at, _)| text_at(cells, *at));
        Some(rest.trim().to_owned()).filter(|r| !r.is_empty()).or_else(beside)
    });
    let units = said.map_or_else(|| table.units.iter().map(|u| (*u).to_owned()).collect(), |u| vec![u]);
    let mut scales = units.iter().map(|u| match u.trim().to_lowercase().as_str() {
        "cm" => Ok(1.0),
        "mm" => Ok(0.1),
        "inch" => Ok(2.54),
        _ => Err(MeasuresError::Unit(u.chars().take(40).collect())),
    });
    let first = scales.next().unwrap_or(Ok(1.0))?;
    for other in scales {
        if other? != first {
            return Err(MeasuresError::Unit(units.join(", ")));
        }
    }
    Ok(first)
}

/// A measure of a cell: not given (None), a number, or why it cannot be told.
type Told = Result<Option<f64>, FormulaError>;

struct Row {
    name: String,
    full_name: String,
    note: String,
    body: Told,
    ease: Told,
    built: Told,
}

/// The rows below the headings. A row without a short name, and a title between them, is none.
fn rows(cells: &Cells, table: &Table, scale: f64) -> Result<Vec<Row>, MeasuresError> {
    let mut names: Vec<usize> = cells.keys().filter(|(r, c)| *r > table.row && *c == table.name).map(|(r, _)| *r).collect();
    names.dedup();
    let mut rows = vec![];
    for row in names {
        let at = |column: usize| (row, column);
        let text = |column: Option<usize>| column.map(|c| text_at(cells, at(c))).unwrap_or_default();
        let value = |column: Option<usize>| -> Told {
            let Some(column) = column else { return Ok(None) };
            match number(cells, at(column))? {
                Some(n) if n.abs() * scale > LONGEST_MEASURE => Err(FormulaError::NotANumber { cell: address(at(column)), text: n.to_string() }),
                n => Ok(n),
            }
        };
        let given = |column| value(column).map(|v| v.filter(|v| *v != 0.0));
        let name = bare(&text(Some(table.name)));
        let (full_name, body, ease, built) = (text(table.full_name), given(table.body), value(table.ease), given(table.built));
        let nothing = [&body, &ease, &built].iter().all(|v| **v == Ok(None));
        if name.is_empty() || plain(&name).0 == "kuerzel" || (nothing && (full_name.is_empty() || name.contains(char::is_whitespace))) {
            continue;
        }
        if rows.len() >= MOST_MEASURES {
            return Err(MeasuresError::TooMany);
        }
        rows.push(Row { name, full_name, note: text(table.note), body, ease, built });
    }
    Ok(rows)
}

/// The rows of a table as the measures that pattern files ask for. The module says how.
fn measures(rows: Vec<Row>, out: &mut Measures) {
    let written: Vec<String> = rows.iter().map(|r| r.name.clone()).collect();
    let mut derived = vec![];
    for row in rows {
        let fitted = FITTED.contains(&row.name.as_str());
        // A construction measure that is nothing but the ease was worked out without a body measure.
        let built = match (&row.body, &row.ease, row.built) {
            (Ok(None), Ok(Some(z)), Ok(Some(k))) if (k - z).abs() < 1e-9 => Ok(None),
            (_, _, k) => k,
        };
        let konstr: Told = match built {
            Ok(None) => row.body.clone().and_then(|b| match b {
                Some(b) => row.ease.clone().map(|z| Some(b + z.unwrap_or(0.0))),
                None => Ok(None),
            }),
            k => k,
        };
        let own = match &row.body {
            Ok(None) if fitted => konstr.clone(),
            b if fitted => b.clone(),
            _ => konstr.clone(),
        };
        let extra = |prefix: &str| {
            let name = format!("{prefix}{}", row.name);
            let fresh = !row.name.starts_with("Konstr_") && !row.name.starts_with("Zugabe_") && !written.contains(&name);
            fresh.then_some(name)
        };
        if let Some(name) = extra("Zugabe_").filter(|_| row.ease != Ok(None)) {
            derived.push((name, format!("Zugabe {}", row.name), row.ease.clone()));
        }
        if let Some(name) = extra("Konstr_").filter(|_| fitted || konstr != Ok(None)) {
            derived.push((name, format!("Konstruktionsmaß {}", row.name), konstr));
        }
        put(out, row.name, row.full_name, row.note, own);
    }
    for (name, full_name, value) in derived {
        put(out, name, full_name, String::new(), value);
    }
}

/// Add one measure. When a short name stands there twice, the first one counts.
fn put(out: &mut Measures, name: String, full_name: String, note: String, value: Told) {
    if let Some(first) = out.list.iter().find(|m| m.name == name) {
        if value.is_ok_and(|v| v.is_some() && v != first.value) {
            out.troubles.push((name.clone(), FormulaError::Several(name)));
        }
        return;
    }
    let value = value.unwrap_or_else(|why| {
        out.troubles.push((name.clone(), why));
        None
    });
    out.list.push(Measure { name, full_name, note, value: value.filter(|v| v.is_finite()), from: vec![] });
}

/// The value of the input cell whose label begins with one of `labels`, above the table.
fn input(cells: &Cells, table: &Table, labels: &[&str]) -> Option<Told> {
    let at = cells.range(..(table.row, 0)).find_map(|(at, value)| {
        let Value::Text(text) = value else { return None };
        labels.iter().any(|l| plain(text).0.starts_with(l)).then_some(*at)
    })?;
    // The first cell to the right that holds something.
    let value = cells.range((at.0, at.1 + 1)..(at.0, COLUMNS)).next();
    Some(value.map_or(Ok(None), |(at, _)| number(cells, *at)))
}

impl Measures {
    /// Read an Excel workbook. See [the module](self) for what its table means.
    pub fn read_xlsx(bytes: &[u8]) -> Result<Self, MeasuresError> {
        if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
            return Err(MeasuresError::OldExcel);
        }
        if bytes.len() > LARGEST {
            return Err(MeasuresError::TooBig);
        }
        let sheets = sheets(bytes)?;
        let mut found = sheets.iter().filter_map(|(name, cells)| Some((name, cells, table(cells)?)));
        let (name, cells, table) = found.next().ok_or(MeasuresError::NoTable)?;
        let mut out = Self { scale: scale(cells, &table)?, sheets: vec![name.clone()], ..Self::default() };
        measures(rows(cells, &table, out.scale)?, &mut out);
        let inputs = [
            ("Passformklasse", "Passformklasse", &["passformklasse"][..]),
            ("Zugabenposition", "Position im Zugabenbereich", &["positionimzugabenbereich", "zugabenposition"][..]),
        ];
        for (short, full_name, labels) in inputs {
            if let Some(value) = input(cells, &table, labels).filter(|_| out.get(short).is_none()) {
                put(&mut out, short.to_owned(), full_name.to_owned(), String::new(), value);
            }
        }
        out.sheets.extend(found.map(|(name, ..)| name.clone()));
        Ok(out)
    }

    /// Read a measure file of either kind, told apart by what is in it. The name of the file only
    /// helps to say what is wrong with one that is neither.
    pub fn read(bytes: &[u8], file_name: &str) -> Result<Self, MeasuresError> {
        let ends = |end: &str| file_name.to_lowercase().ends_with(end);
        if bytes.starts_with(b"PK") {
            return Self::read_xlsx(bytes);
        }
        if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) || ends(".xls") {
            return Err(MeasuresError::OldExcel);
        }
        if ends(".xlsx") {
            return Self::read_xlsx(bytes);
        }
        let text = std::str::from_utf8(bytes).map_err(|_| MeasuresError::NotMeasures)?;
        Self::read_smis(text.trim_start_matches('\u{feff}'))
    }
}
