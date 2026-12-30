//! New pieces made from measures, from the lengths of seams, or from pieces that are there: flounces,
//! godets, tiers, cuffs, bands, circle skirts, a plain sleeve, culottes and close-fitting bodices.
//!
//! Every [`Kind`] lists its measures and what it has to be given, so that one window can serve them all:
//! [`make`] checks the values and returns finished pieces, laid side by side.

use kurbo::{Affine, Point, Rect, Shape, Vec2};

use crate::cut::CutError;
use crate::marks::{Arrow, grain_between, grain_pointing};
use crate::shape::{Line, Piece, crosses_itself};
use crate::split::SplitError;

mod band;
mod bodice;
mod contour;
mod corset;
mod cuff;
pub(crate) mod culottes;
pub(crate) mod curve;
mod dirndl;
mod fitted;
mod flounce;
mod frame;
mod godet;
pub mod lining;
mod panels;
mod peplum;
mod skirt;
mod sleeve;
mod tiers;
mod turnup;

/// How far apart the pieces are laid (cm).
const APART: f64 = 4.0;

/// What a measure counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Cm,
    /// How many times as long.
    Factor,
    /// A whole number.
    Count,
    /// 1 for yes, 0 for no.
    Flag,
}

/// One measure of a kind of piece: its name, what it starts with, and its range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measure {
    pub key: &'static str,
    pub label: &'static str,
    pub unit: Unit,
    pub start: f64,
    pub least: f64,
    pub most: f64,
}

const fn cm(key: &'static str, label: &'static str, start: f64, least: f64, most: f64) -> Measure {
    Measure { key, label, unit: Unit::Cm, start, least, most }
}

const fn factor(key: &'static str, label: &'static str, start: f64, least: f64, most: f64) -> Measure {
    Measure { key, label, unit: Unit::Factor, start, least, most }
}

const fn count(key: &'static str, label: &'static str, start: f64, least: f64, most: f64) -> Measure {
    Measure { key, label, unit: Unit::Count, start, least, most }
}

const fn flag(key: &'static str, label: &'static str, on: bool) -> Measure {
    Measure { key, label, unit: Unit::Flag, start: if on { 1.0 } else { 0.0 }, least: 0.0, most: 1.0 }
}

