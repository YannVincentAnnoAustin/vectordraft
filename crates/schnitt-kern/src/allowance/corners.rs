//! The corners of a piece, for choosing how the allowances meet at each of them.
//!
//! Corner `i` lies at the end of seam `i`, where the next one follows.

use std::f64::consts::PI;

use kurbo::Point;

use super::keep::{self, Given};
use super::{Corner, NoteKind, allowance, darts};
use crate::measure::{directions, seams};
use crate::shape::Line;

/// A corner with less cloth than this is squared along with the other sharp ones (degrees).
pub const SHARP: f64 = 89.0;

/// A corner whose shape can be chosen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CornerAt {
    pub corner: usize,
    /// Its place on the seam line.
    pub at: Point,
    /// The cloth between its two seams (degrees); more than 180 at an inner corner.
    pub angle: f64,
}

impl CornerAt {
    pub fn inner(&self) -> bool {
        self.angle > 180.0
    }
}

/// The corners of `outline`, without those of darts that get no allowance: their tips and mouths
/// are not shaped.
pub fn corners(outline: &Line, given: &[Given]) -> Vec<CornerAt> {
    let all = seams(outline);
    let n = all.len();
    if !outline.closed || n < 2 || given.len() != n {
        return vec![];
    }
    let none = |i: usize| given.get(i % n).is_some_and(|g| g.width == 0.0);
    let darts: Vec<usize> = darts(outline).iter().filter(|d| none(d.corner) && none(d.corner + 1)).map(|d| d.corner).collect();
    // A dart takes the corner before it, its tip and the corner after it.
    let of_dart = |i: usize| darts.iter().any(|d| [(d + n - 1) % n, *d, (d + 1) % n].contains(&i));
    let sense = outline.signed_area().signum();
    let one = |(i, s): (usize, &crate::measure::Seam)| {
        let (arrive, leave) = directions(outline, s.to);
        let (arrive, leave) = (arrive?, leave?);
        let turn = sense * arrive.cross(leave).atan2(arrive.dot(leave));
        Some(CornerAt { corner: i, at: s.end, angle: (PI - turn).to_degrees() })
    };
    all.iter().enumerate().filter(|(i, _)| !of_dart(*i)).filter_map(one).collect()
}

/// Can corner `i` be made as `kind`? An inner corner has one way only.
pub fn possible(outline: &Line, given: &[Given], other: bool, at: &CornerAt, kind: Corner) -> bool {
    if kind == Corner::Extend {
        return true;
    }
    if at.inner() {
        return false;
    }
    let mut plan = keep::plan_for(given, outline, other);
    let Some(corner) = plan.corners.get_mut(at.corner) else { return false };
    *corner = kind;
    let refused = |k: NoteKind| matches!(k, NoteKind::CornerExtended { corner, .. } if corner == at.corner);
    allowance(outline, &plan).is_ok_and(|a| !a.notes.iter().any(|n| refused(n.kind)))
}

/// Which seam of corner `i` is taken first when nothing else is said: the one with the wider
/// allowance (a side seam before an armhole), of two as wide the longer one. Squared, it is sewn
/// first; mirrored, it is the one folded over.
pub fn first_leads(given: &[Given], i: usize) -> bool {
    let n = given.len().max(1);
    let (Some(a), Some(b)) = (given.get(i % n), given.get((i + 1) % n)) else { return true };
    if a.hem != b.hem {
        return a.hem;
    }
    if (a.width - b.width).abs() > 1e-9 { a.width > b.width } else { a.length >= b.length - 1e-9 }
}

/// The sharp outer corners that can be squared, each with the shape that does it. Hems, folds and
/// darts stay as they are.
pub fn sharp(outline: &Line, given: &[Given], other: bool) -> Vec<(usize, Corner)> {
    let n = given.len().max(1);
    let plain = |i: usize| given.get(i % n).is_some_and(|g| !g.hem && g.width > 0.0);
    let squared = |at: CornerAt| {
        let kind = if first_leads(given, at.corner) { Corner::SquareToFirst } else { Corner::SquareToSecond };
        possible(outline, given, other, &at, kind).then_some((at.corner, kind))
    };
    corners(outline, given).into_iter().filter(|at| at.angle < SHARP && plain(at.corner) && plain(at.corner + 1)).filter_map(squared).collect()
}
