//! Tables of measures: read from a measure file (`.smis`) or an Excel workbook ([`excel`](super::excel)),
//! or built from rows.

use std::collections::HashMap;

use roxmltree::Node as Element;

use super::formula::{Formula, FormulaError, plain_name};
use crate::block::{BlockError, text_of, unit};

/// The most measures one table holds.
pub const MOST_MEASURES: usize = 2000;

/// One measure of a table.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Measure {
    /// Its short name, without the `@` it has in formulas.
    pub name: String,
    pub full_name: String,
    pub note: String,
    /// Its value in the table's unit. None when the table leaves it empty, or its formula gives no
    /// number.
    pub value: Option<f64>,
    /// The measures its formula uses, by their names. Empty for one that was entered as a number.
    pub from: Vec<String>,
}

impl Measure {
    /// Its value, unless it is empty or 0: tables write 0 for a measure that was not taken.
    pub fn given(&self) -> Option<f64> {
        self.value.filter(|v| *v != 0.0)
    }
}

/// Why a file is no table of measures.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum MeasuresError {
    #[error("This is not a measure file: {0}")]
    NotXml(String),
    #[error("This is not a measure file")]
    NotMeasures,
    #[error("The unit of the measure file is unknown: {0}")]
    Unit(String),
    #[error("The measure file has too many measures")]
    TooMany,
    #[error("This is not an Excel file that can be read: {0}")]
    NotExcel(String),
    #[error("Old Excel files (.xls) and files with a password cannot be read. Save it as .xlsx without a password")]
    OldExcel,
    #[error("The Excel file is too large")]
    TooBig,
    #[error("The Excel file has no table of measures: a row with “Kürzel” and “Körpermaß” or “Konstruktionsmaß” is needed")]
    NoTable,
}

/// The measures of a person or a size, in the order of their table.
#[derive(Clone, Debug, PartialEq)]
pub struct Measures {
    pub list: Vec<Measure>,
    /// Centimetres to one unit of the table.
    pub scale: f64,
    /// The measures whose formula gives no number, by their names. Their values are None.
    pub troubles: Vec<(String, FormulaError)>,
    /// The sheets of an Excel workbook that have a table of measures. Only the first one was read.
    /// Empty for a measure file.
    pub sheets: Vec<String>,
}

impl Default for Measures {
    fn default() -> Self {
        Self { list: vec![], scale: 1.0, troubles: vec![], sheets: vec![] }
    }
}

impl Measures {
    /// A table in centimetres from rows of short name, full name and value. An `@` before the name
    /// does not count.
    pub fn from_rows<N: AsRef<str>, F: Into<String>>(rows: impl IntoIterator<Item = (N, F, Option<f64>)>) -> Self {
        let measure = |(name, full_name, value): (N, F, Option<f64>)| Measure {
            name: bare(name.as_ref()),
            full_name: full_name.into(),
            note: String::new(),
            value: value.filter(|v| v.is_finite()),
            from: vec![],
        };
        Self { list: rows.into_iter().map(measure).collect(), ..Self::default() }
    }

    /// Read a measure file and work out the measures that are written as formulas of others.
    pub fn read_smis(text: &str) -> Result<Self, MeasuresError> {
        let document = roxmltree::Document::parse(text).map_err(|e| MeasuresError::NotXml(e.to_string()))?;
        let root = document.root_element();
        if !["smis", "vit"].contains(&root.tag_name().name()) {
            return Err(MeasuresError::NotMeasures);
        }
        let scale = unit(&root).map_err(|e| if let BlockError::Unit(u) = e { MeasuresError::Unit(u) } else { MeasuresError::NotMeasures })?;
        let rows: Vec<Element<'_, '_>> =
            root.children().filter(|n| n.has_tag_name("body-measurements")).flat_map(|b| b.children()).filter(|n| n.has_tag_name("m")).collect();
        if rows.len() > MOST_MEASURES {
            return Err(MeasuresError::TooMany);
        }
        let of = |m: &Element<'_, '_>, name: &str| m.attribute(name).unwrap_or_default().trim().to_owned();
        let mut list: Vec<Measure> = rows
            .iter()
            .map(|m| Measure { name: bare(&of(m, "name")), full_name: of(m, "full_name"), note: of(m, "description"), ..Measure::default() })
            .collect();
        let formulas: Vec<(String, Result<Formula, FormulaError>)> =
            rows.iter().zip(&list).map(|(m, l)| (l.name.clone(), Formula::read(m.attribute("value").unwrap_or_default()))).collect();
        for (measure, (_, formula)) in list.iter_mut().zip(&formulas) {
            measure.from = formula.iter().flat_map(Formula::names).map(|n| bare(n)).collect();
        }
        let mut troubles = vec![];
        let values = work_out(formulas, |name| Some(bare(name)), |name| Err(FormulaError::Unknown(name.to_owned())));
        for (measure, value) in list.iter_mut().zip(values) {
            match value {
                Ok(v) => measure.value = Some(v),
                // An empty one is not given, which is no mistake.
                Err(FormulaError::Empty) => {}
                Err(e) => troubles.push((measure.name.clone(), e)),
            }
        }
        Ok(Self { list, scale, troubles, sheets: vec![] })
    }

