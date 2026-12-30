//! Parametric basic blocks: pattern files (`.sm2d`) whose points hang on formulas and on each other.
//! Together with a table of measures they are worked out to the same [`Block`]s that
//! [`block::read`] gives for blocks that were made independent.
//!
//! Nothing is guessed. A measure that is needed and missing stops the whole file, and an object
//! whose meaning is not certain is told as unsolved, together with all that hangs on it.

use std::collections::{HashMap, HashSet};

use crate::block::{self, Block, BlockError, calculated, within};

pub mod excel;
pub mod formula;
pub mod measures;
mod solve;

pub use formula::{Formula, FormulaError};
pub use measures::{Measure, Measures, MeasuresError};

use formula::plain_name;
use measures::{bare, child_text, work_out};
use solve::{Solver, Values};

/// The most variables a file may have.
const MOST_VARIABLES: usize = 2000;
/// The most measures a file may ask for.
const MOST_NEEDS: usize = 500;
/// So many steps at most are spent on finding out what the measures do in formulas.
const MOST_STEPS: usize = 2_000_000;
/// So often at most the measures are looked through for further missing ones.
const MOST_LOOKS: usize = 8;
/// The attributes of objects that hold formulas.
const FORMULAS: [&str; 15] = [
    "x",
    "y",
    "length",
    "angle",
    "radius",
    "angle1",
    "angle2",
    "length1",
    "length2",
    "radius1",
    "radius2",
    "c1Radius",
    "c2Radius",
    "rotationAngle",
    "cRadius",
];

/// Why a pattern file could not be worked out at all.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RecipeError {
    #[error(transparent)]
    File(#[from] BlockError),
    #[error("The pattern file has too many variables or measures")]
    TooMany,
    /// A value was given for something that is no plain number in the file.
    #[error("The basic block has no value of its own called {0}")]
    NoValue(String),
    /// Measures the blocks need that are empty or 0, and for which the file has no value of its own.
    #[error("These measures are missing: {}", listed(.0))]
    Missing(Vec<Missing>),
}

/// A measure that is needed and missing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Missing {
    /// Without the `@`.
    pub name: String,
    /// As the table of measures has it; empty when it does not know the measure.
    pub full_name: String,
    /// Why its own formula in the table gives no number.
    pub why: Option<FormulaError>,
}

fn listed(missing: &[Missing]) -> String {
    let one = |m: &Missing| if m.full_name.is_empty() { m.name.clone() } else { format!("{} ({})", m.name, m.full_name) };
    missing.iter().map(one).collect::<Vec<_>>().join(", ")
}

/// Why one object of a file has no place.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum Fault {
    #[error("{name}: {why}")]
    Formula { name: String, why: FormulaError },
    #[error("It hangs on {0}, which could not be worked out")]
    HangsOn(String),
    #[error("This kind of object is not known: {0}")]
    Kind(String),
    #[error("Its value “{0}” is missing or not known")]
    Attribute(String),
    #[error("The lines or curves do not meet with these measures")]
    NoMeeting,
    #[error("More than one place fits")]
    Several,
    #[error("Two of its points lie on each other, so it has no direction")]
    NoDirection,
    #[error("The length does not lie on the curve")]
    OffCurve,
    #[error("It lies too far out")]
    Far,
    #[error("The file has too many curves")]
    TooMuch,
}

/// An object that could not be worked out.
#[derive(Clone, Debug, PartialEq)]
pub struct Unsolved {
    /// The draft block it is in.
    pub block: String,
    /// The name of a point, or the kind and the number of another object.
    pub object: String,
    pub fault: Fault,
}

/// A measure the blocks of a file need.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Need {
    /// Without the `@`.
    pub name: String,
    /// The file has a value of its own that counts when this measure alone is empty or 0.
    pub substitute: bool,
}

/// A measure that was empty or 0 and for which the file's own value was taken.
#[derive(Clone, Debug, PartialEq)]
pub struct Replaced {
    /// Without the `@`.
    pub name: String,
    /// As the table of measures has it; empty when it does not know the measure.
    pub full_name: String,
    /// The file's own value in the unit of the table, where it simply stands for the measure. None
    /// where the file goes another way without the measure.
    pub value: Option<f64>,
}

