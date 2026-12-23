//! Facings: a strip along a seam, as wide everywhere, cut as a piece of its own.

use kurbo::{CubicBez, Point, Vec2};

use crate::allowance::edge::beside;
use crate::cut::divide_at;
use crate::measure::{Seam, seams};
use crate::shape::{Line, Node, Piece, inside};
use crate::split::{SplitError, crossings, split};

/// How far the ends of the inner edge are drawn on to reach the seams beside (cm).
const BEYOND: f64 = 200.0;
/// How near a place on the new edge must be to an old one to come from it (cm).
const ON: f64 = 1e-4;

/// Why there is no facing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum FacingError {
    #[error("The piece has no closed outline")]
    NoOutline,
    #[error("The facing is too wide for this seam")]
    TooWide,
    #[error("The line leaves the piece or crosses itself")]
    Crosses,
}

impl From<SplitError> for FacingError {
    fn from(e: SplitError) -> Self {
        match e {
            SplitError::NoOutline => Self::NoOutline,
            SplitError::Crosses | SplitError::AlongEdge => Self::Crosses,
            SplitError::NoLine | SplitError::EndInside => Self::TooWide,
        }
    }
}

/// A facing, where it lies on its piece.
#[derive(Clone, Debug, PartialEq)]
pub struct Facing {
    pub piece: Piece,
    /// The line of the piece that each line comes from.
    pub from: Vec<usize>,
    /// For each segment of the outline, the piece's segment it lies on; none on the inner edge.
    pub segments: Vec<Option<usize>>,
}

/// The facing along seam number `seam` of `piece` (as [`seams`] counts them), `width` wide.
pub fn facing(piece: &Piece, seam: usize, width: f64) -> Result<Facing, FacingError> {
    let outline = &piece.outline;
    let all = seams(outline);
    let Some(s) = all.get(seam).filter(|_| outline.closed && all.len() > 1) else { return Err(FacingError::NoOutline) };
    let edge = inner_edge(outline, s, width).ok_or(FacingError::TooWide)?;
    // The half that has the middle of the seam on its edge.
    let middle = crate::measure::place_on(outline, s, 0.5 * s.length);
    part_with(piece, &edge, middle)
}

/// Divide `piece` along `edge` and take the part that has `p` on its outline.
pub(crate) fn part_with(piece: &Piece, edge: &Line, p: Point) -> Result<Facing, FacingError> {
    let halves = split(piece, edge, ON)?;
    let half = halves.into_iter().find(|h| h.piece.outline.nearest(p).is_some_and(|n| n.distance < ON)).ok_or(FacingError::TooWide)?;
    let segments = comes_from(&half.piece.outline, &piece.outline);
    Ok(Facing { piece: half.piece, from: half.from, segments })
}

/// For each segment of `new`, the segment of `old` it lies on.
fn comes_from(new: &Line, old: &Line) -> Vec<Option<usize>> {
    let of = |c: CubicBez| {
        let places = [0.3, 0.5, 0.7].map(|t| old.nearest(kurbo::ParamCurve::eval(&c, t)));
        let [_, middle, _] = places;
        places.iter().all(|n| n.is_some_and(|n| n.distance < ON)).then(|| middle.map(|n| n.seg)).flatten()
    };
    new.iter_segments().map(of).collect()
}

/// The line inside the outline that is `width` from `seam` everywhere and runs from edge to edge.
fn inner_edge(outline: &Line, seam: &Seam, width: f64) -> Option<Line> {
    if !(width.is_finite() && width > 0.0) {
        return None;
    }
    let n = outline.nodes.len();
    let count = if seam.to > seam.from { seam.to - seam.from } else { seam.to + n - seam.from };
    let curves: Vec<CubicBez> = (0..count).filter_map(|k| outline.segment((seam.from + k) % n)).collect();
    // Run backwards, the inside of the piece is on the other side.
    let back = |curves: Vec<CubicBez>| curves.iter().rev().map(|c| CubicBez::new(c.p3, c.p2, c.p1, c.p0)).collect::<Vec<_>>();
    let curves = if outline.signed_area() > 0.0 { back(beside(&back(curves), width)?) } else { beside(&curves, width)? };
    let (first, last) = (curves.first()?, curves.last()?);
    let toward = |from: Point, to: [Point; 3]| to.into_iter().map(|q| q - from).find(|v| v.hypot() > 1e-9).map(Vec2::normalize);
    let before = first.p0 - toward(first.p0, [first.p1, first.p2, first.p3])? * BEYOND;
    let after = last.p3 - toward(last.p3, [last.p2, last.p1, last.p0])? * BEYOND;
    let mut nodes = vec![Node::corner(before)];
    let mut h_in = first.p0;
    for c in &curves {
        nodes.push(Node::new(c.p0, h_in, c.p1));
        h_in = c.p2;
    }
    nodes.push(Node::new(last.p3, h_in, last.p3));
    nodes.push(Node::corner(after));
    let middle = curves.get(curves.len() / 2)?;
    run_through(outline, &Line { nodes, closed: false }, kurbo::ParamCurve::eval(middle, 0.5))
}

/// The part of `line` that runs through `p`, from edge to edge of `outline`.
pub(crate) fn run_through(outline: &Line, line: &Line, p: Point) -> Option<Line> {
    if !inside(&outline.to_path(), p) {
        return None;
    }
    let parts = divide_at(line, &crossings(line, outline));
    let on_edge = |n: Option<&Node>| n.and_then(|n| outline.nearest(n.p)).is_some_and(|n| n.distance < ON);
    let of = |l: &Line| l.nearest(p).map_or(f64::INFINITY, |n| n.distance);
    let part = parts.into_iter().min_by(|a, b| of(a).total_cmp(&of(b)))?;
    (of(&part) < ON && on_edge(part.nodes.first()) && on_edge(part.nodes.last())).then_some(part)
}