/// Something a kind is made from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    /// The lengths of the seams it is sewn to, in order. Without any, the measure `length` counts.
    Lengths(&'static str),
    /// A piece, and the seams of it that must be named, in this order.
    Piece { label: &'static str, seams: &'static [&'static str] },
}

/// The kinds of pieces that can be made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    FlounceCircle,
    FlounceHalf,
    FlounceSpiral,
    Godet,
    Tiers,
    Culottes,
    Sleeve,
    Cuff,
    CuffTurned,
    CuffShaped,
    TurnUp,
    Band,
    BandPointed,
    BandContour,
    Bias,
    SkirtFlared,
    SkirtHalf,
    SkirtCircle,
    Fitted,
    Dirndl,
    Peplum,
    Corset,
}

impl Kind {
    pub const ALL: [Self; 22] = [
        Self::FlounceCircle,
        Self::FlounceHalf,
        Self::FlounceSpiral,
        Self::Godet,
        Self::Tiers,
        Self::Culottes,
        Self::Sleeve,
        Self::Cuff,
        Self::CuffTurned,
        Self::CuffShaped,
        Self::TurnUp,
        Self::Band,
        Self::BandPointed,
        Self::BandContour,
        Self::Bias,
        Self::SkirtFlared,
        Self::SkirtHalf,
        Self::SkirtCircle,
        Self::Fitted,
        Self::Dirndl,
        Self::Peplum,
        Self::Corset,
    ];

    /// Its name in commands.
    pub fn key(self) -> &'static str {
        self.about().0
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.key() == key)
    }

    /// What it is called.
    pub fn label(self) -> &'static str {
        self.about().1
    }

    pub fn measures(self) -> &'static [Measure] {
        self.about().2
    }

    pub fn needs(self) -> &'static [Need] {
        self.about().3
    }

    fn about(self) -> (&'static str, &'static str, &'static [Measure], &'static [Need]) {
        match self {
            Self::FlounceCircle => ("flounceCircle", "Circular flounce", flounce::CIRCLE, flounce::NEEDS),
            Self::FlounceHalf => ("flounceHalf", "Half-circle flounce", flounce::HALF, flounce::NEEDS),
            Self::FlounceSpiral => ("flounceSpiral", "Spiral flounce", flounce::SPIRAL, flounce::NEEDS),
            Self::Godet => ("godet", "Godet", godet::MEASURES, godet::NEEDS),
            Self::Tiers => ("tiers", "Gathered tiers", tiers::MEASURES, tiers::NEEDS),
            Self::Culottes => ("culottes", "Culottes from a skirt", culottes::MEASURES, culottes::NEEDS),
            Self::Sleeve => ("sleeve", "Plain sleeve from measures", sleeve::MEASURES, &[]),
            Self::Cuff => ("cuff", "Straight cuff", cuff::STRAIGHT, cuff::NEEDS),
            Self::CuffTurned => ("cuffTurned", "Cuff with turn-back", cuff::TURNED, cuff::NEEDS),
            Self::CuffShaped => ("cuffShaped", "Shaped cuff", cuff::SHAPED, cuff::NEEDS),
            Self::TurnUp => ("turnUp", "Turn-up on a sleeve", turnup::MEASURES, turnup::NEEDS),
            Self::Band => ("band", "Straight waistband", band::STRAIGHT, band::NEEDS),
            Self::BandPointed => ("bandPointed", "Pointed waistband", band::POINTED, band::NEEDS),
            Self::BandContour => ("bandContour", "Contour waistband", contour::MEASURES, contour::NEEDS),
            Self::Bias => ("bias", "Bias strip", band::BIAS, band::SEAMS),
            Self::SkirtFlared => ("skirtFlared", "Flared skirt", skirt::FLARED, skirt::NEEDS),
            Self::SkirtHalf => ("skirtHalf", "Half-circle skirt", skirt::HALF, skirt::NEEDS),
            Self::SkirtCircle => ("skirtCircle", "Circle skirt", skirt::CIRCLE, skirt::NEEDS),
            Self::Fitted => ("fitted", "Close-fitting bodice lining", fitted::MEASURES, bodice::NEEDS),
            Self::Dirndl => ("dirndl", "Dirndl bodice", dirndl::MEASURES, bodice::NEEDS),
            Self::Peplum => ("peplum", "Dirndl peplum", peplum::MEASURES, peplum::NEEDS),
            Self::Corset => ("corset", "Corset bodice", corset::MEASURES, bodice::NEEDS),
        }
    }
}

/// A piece to make something from, and its seams that the kind asks for, as [`crate::measure::seams`]
/// counts them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Base {
    pub piece: Piece,
    pub seams: Vec<usize>,
}

/// What a kind is made from.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Input {
    pub lengths: Vec<f64>,
    pub pieces: Vec<Base>,
}

/// The measures somebody typed. One that is missing has its starting value.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Values(Vec<(String, f64)>);

impl Values {
    pub fn set(&mut self, key: &str, value: f64) {
        self.0.retain(|(k, _)| k != key);
        self.0.push((key.to_owned(), value));
    }

    #[must_use]
    pub fn with(mut self, key: &str, value: f64) -> Self {
        self.set(key, value);
        self
    }
}

