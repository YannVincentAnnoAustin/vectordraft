//! The functions of the pattern books in one shape: what each kind asks to be clicked, its measures,
//! and what comes of them. One tool, one window and one command serve every [`Group`] from here, so a
//! new function is a new file in this folder and an entry in [`groups`].
//!
//! Texts are English and are translated where they are shown. Names of parts and lines go into the
//! document as they are and are German.

use std::sync::LazyLock;

use kurbo::{Affine, Point, Vec2};

use crate::shape::{Line, Piece, roomy};

mod arms;
mod clicks;
mod collars;
mod compare;
mod darts;
mod details;
mod fit;
mod lining;
mod parts;
mod pleats;
mod shape;
mod sizes;
mod skirts;
mod tailored;
mod tops;
mod trousers;

/// What a click takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    /// A seam of a piece, from corner to corner.
    Seam,
    /// A place on the edge of a piece. Near a corner it is the corner.
    Edge,
    /// A place on a piece, anywhere.
    Place,
    /// A whole piece.
    Piece,
    /// A drawn line that is open.
    Line,
}

/// One thing that has to be clicked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ask {
    pub what: Pick,
    /// What to click, as the name of a thing: "Neck of the front".
    pub label: &'static str,
    /// How many at least; 0 when it may be left out.
    pub least: usize,
    /// And at most. After the last one the next thing is asked for.
    pub most: usize,
}

impl Ask {
    pub const fn one(what: Pick, label: &'static str) -> Self {
        Self { what, label, least: 1, most: 1 }
    }

    pub const fn maybe(what: Pick, label: &'static str) -> Self {
        Self { what, label, least: 0, most: 1 }
    }

    /// As many as wanted, at least `least`.
    pub const fn some(what: Pick, label: &'static str, least: usize) -> Self {
        Self { what, label, least, most: 40 }
    }
}

/// What a number counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Cm,
    Degrees,
    Percent,
    /// How many times as long.
    Factor,
    /// A whole number.
    Count,
}

/// How a value is set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Entry {
    Number {
        unit: Unit,
        start: f64,
        least: f64,
        most: f64,
    },
    /// 1 for yes, 0 for no.
    Tick(bool),
    /// The number of one of these, from 0: its key and its name.
    Choice(&'static [(&'static str, &'static str)]),
}

/// A value of a kind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    pub key: &'static str,
    pub label: &'static str,
    pub entry: Entry,
    /// It only matters while this tick is on, or this choice stands at that number.
    pub with: Option<(&'static str, usize)>,
    /// What it starts with for each number of this choice; `entry` says what for one that is not among them.
    pub starts: Option<(&'static str, &'static [f64])>,
}

impl Field {
    /// For [`Self::with`]: whatever the choice stands at but its first one.
    pub const NOT_FIRST: usize = Self::but(0);

    /// For [`Self::with`]: whatever the choice stands at but `at`.
    pub const fn but(at: usize) -> usize {
        usize::MAX - at
    }

    pub const fn number(key: &'static str, label: &'static str, unit: Unit, start: f64, least: f64, most: f64) -> Self {
        Self { key, label, entry: Entry::Number { unit, start, least, most }, with: None, starts: None }
    }

    pub const fn cm(key: &'static str, label: &'static str, start: f64, least: f64, most: f64) -> Self {
        Self::number(key, label, Unit::Cm, start, least, most)
    }

    pub const fn count(key: &'static str, label: &'static str, start: f64, least: f64, most: f64) -> Self {
        Self::number(key, label, Unit::Count, start, least, most)
    }

    pub const fn tick(key: &'static str, label: &'static str, on: bool) -> Self {
        Self { key, label, entry: Entry::Tick(on), with: None, starts: None }
    }

    pub const fn choice(key: &'static str, label: &'static str, all: &'static [(&'static str, &'static str)]) -> Self {
        Self { key, label, entry: Entry::Choice(all), with: None, starts: None }
    }

    /// Shown only while the tick `key` is on (`at` 1), or the choice `key` stands at `at`.
    #[must_use]
    pub const fn with(mut self, key: &'static str, at: usize) -> Self {
        self.with = Some((key, at));
        self
    }

    /// It starts with the number of `all` that the choice `key` stands at, so that a choice can bring its measures.
    #[must_use]
    pub const fn starting(mut self, key: &'static str, all: &'static [f64]) -> Self {
        self.starts = Some((key, all));
        self
    }

    pub fn start(&self) -> f64 {
        match self.entry {
            Entry::Number { start, .. } => start,
            Entry::Tick(on) => f64::from(u8::from(on)),
            Entry::Choice(_) => 0.0,
        }
    }