/// A measure that the table works out from others, some of which are empty or 0. That may be meant,
/// as with an ease of 0, or a mistake.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Doubt {
    /// Without the `@`.
    pub name: String,
    pub full_name: String,
    /// The empty ones.
    pub empty: Vec<String>,
}

/// A pattern file worked out with a table of measures.
#[derive(Clone, Debug, PartialEq)]
pub struct Solved {
    /// The blocks, as an independent file would have given them. An object that is in `unsolved`
    /// counts among their dependent ones.
    pub blocks: Vec<Block>,
    pub replaced: Vec<Replaced>,
    pub doubts: Vec<Doubt>,
    /// What could not be worked out, in the order of the file: the first one of a chain has the
    /// reason, the others hang on it.
    pub unsolved: Vec<Unsolved>,
}

/// A value of the file itself that its blocks use and that is a plain number, such as an ease.
/// [`Recipe::set`] gives it another one.
#[derive(Clone, Debug, PartialEq)]
pub struct Own {
    /// Without the `#`.
    pub name: String,
    /// What the file says about it.
    pub description: String,
    /// What the file has for it, in the file's unit where it is a length.
    pub value: f64,
}

/// A pattern file that was read but not worked out yet.
#[derive(Clone, Debug)]
pub struct Recipe {
    text: String,
    /// The names of its draft blocks.
    pub blocks: Vec<String>,
    pub description: String,
    pub notes: String,
    /// The path of the measure file it was drawn with, as the file has it.
    pub measures: Option<String>,
    parametric: bool,
    variables: Vec<(String, Result<Formula, FormulaError>)>,
    /// The formulas that the blocks hang on, those of variables among them, each with the measures it
    /// uses.
    used: Vec<(Formula, Vec<String>)>,
    needs: Vec<Need>,
    own: Vec<Own>,
}

/// The number that a formula is, when it is nothing else.
fn plain_number(formula: &str) -> Option<f64> {
    formula.trim().replace(',', ".").parse().ok().filter(|v: &f64| v.is_finite())
}

/// Is `name` in a formula the name of a measure? Names of the drawing begin in a way of their own.
pub(crate) fn names_measure(name: &str) -> bool {
    const DRAWING: [&str; 13] =
        ["#", "CurrentLength", "Line_", "AngleLine_", "Spl_", "SplPath_", "Arc_", "ElArc_", "Angle1", "Angle2", "C1Length", "C2Length", "Radius"];
    name.starts_with('@') || !DRAWING.iter().any(|d| name.starts_with(d))
}

/// What a measure does in one formula.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    /// Its value makes no difference.
    None,
    Counts,
    /// At 0 the formula goes another way and gives this instead of what it tends to.
    Switches(f64),
}

/// Lengths to try a measure with. The first one is as good as nothing, but not 0.
const TRIES: [f64; 9] = [1e-6, 0.4, 3.0, 11.0, 37.0, 64.0, 101.0, 175.0, 900.0];

/// What the measure of which `value` is the formula's value does in it.
fn part(value: impl Fn(f64) -> Option<f64>) -> Part {
    let same = |a: f64, b: f64| (a - b).abs() <= 1e-9 * (1.0 + a.abs());
    let nothing = value(0.0);
    let tried = TRIES.map(&value);
    match nothing {
        None if tried.iter().any(Option::is_some) => Part::Counts,
        None => Part::None,
        Some(v) if tried.iter().all(|t| t.is_some_and(|t| same(t, v))) => Part::None,
        // A formula that has no value just above 0 goes another way as well.
        Some(v) if tried.first().copied().flatten().is_none_or(|t| (t - v).abs() > 1e-3) => Part::Switches(v),
        Some(_) => Part::Counts,
    }
}