/// Why a piece can't be made.
#[derive(Clone, Copy, Debug, PartialEq, thiserror::Error)]
pub enum MadeError {
    #[error("There is no such measure")]
    Unknown,
    #[error("{label}: the value must be between {least} and {most}")]
    Range { label: &'static str, least: f64, most: f64 },
    #[error("{0}: a piece is missing")]
    Missing(&'static str),
    #[error("{0}: this seam of the piece is missing")]
    NoSeam(&'static str),
    #[error("The seam it is sewn to has no length")]
    NoLength,
    #[error("The centre must be a straight seam")]
    Centre,
    #[error("The piece has no bust dart. Draw one first")]
    NoDart,
    #[error("The piece is already as narrow at the waist as it should become")]
    Narrow,
    #[error("The lower edge of the piece is too wide for this waist. If the piece goes on below the waist, enter how far")]
    Wide,
    #[error("The side seams of front and back are not equally long")]
    Sides,
    #[error("There is a dart in the way that cannot be closed here")]
    DartStays,
    #[error("The ring would lie on itself. Make its radius larger")]
    SmallRing,
    #[error("The piece would lie on itself with these measures")]
    Overlaps,
    #[error("These measures leave no room for the piece")]
    NoRoom,
    #[error(transparent)]
    Cut(#[from] CutError),
    #[error(transparent)]
    Split(#[from] SplitError),
}

/// What a line drawn on a finished piece means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Fold,
    Dart,
    /// The seam line where the piece is stitched on, when that is not its edge.
    Seam,
    Gathering,
    Button,
    Buttonhole,
    /// A line of the piece it was made from.
    Kept,
}

/// How a piece is cut.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cutting {
    /// How many times. On the fold, each time counts as one whole piece.
    pub count: usize,
    /// The straight edge that lies on the fold of the cloth.
    pub fold: Option<(Point, Point)>,
}

/// A finished piece.
#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    /// Its name in English, for the translation, and its number where there are several of a name (else 0).
    pub name: &'static str,
    pub number: usize,
    pub outline: Line,
    pub lines: Vec<(Line, Role)>,
    /// Places of the notches, on the outline.
    pub notches: Vec<Point>,
    pub grain: Option<Line>,
    pub cutting: Cutting,
    /// The edges that are sewn to what it was measured from, each as an open line.
    pub sewn: Vec<Line>,
}

impl Made {
    fn new(name: &'static str, outline: Line, count: usize) -> Self {
        let cutting = Cutting { count, fold: None };
        Self { name, number: 0, outline, lines: vec![], notches: vec![], grain: None, cutting, sewn: vec![] }.grained(Vec2::new(0.0, 1.0))
    }

    /// With the grain in direction `along`, through the middle of the piece.
    fn grained(mut self, along: Vec2) -> Self {
        let path = self.outline.to_path();
        let middle = path.bounding_box().center();
        // The middle of a ring is not on it.
        let near = self.outline.nearest(middle).map(|n| n.p);
        let places = [Some(middle), near.map(|p| p + (p - middle).normalize() * 2.0), near.map(|p| p + (middle - p).normalize() * 2.0)];
        let within = places.into_iter().flatten().filter(|p| p.is_finite());
        self.grain = within.into_iter().find_map(|p| grain_pointing(&self.outline, p, along, Arrow::Down));
        self
    }

    fn grained_between(mut self, a: Point, b: Point) -> Self {
        self.grain = grain_between(a, b, Arrow::Down);
        self
    }

    fn on_fold(mut self, a: Point, b: Point) -> Self {
        self.cutting.fold = Some((a, b));
        self
    }

    /// The same piece moved, with everything on it.
    #[must_use]
    pub fn turned(mut self, by: Affine) -> Self {
        self.outline = self.outline.turned(by);
        self.lines = self.lines.into_iter().map(|(l, r)| (l.turned(by), r)).collect();
        self.notches = self.notches.into_iter().map(|p| by * p).collect();
        self.grain = self.grain.map(|l| l.turned(by));
        self.cutting.fold = self.cutting.fold.map(|(a, b)| (by * a, by * b));
        self.sewn = self.sewn.into_iter().map(|l| l.turned(by)).collect();
        self
    }

    pub fn bounds(&self) -> Rect {
        self.outline.to_path().bounding_box()
    }
}

/// The checked measures of a kind.
struct Set<'a> {
    kind: Kind,
    values: &'a Values,
}

impl Set<'_> {
    fn check(&self) -> Result<(), MadeError> {
        for (key, v) in &self.values.0 {
            let m = self.kind.measures().iter().find(|m| m.key == key).ok_or(MadeError::Unknown)?;
            let whole = matches!(m.unit, Unit::Count | Unit::Flag);
            if !(m.least..=m.most).contains(v) || (whole && v.fract() != 0.0) {
                return Err(MadeError::Range { label: m.label, least: m.least, most: m.most });
            }
        }
        Ok(())
    }