    /// The entered measures that the formula of `name` uses itself: those that are given, and those
    /// that are empty or 0.
    pub(crate) fn entered(&self, name: &str) -> (Vec<&Measure>, Vec<&Measure>) {
        let from = self.get(name).map(|m| m.from.as_slice()).unwrap_or_default();
        from.iter().filter_map(|n| self.get(n)).filter(|m| m.from.is_empty()).partition(|m| m.given().is_some())
    }

    /// The measure called `name`, with or without its `@`.
    pub fn get(&self, name: &str) -> Option<&Measure> {
        let name = bare(name);
        self.list.iter().find(|m| m.name == name)
    }
}

/// The name of a measure without the `@`.
pub(crate) fn bare(name: &str) -> String {
    let name = plain_name(name);
    name.strip_prefix('@').map(str::to_owned).unwrap_or(name)
}

/// The text of the child `tag` of `e`.
pub(crate) fn child_text(e: &Element<'_, '_>, tag: &str) -> String {
    e.children().find(|n| n.has_tag_name(tag)).map(|n| text_of(&n).trim().to_owned()).unwrap_or_default()
}

/// Work out formulas that may use each other, whatever their order. `own` tells the name in the list
/// a name in a formula would have, `other` the value of one that is not in the list. When a name is
/// in the list twice, the first one counts.
pub(crate) fn work_out(
    formulas: Vec<(String, Result<Formula, FormulaError>)>,
    own: impl Fn(&str) -> Option<String>,
    other: impl Fn(&str) -> Result<f64, FormulaError>,
) -> Vec<Result<f64, FormulaError>> {
    let mut places: HashMap<&str, usize> = HashMap::new();
    for (i, (name, _)) in formulas.iter().enumerate() {
        places.entry(name).or_insert(i);
    }
    let place = |name: &str| own(name).and_then(|n| places.get(n.as_str()).copied());
    let mut done: Vec<Option<Result<f64, FormulaError>>> = vec![None; formulas.len()];
    let mut open = vec![false; formulas.len()];
    for first in 0..formulas.len() {
        // What still has to be worked out, the next one last.
        let mut waiting = vec![first];
        while let Some(i) = waiting.last().copied() {
            let Some((_, formula)) = formulas.get(i).filter(|_| done.get(i).is_some_and(Option::is_none)) else {
                waiting.pop();
                continue;
            };
            let formula = match formula {
                Ok(f) => f,
                Err(e) => {
                    if let Some(d) = done.get_mut(i) {
                        *d = Some(Err(e.clone()));
                    }
                    continue;
                }
            };
            let again = open.get(i).copied().unwrap_or_default();
            if !again {
                if let Some(o) = open.get_mut(i) {
                    *o = true;
                }
                let needed = formula.names().iter().filter_map(|n| place(n)).filter(|k| done.get(*k).is_some_and(Option::is_none));
                let before = waiting.len();
                waiting.extend(needed);
                if waiting.len() > before {
                    continue;
                }
            }
            // What is not done now waits for this one itself.
            let value = formula.value(|n| match place(n) {
                Some(k) => match done.get(k) {
                    Some(Some(Ok(v))) => Ok(*v),
                    // An empty one counts as 0, as one that was not taken is written.
                    Some(Some(Err(FormulaError::Empty))) => Ok(0.0),
                    Some(Some(Err(e))) => Err(e.clone().within(n)),
                    _ => Err(FormulaError::Circular(n.to_owned())),
                },
                None => other(n),
            });
            if let Some(d) = done.get_mut(i) {
                *d = Some(value);
            }
        }
    }
    done.into_iter().map(|d| d.unwrap_or(Err(FormulaError::Empty))).collect()
}