    /// `v` as this value can be.
    pub fn clamped(&self, v: f64) -> f64 {
        match self.entry {
            _ if !v.is_finite() => self.start(),
            Entry::Number { unit: Unit::Count, least, most, .. } => v.round().clamp(least, most),
            Entry::Number { least, most, .. } => v.clamp(least, most),
            Entry::Tick(_) => f64::from(u8::from(v > 0.5)),
            Entry::Choice(all) => v.round().clamp(0.0, all.len().saturating_sub(1) as f64),
        }
    }
}

/// One function: a collar, a pleat, a skirt.
#[derive(Clone, Debug, PartialEq)]
pub struct Kind {
    pub key: &'static str,
    pub label: &'static str,
    /// The heading it stands under in the menu and in the window; empty for none.
    pub chapter: &'static str,
    /// What it does, in a sentence.
    pub about: &'static str,
    pub asks: Vec<Ask>,
    pub fields: Vec<Field>,
}

impl Kind {
    pub fn field(&self, key: &str) -> Option<&Field> {
        self.fields.iter().find(|f| f.key == key)
    }

    /// Does `field` matter with `values`? Not when what it depends on doesn't.
    pub fn shows(&self, field: &Field, values: &Values) -> bool {
        field.with.is_none_or(|(key, at)| {
            let other = usize::MAX - at;
            self.field(key).filter(|f| f.key != field.key && self.shows(f, values)).is_some_and(|f| {
                let v = values.get(f).round();
                if other < at { v != other as f64 } else { v == at as f64 }
            })
        })
    }
}

/// The values somebody set. One that is missing is as its field starts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Values(Vec<(&'static str, f64)>);

impl Values {
    pub fn get(&self, field: &Field) -> f64 {
        self.set_to(field.key).unwrap_or_else(|| self.start(field))
    }

    fn set_to(&self, key: &str) -> Option<f64> {
        self.0.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
    }

    /// What `field` starts with where the choice it follows stands.
    pub fn start(&self, field: &Field) -> f64 {
        let own = field.starts.and_then(|(key, all)| all.get(self.set_to(key).unwrap_or(0.0).round().max(0.0) as usize));
        own.map_or_else(|| field.start(), |v| field.clamped(*v))
    }

    /// Take back what was set for `field`: it follows its start again.
    pub fn reset(&mut self, field: &Field) {
        self.0.retain(|(k, _)| *k != field.key);
    }

    pub fn set(&mut self, field: &Field, v: f64) {
        self.reset(field);
        self.0.push((field.key, field.clamped(v)));
    }
}

/// Something that was clicked.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Taken {
    /// The number of its piece in [`Input::pieces`]; a drawn line has none.
    pub piece: usize,
    /// The number of the seam, as [`crate::measure::seams`] counts them.
    pub seam: usize,
    /// The place that was clicked (cm).
    pub at: Point,
    /// The drawn line.
    pub line: Option<Line>,
}

/// A piece that was clicked.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Given {
    pub piece: Piece,
    /// The notches on it, by their places on the outline.
    pub notches: Vec<Point>,
    /// The way up along its grain; none for up the page.
    pub up: Option<Vec2>,
}

/// What a function works on: the pieces, and for each [`Ask`] of the kind what was clicked for it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Input {
    pub pieces: Vec<Given>,
    pub taken: Vec<Vec<Taken>>,
}

/// What a line drawn on a piece is for. It decides how the line looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// A line of the pattern: where something is sewn on, a centre.
    Plain,
    /// The cloth is folded here.
    Fold,
    /// A help that is not sewn or cut.
    Help,
    /// It is cut here.
    Cut,
    /// It shows which way: an arrow.
    Arrow,
}

/// A line drawn on a piece, with its name in the document.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    pub line: Line,
    pub name: &'static str,
    pub look: Look,
}

/// A line that lay on a piece already.
#[derive(Clone, Debug, PartialEq)]
pub struct Inner {
    pub line: Line,
    /// The line of the piece it comes from.
    pub from: usize,
    /// It is only a part of that line.
    pub divided: bool,
}

/// What becomes of a piece that was clicked.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Change {
    /// Its number in [`Input::pieces`].
    pub piece: usize,
    /// Its new outline; none when it stays and only gets lines or notches.
    pub outline: Option<Line>,
    /// For each segment of the new outline the one of the old outline it lies on or takes the place of,
    /// so that it keeps its seam allowance.
    pub segments: Vec<Option<usize>>,
    /// The lines on it; none when all of them stay as they are.
    pub inner: Option<Vec<Inner>>,
    /// The parts of the new outline that moved, and how: notches, labels and the grain go along.
    pub moved: Vec<(Line, Affine)>,
    pub lines: Vec<Drawn>,
    pub notches: Vec<Point>,
}

