//! Pockets: the opening on the piece, and the pieces to cut for it. A pocket at the front takes the
//! corner between the waist and the side off the piece. All of it is free once it is drawn.

use kurbo::{ParamCurve, Point, Vec2};

use crate::facing::FacingError;
use crate::meet::inside;
use crate::shape::{Line, Piece};

mod darts;
mod front;
mod inseam;
mod kind;
mod patch;
mod slit;
mod welt;

pub use front::Corner;
pub use kind::{Field, Kind, Settings, Tick};
pub use welt::{Measures, Pocket, upright, welt_pocket};

/// How near a place must be to a line to lie on it (cm).
const ON: f64 = 1e-4;
/// How far a pocket may stand out of its piece without a word (cm).
const OUT: f64 = 0.05;
/// A grain line is looked for at so many places across and down a piece.
const LOOKS: usize = 9;

#[derive(Clone, Copy, Debug, PartialEq, thiserror::Error)]
pub enum PocketError {
    #[error("The measures of the pocket must be larger than 0")]
    Measures,
    #[error("The piece has no closed outline")]
    NoOutline,
    #[error("Click the waist first, then the side seam beside it")]
    NoCorner,
    #[error("There is a dart here. Click the seam beside it")]
    OnDart,
    #[error("The seam is too short for this pocket")]
    SeamTooShort,
    #[error("The opening leaves the piece")]
    Leaves,
    #[error("The opening runs through a dart. Start it beside the dart, or turn the dart to another place first")]
    ThroughDart,
    #[error("A dart in the pocket bag cannot be closed. Turn it to another place first, or make the bag smaller")]
    DartInBag,
    #[error("The bag must reach deeper than the opening")]
    Shallow,
    #[error("The bag does not fit here. Change its measures")]
    Bag,
    #[error("The turn-in does not fit here. Make it narrower, or take a facing instead")]
    TurnIn,
    #[error(transparent)]
    Facing(#[from] FacingError),
}

/// What is said about a pocket that was drawn all the same.
pub const STANDS_OUT: &str = "The pocket reaches beyond the edge of the piece";

/// What a line or a piece of a pocket is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Welts,
    SingleWelt,
    Flap,
    Patch,
    Bag,
    SmallBag,
    LargeBag,
    FrontBag,
    BackBag,
    Strip,
    Facing,
    /// The cloth on the large bag, which shows in the opening.
    Cloth,
    Coin,
    /// Lines on the pieces: where to fold, where the opening lies, where the welt is sewn on.
    Fold,
    Opening,
    SewnOn,
}

/// A piece to cut for the pocket, where it lies on the piece it is for.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub what: What,
    pub outline: Line,
    pub lines: Vec<(What, Line)>,
    /// The way of the grain.
    pub grain: Vec2,
}

impl Part {
    fn new(what: What, outline: Line, grain: Vec2) -> Self {
        Self { what, outline, lines: vec![], grain }
    }

    /// A place for the grain line: the middle, or where there is room for one.
    pub fn grain_at(&self) -> Option<Point> {
        use kurbo::Shape;
        let b = self.outline.to_path().bounding_box();
        let at = |i: usize, k: usize| Point::new(b.x0 + b.width() * i as f64 / 10.0, b.y0 + b.height() * k as f64 / 10.0);
        let mut all: Vec<Point> = (1..=LOOKS).flat_map(|i| (1..=LOOKS).map(move |k| at(i, k))).collect();
        all.sort_by(|p, q| p.distance(b.center()).total_cmp(&q.distance(b.center())));
        all.into_iter().find(|p| crate::marks::grain(&self.outline, *p, self.grain).is_some())
    }
}

/// The piece once the corner at the opening is off.
#[derive(Clone, Debug, PartialEq)]
pub struct Rest {
    pub piece: Piece,
    /// The line of the piece that each of its lines comes from.
    pub from: Vec<usize>,
    /// For each segment of the outline, the piece's segment it lies on or mirrors.
    pub segments: Vec<Option<usize>>,
    /// Around the corner that is off.
    pub corner: Line,
}

/// A pocket.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Made {
    /// What is left of the piece; none when it stays as it is.
    pub rest: Option<Rest>,
    /// The edge that stays open, where the pocket lies between two seams or in one.
    pub opening: Option<Line>,
    /// The lines on the piece.
    pub drawn: Vec<(What, Vec<Line>)>,
    pub parts: Vec<Part>,
    /// Where notches go on the piece.
    pub notches: Vec<Point>,
    /// Some of it stands out of the piece.
    pub stands_out: bool,
}

/// Where a pocket goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum At {
    /// The opening begins at `start` and runs `along`.
    Opening { start: Point, along: Vec2 },
    /// Over the corner between the seams that these two places are on, the waist first. How far from the
    /// corner it begins and ends is a measure.
    Seams { waist: Point, side: Point },
    /// Along seam number `0` of the piece.
    Seam(usize),
}

/// The pocket `set` at a place of `piece`. The bag hangs `down`, the way of the piece's grain.
pub fn pocket(piece: &Piece, at: At, set: &Settings, down: Vec2) -> Result<Made, PocketError> {
    if down.hypot() < 1e-9 || !piece.outline.closed {
        return Err(PocketError::NoOutline);
    }
    let down = down.normalize();
    let mut made = match (set.kind, at) {
        (Kind::Welt, At::Opening { start, along }) => slit::welt(start, along, set, down)?,
        (Kind::SingleWelt, At::Opening { start, along }) => slit::single(start, along, set, down)?,
        (Kind::Flap, At::Opening { start, along }) => slit::flap(start, along, set, down)?,
        (Kind::Patch, At::Opening { start, along }) => patch::patch(start, along, set, down)?,
        (Kind::InSeam, At::Seam(seam)) => inseam::inseam(piece, seam, set, down)?,
        (kind, At::Seams { waist, side }) if kind.is_front() => front::front(piece, &Corner::find(piece, waist, side)?, set, down)?,
        _ => return Err(PocketError::NoCorner),
    };
    let region = piece.outline.to_path();
    let out = |p: Point| !inside(&region, p) && piece.outline.nearest(p).is_none_or(|n| n.distance > OUT);
    let places = |l: &Line| l.iter_segments().flat_map(|s| (0..=8).map(move |k| s.eval(f64::from(k) / 8.0))).collect::<Vec<_>>();
    made.stands_out = made.drawn.iter().filter(|(what, _)| *what != What::Fold).flat_map(|(_, l)| l).flat_map(places).any(out);
    Ok(made)
}

/// One closed line of open ones, each of which begins where the one before ends.
fn joined(lines: &[Line]) -> Line {
    let mut nodes: Vec<crate::shape::Node> = vec![];
    for line in lines {
        match (nodes.last_mut(), line.nodes.first()) {
            (Some(last), Some(first)) => {
                last.h_out = if first.h_out == first.p { last.p } else { first.h_out };
                last.smooth = false;
            }
            _ => nodes.extend(line.nodes.first()),
        }
        nodes.extend(line.nodes.iter().skip(1));
    }
    let last = nodes.pop();
    if let (Some(last), Some(first)) = (last, nodes.first_mut()) {
        first.h_in = if last.h_in == last.p { first.p } else { last.h_in };
        first.smooth = false;
    }
    Line { nodes, closed: true }.without_doubles()
}