impl Recipe {
    /// Read a pattern file, parametric or not.
    pub fn read(text: &str) -> Result<Self, RecipeError> {
        let parametric = block::read(text)?.iter().any(|b| b.dependent > 0);
        let document = roxmltree::Document::parse(text).map_err(|e| BlockError::NotXml(e.to_string()))?;
        let (_, drafts) = block::drafts(&document)?;
        let root = document.root_element();
        let entered: Vec<(String, roxmltree::Node<'_, '_>)> =
            within(&root, "variables").chain(within(&root, "increments")).filter_map(|v| Some((plain_name(v.attribute("name")?), v))).collect();
        let formula = |v: &roxmltree::Node<'_, '_>| v.attribute("formula").unwrap_or_default().to_owned();
        let variables: Vec<(String, Result<Formula, FormulaError>)> =
            entered.iter().map(|(name, v)| (name.clone(), Formula::read(&formula(v)))).collect();
        if variables.len() > MOST_VARIABLES {
            return Err(RecipeError::TooMany);
        }
        // What the objects use, and what the variables among that use themselves.
        let written = drafts.iter().flat_map(calculated).flat_map(|e| e.descendants()).flat_map(|e| FORMULAS.map(|name| e.attribute(name)));
        // Most numbers and formulas are there more than once.
        let mut read: HashSet<&str> = HashSet::new();
        let mut used: Vec<Formula> =
            written.flatten().filter(|t| read.insert(*t)).filter_map(|t| Formula::read(t).ok()).filter(|f| !f.names().is_empty()).collect();
        let places: HashMap<&str, usize> = variables.iter().enumerate().rev().map(|(i, (name, _))| (name.as_str(), i)).collect();
        let mut reached = vec![false; variables.len()];
        let mut next: Vec<usize> = used.iter().flat_map(Formula::names).filter_map(|n| places.get(n.as_str()).copied()).collect();
        while let Some(i) = next.pop() {
            let Some(seen) = reached.get_mut(i).filter(|r| !**r) else { continue };
            *seen = true;
            let formula = variables.get(i).and_then(|(_, f)| f.as_ref().ok());
            next.extend(formula.into_iter().flat_map(Formula::names).filter_map(|n| places.get(n.as_str()).copied()));
        }
        let own = |(name, v): &(String, roxmltree::Node<'_, '_>)| {
            let description = v.attribute("description").unwrap_or_default().trim().to_owned();
            Some(Own { name: name.strip_prefix('#')?.to_owned(), description, value: plain_number(&formula(v))? })
        };
        let own = entered.iter().zip(&reached).filter(|(_, r)| **r).filter_map(|(e, _)| own(e)).collect();
        let reached = variables.iter().zip(&reached).filter(|(_, r)| **r).filter_map(|((_, f), _)| f.as_ref().ok());
        used.splice(0..0, reached.cloned());
        let mut recipe = Self {
            blocks: drafts.iter().map(|d| d.attribute("name").unwrap_or_default().trim().to_owned()).collect(),
            description: child_text(&root, "description"),
            notes: child_text(&root, "notes"),
            measures: Some(child_text(&root, "measurements")).filter(|m| !m.is_empty()),
            parametric,
            variables,
            used: used
                .into_iter()
                .map(|f| {
                    let measures = f.measures();
                    (f, measures)
                })
                .collect(),
            needs: vec![],
            own,
            text: text.to_owned(),
        };
        recipe.needs = recipe.find_needs()?;
        Ok(recipe)
    }

    /// Does any of its objects hang on a formula or on another object? One that does not can be read
    /// without measures.
    pub fn is_parametric(&self) -> bool {
        self.parametric
    }

    /// The measures its blocks use, also through variables.
    pub fn needs(&self) -> &[Need] {
        &self.needs
    }

    /// The plain numbers among its variables that its blocks use, also through other variables, in the
    /// order of the file.
    pub fn own_values(&self) -> &[Own] {
        &self.own
    }

    /// Take other values than the file's for some of [`Self::own_values`], by their names. The file
    /// stays as it is.
    pub fn set(&mut self, values: &[(String, f64)]) -> Result<(), RecipeError> {
        for (name, value) in values {
            let variable = self.own.iter().any(|o| o.name == *name).then(|| format!("#{name}"));
            let formula = Formula::read(&value.to_string()).ok().filter(|_| value.is_finite());
            match variable.and_then(|n| self.variables.iter_mut().find(|(own, _)| *own == n)).zip(formula) {
                Some(((_, old), new)) => *old = Ok(new),
                None => return Err(RecipeError::NoValue(name.clone())),
            }
        }
        // A value can decide whether a measure counts.
        if !values.is_empty() {
            self.needs = self.find_needs()?;
        }
        Ok(())
    }