/// A piece that is new. It lies where it was drawn; what lies on nothing is put beside the others.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// Its name in the document, in German.
    pub name: String,
    pub outline: Line,
    pub lines: Vec<Drawn>,
    pub notches: Vec<Point>,
    /// A place on it and the direction of its grain.
    pub grain: Option<(Point, Vec2)>,
    /// How often it is cut; 0 to say nothing.
    pub count: usize,
    /// It is cut on the fold.
    pub fold: bool,
    /// The piece it was made from, and for each segment the one of that piece's outline it comes from.
    pub from: Option<(usize, Vec<Option<usize>>)>,
    /// What is written behind the name when the piece it was made from has a name of its own, which it keeps:
    /// its size.
    pub after: Option<String>,
}

impl Part {
    pub fn new(name: impl Into<String>, outline: Line) -> Self {
        Self { name: name.into(), outline, lines: vec![], notches: vec![], grain: None, count: 1, fold: false, from: None, after: None }
    }

    /// With its grain down the page, through its middle.
    #[must_use]
    pub fn upright(mut self) -> Self {
        self.grain = Some((clicks::within(&self.outline), Vec2::new(0.0, 1.0)));
        self
    }

    #[must_use]
    pub fn turned(mut self, by: Affine) -> Self {
        self.outline = self.outline.turned(by);
        self.lines.iter_mut().for_each(|d| d.line = d.line.turned(by));
        self.notches.iter_mut().for_each(|p| *p = by * *p);
        self.grain = self.grain.map(|(p, way)| (by * p, by * (p + way) - by * p));
        self
    }
}

/// A number the window tells.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Say {
    pub label: &'static str,
    pub value: f64,
    pub unit: Unit,
}

/// What a function makes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    pub changes: Vec<Change>,
    pub parts: Vec<Part>,
    pub says: Vec<Say>,
    /// What to look out for.
    pub notes: Vec<&'static str>,
    /// Lines that only the preview shows.
    pub shown: Vec<Line>,
}

impl Outcome {
    pub fn say(&mut self, label: &'static str, value: f64, unit: Unit) {
        self.says.push(Say { label, value, unit });
    }
}

/// A kind at work: its values and what was clicked.
pub struct Work<'a> {
    pub kind: &'a Kind,
    pub values: &'a Values,
    pub input: &'a Input,
}

type Run = fn(&Work<'_>) -> Result<Outcome, String>;

/// Functions that belong together: one tool with one window.
pub struct Group {
    pub key: &'static str,
    pub label: &'static str,
    pub kinds: Vec<Kind>,
    run: Run,
}

/// All groups.
pub fn groups() -> &'static [Group] {
    static ALL: LazyLock<Vec<Group>> = LazyLock::new(|| {
        vec![
            collars::group(),
            shape::group(),
            darts::group(),
            pleats::group(),
            arms::group(),
            tops::group(),
            tailored::group(),
            skirts::group(),
            trousers::group(),
            details::group(),
            parts::group(),
            lining::group(),
            compare::group(),
            fit::group(),
            sizes::group(),
        ]
    });
    &ALL
}

impl Group {
    pub fn of(key: &str) -> Option<&'static Self> {
        groups().iter().find(|g| g.key == key)
    }

    pub fn kind(&self, key: &str) -> Option<&Kind> {
        self.kinds.iter().find(|k| k.key == key)
    }

    /// Work out what `kind` makes. The error is a sentence for the person at the window.
    pub fn work(&self, kind: &Kind, values: &Values, input: &Input) -> Result<Outcome, String> {
        let work = Work { kind, values, input };
        if let Some(missing) = work.missing() {
            return Err(format!("Click this first: {}", missing.label));
        }
        let mut made = (self.run)(&work)?;
        for part in &mut made.parts {
            if let Some((at, _)) = &mut part.grain {
                *at = roomy(&part.outline, *at);
            }
        }
        let outlines = made.changes.iter().filter_map(|c| c.outline.as_ref()).chain(made.parts.iter().map(|p| &p.outline));
        let sound = |l: &Line| l.nodes.iter().all(|n| n.p.is_finite() && n.h_in.is_finite() && n.h_out.is_finite());
        if outlines.into_iter().all(sound) { Ok(made) } else { Err(NO_ROOM.into()) }
    }
}

/// What every function says when its measures don't go together.
pub const NO_ROOM: &str = "These measures leave no room for the piece";