    fn get(&self, key: &str) -> f64 {
        let typed = self.values.0.iter().find(|(k, _)| k == key).map(|(_, v)| *v);
        typed.or_else(|| self.kind.measures().iter().find(|m| m.key == key).map(|m| m.start)).unwrap_or(f64::NAN)
    }

    fn on(&self, key: &str) -> bool {
        self.get(key) > 0.5
    }

    fn count(&self, key: &str) -> usize {
        self.get(key).max(1.0) as usize
    }

    /// How long the seam is that the piece is sewn to.
    fn length(&self, input: &Input) -> Result<f64, MadeError> {
        let long = if input.lengths.is_empty() { self.get("length") } else { input.lengths.iter().sum() };
        if long.is_finite() && long > 0.1 && input.lengths.iter().all(|l| *l >= 0.0) { Ok(long) } else { Err(MadeError::NoLength) }
    }
}

/// Where the seams that are sewn on meet, as shares of the whole; a single one has its middle marked.
fn joins(input: &Input) -> Vec<f64> {
    let whole: f64 = input.lengths.iter().sum();
    if input.lengths.len() < 2 || whole <= 0.0 {
        return vec![0.5];
    }
    let mut at = 0.0;
    let mut out: Vec<f64> = input
        .lengths
        .iter()
        .map(|l| {
            at += l / whole;
            at
        })
        .collect();
    out.pop();
    out
}

/// Make a piece, or the pieces, of a kind. They lie side by side, the first one where it was made.
pub fn make(kind: Kind, values: &Values, input: &Input) -> Result<Vec<Made>, MadeError> {
    let set = Set { kind, values };
    set.check()?;
    let wanted = kind.needs().iter().filter_map(|n| if let Need::Piece { label, seams } = n { Some((label, seams)) } else { None });
    for (i, (label, seams)) in wanted.enumerate() {
        let base = input.pieces.get(i).ok_or(MadeError::Missing(label))?;
        let count = crate::measure::seams(&base.piece.outline).len();
        for (k, name) in seams.iter().enumerate() {
            base.seams.get(k).filter(|s| **s < count).ok_or(MadeError::NoSeam(name))?;
        }
    }
    let made = match kind {
        Kind::FlounceCircle | Kind::FlounceHalf => flounce::ring(&set, input),
        Kind::FlounceSpiral => flounce::spiral(&set, input),
        Kind::Godet => godet::make(&set, input),
        Kind::Tiers => tiers::make(&set, input),
        Kind::Culottes => culottes::make(&set, input),
        Kind::Sleeve => sleeve::make(&set),
        Kind::Cuff => cuff::plain(&set, input),
        Kind::CuffTurned => cuff::turned(&set, input),
        Kind::CuffShaped => cuff::shaped(&set, input),
        Kind::TurnUp => turnup::make(&set, input),
        Kind::Band => band::plain(&set, input),
        Kind::BandPointed => band::pointed(&set, input),
        Kind::BandContour => contour::make(&set, input),
        Kind::Bias => band::bias(&set, input),
        Kind::SkirtFlared => skirt::flared(&set, input),
        Kind::SkirtHalf | Kind::SkirtCircle => skirt::circle(&set, input),
        Kind::Fitted => fitted::make(&set, input),
        Kind::Dirndl => dirndl::make(&set, input),
        Kind::Peplum => peplum::make(&set, input),
        Kind::Corset => corset::make(&set, input),
    }?;
    if made.iter().any(|m| !m.outline.nodes.iter().all(|n| n.p.is_finite() && n.h_in.is_finite() && n.h_out.is_finite())) {
        return Err(MadeError::NoRoom);
    }
    if made.iter().any(|m| crosses_itself(&m.outline)) {
        return Err(MadeError::Overlaps);
    }
    Ok(side_by_side(made))
}

/// The pieces in a row, their upper edges level with the first one's.
fn side_by_side(made: Vec<Made>) -> Vec<Made> {
    let mut free: Option<Point> = None;
    let row = |m: Made| {
        let at = m.bounds();
        let by = free.map_or(Vec2::ZERO, |f| f - at.origin());
        free = Some(Point::new(at.x1 + by.x + APART, at.y0 + by.y));
        m.turned(Affine::translate(by))
    };
    made.into_iter().map(row).collect()
}