    /// The formulas that use the measure `name` themselves, not through a variable.
    fn using(&self, name: &str) -> impl Iterator<Item = &Formula> {
        self.used.iter().filter(move |(_, measures)| measures.iter().any(|m| m == name)).map(|(f, _)| f)
    }

    fn find_needs(&self) -> Result<Vec<Need>, RecipeError> {
        let mut names: Vec<String> = vec![];
        let mut steps = 0;
        for (f, measures) in &self.used {
            steps += f.len() * measures.len();
            for name in measures {
                if !names.contains(name) {
                    names.push(name.clone());
                }
            }
            if names.len() > MOST_NEEDS || steps > MOST_STEPS {
                return Err(RecipeError::TooMany);
            }
        }
        // Two sets of made up values that do not look alike.
        let made_up = |set: f64| self.values(&names, |n| 20.0 + set * (n.bytes().map(|b| f64::from(b % 32)).sum::<f64>() % 29.0) + set);
        let sets = [made_up(1.3), made_up(0.37)];
        let need = |name: &String| {
            let parts: Vec<[Part; 2]> =
                self.using(name).map(|f| [0, 1].map(|i| sets.get(i).map_or(Part::None, |v| self.part_in(f, name, v, &[])))).collect();
            let switches = |p: &[Part; 2]| p.iter().any(|p| matches!(p, Part::Switches(_)));
            Need { name: name.clone(), substitute: parts.iter().any(switches) && parts.iter().all(|p| switches(p) || !p.contains(&Part::Counts)) }
        };
        Ok(names.iter().map(need).collect())
    }

    /// The variables worked out with the measures `names`, whose values `of` tells.
    fn values(&self, names: &[String], of: impl Fn(&str) -> f64) -> Values {
        let mut values = Values { variables: HashMap::new(), measures: names.iter().map(|n| (n.clone(), of(n))).collect() };
        let worked = work_out(self.variables.clone(), |n| n.starts_with('#').then(|| n.to_owned()), |n| values.of(n));
        for ((name, _), value) in self.variables.iter().zip(worked) {
            values.variables.entry(name.clone()).or_insert(value);
        }
        values
    }

    /// The value of `f` with some measures set to something else. The drawing is not there yet, so
    /// its lengths are made up.
    fn with(f: &Formula, values: &Values, set: &[(&str, f64)]) -> Option<f64> {
        let of = |n: &str| {
            let there = set.iter().find(|(name, _)| names_measure(n) && bare(n) == *name).map(|(_, v)| *v);
            Ok(there.or_else(|| values.of(n).ok()).unwrap_or(20.0 + n.len() as f64))
        };
        f.value(of).ok()
    }

    /// What the measure `name` does in `f`, with some other measures set to something else.
    fn part_in(&self, f: &Formula, name: &str, values: &Values, others: &[(&str, f64)]) -> Part {
        part(|x| Self::with(f, values, &[&[(name, x)], others].concat()))
    }

    /// Work the file out with a table of measures.
    pub fn solve(&self, measures: &Measures) -> Result<Solved, RecipeError> {
        let document = roxmltree::Document::parse(&self.text).map_err(|e| BlockError::NotXml(e.to_string()))?;
        let (scale, drafts) = block::drafts(&document)?;
        // The table may have another unit.
        let to_file = measures.scale / scale;
        let names: Vec<String> = self.needs.iter().map(|n| n.name.clone()).collect();
        // One that is not given counts as 0, as the files expect it.
        let values = self.values(&names, |n| measures.get(n).and_then(Measure::given).unwrap_or(0.0) * to_file);
        let replaced = self.replaced(measures, &values)?;
        let replaced = replaced.into_iter().map(|r| Replaced { value: r.value.map(|v| v / to_file), ..r }).collect();
        let doubt = |name: &String| {
            let empty: Vec<String> = measures.entered(name).1.iter().map(|m| m.name.clone()).collect();
            let measure = measures.get(name).filter(|m| m.given().is_some() && !empty.is_empty())?;
            let counts = self.using(name).any(|f| self.part_in(f, name, &values, &[]) != Part::None);
            counts.then(|| Doubt { name: name.clone(), full_name: measure.full_name.clone(), empty })
        };
        let doubts = names.iter().filter_map(doubt).collect();
        let mut solver = Solver::new(scale, &values);
        let unsolved: Vec<Vec<Unsolved>> = drafts.iter().map(|d| solver.draft(d)).collect();
        let mut blocks = solver.reader().blocks(&drafts);
        for (block, unsolved) in blocks.iter_mut().zip(&unsolved) {
            // Objects of a kind that a block does not even count are missing in it, too.
            block.dependent = block.dependent.max(unsolved.len());
        }
        Ok(Solved { blocks, replaced, doubts, unsolved: unsolved.into_iter().flatten().collect() })
    }

    /// The measures that are not given and for which the file has values of its own (in the file's
    /// unit), or the error that tells those it needs.
    fn replaced(&self, measures: &Measures, values: &Values) -> Result<Vec<Replaced>, RecipeError> {
        let given = |n: &str| measures.get(n).and_then(Measure::given).is_some();
        // One that the table works out from entered ones alone that are all empty is no more there than
        // these: a back width that is nothing but its ease.
        let hollow = |n: &str| given(n) && matches!(measures.entered(n), (there, empty) if there.is_empty() && !empty.is_empty());
        let empty: Vec<&str> = self.needs.iter().map(|n| n.name.as_str()).filter(|n| !given(n) || hollow(n)).collect();
        // A measure can look needless only because another one is missing: once one is found, the
        // rest is looked at as if it were there.
        let mut missing: Vec<&str> = vec![];
        for _ in 0..MOST_LOOKS {
            let there: Vec<(&str, f64)> = missing.iter().map(|n| (*n, 50.0)).collect();
            let counts = |n: &&&str| {
                self.using(n).any(|f| match self.part_in(f, n, values, &there) {
                    Part::None => false,
                    Part::Counts => true,
                    Part::Switches(_) => hollow(n),
                })
            };
            let more: Vec<&str> = empty.iter().filter(|n| !missing.contains(n)).filter(counts).copied().collect();
            if more.is_empty() {
                break;
            }
            missing.extend(more);
        }
        let full = |name: &str| measures.get(name).map(|m| m.full_name.clone()).unwrap_or_default();
        if !missing.is_empty() {
            let why = |name: &str| measures.troubles.iter().find(|(n, _)| n == name).map(|(_, e)| e.clone());
            let one = |name: &&str| Missing { name: (*name).to_owned(), full_name: full(name), why: why(name) };
            // In the order the file asks for them, and those that have to be entered instead of hollow ones.
            let mut names: Vec<&str> = vec![];
            for n in empty.iter().filter(|n| missing.contains(n)) {
                let enter: Vec<&str> = if hollow(n) { measures.entered(n).1.iter().map(|m| m.name.as_str()).collect() } else { vec![n] };
                names.extend(enter.into_iter().filter(|n| !names.contains(n)).collect::<Vec<_>>());
            }
            return Err(RecipeError::Missing(names.iter().map(one).collect()));
        }
        let mut replaced: Vec<Replaced> = vec![];
        let mut note = |name: &str, value: Option<f64>| match replaced.iter_mut().find(|r| r.name == name) {
            Some(r) => r.value = r.value.or(value),
            None => replaced.push(Replaced { name: name.to_owned(), full_name: full(name), value }),
        };
        for name in empty.into_iter().filter(|n| !given(n)) {
            for f in self.using(name) {
                let Part::Switches(value) = self.part_in(f, name, values, &[]) else { continue };
                note(name, None);
                // Which measure the value stands for: the one the formula simply gives when this one is there.
                let gives = |other: &str| {
                    let got = |x: f64| Self::with(f, values, &[(other, x), (name, 50.0)]);
                    [3.0, 64.0].iter().all(|x| got(*x).is_some_and(|v| (v - x).abs() < 1e-9))
                };
                if let Some(stands) = f.names().iter().filter(|n| names_measure(n)).map(|n| bare(n)).find(|n| gives(n)) {
                    note(&stands, Some(value));
                }
            }
        }
        Ok(replaced)
    }
}
