//! Dividing a line between parts of a drawing that lie at different places.

use kurbo::{BezPath, ParamCurve, Point};

use crate::cut::divide_at;
use crate::shape::{Line, backwards, inside};
use crate::split::meetings;

/// How many places of a line are looked at, per segment.
const LOOKS: usize = 7;
/// How far a border goes on straight beyond its end, for lines that run out over the edge (cm).
const BEYOND: f64 = 60.0;

/// An area with its edge.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Region {
    pub line: Line,
    path: BezPath,
}

impl Region {
    pub fn new(line: Line) -> Self {
        Self { path: line.to_path(), line }
    }

    /// The area between two lines that start at the same point, straight across between their ends.
    pub fn between(a: &Line, b: &Line) -> Self {
        let mut nodes = a.nodes.clone();
        nodes.extend(backwards(b).nodes);
        Self::new(Line { nodes, closed: true })
    }

    pub fn holds(&self, p: Point) -> bool {
        inside(&self.path, p)
    }

    /// How far `p` is from the area; 0 inside it.
    pub fn far(&self, p: Point) -> f64 {
        if self.holds(p) { 0.0 } else { self.line.nearest(p).map_or(f64::INFINITY, |n| n.distance) }
    }
}

/// Is every point of `line` a place?
pub(super) fn finite(line: &Line) -> bool {
    line.nodes.iter().all(|n| n.p.is_finite() && n.h_in.is_finite() && n.h_out.is_finite())
}

/// `line`, an open one, going on straight beyond its end.
pub(super) fn extended(line: &Line) -> Line {
    let mut out = line.clone();
    let way = crate::measure::directions(line, line.nodes.len().saturating_sub(1)).0;
    if let (Some(way), Some(last)) = (way, line.nodes.last()) {
        out.nodes.push(crate::shape::Node::corner(last.p + way * BEYOND));
    }
    out
}

/// The parts of `line` with the class that most of each one has. The line is divided where it meets one
/// of `borders`, but only where the class changes there.
pub(super) fn carve(line: &Line, borders: &[Line], class: &dyn Fn(Point) -> usize) -> Vec<(usize, Line)> {
    let of = |part: &Line| {
        let looks: Vec<usize> =
            part.iter_segments().flat_map(|s| (1..=LOOKS).map(move |k| s.eval(k as f64 / (LOOKS + 1) as f64))).map(class).collect();
        looks.iter().copied().max_by_key(|c| looks.iter().filter(|d| *d == c).count()).unwrap_or(0)
    };
    let at: Vec<Point> = borders.iter().flat_map(|b| meetings(line, b)).collect();
    let parts: Vec<(usize, Line)> = divide_at(line, &at).into_iter().map(|p| (of(&p), p)).collect();
    let before = |i: usize| if i > 0 { parts.get(i - 1) } else { parts.last().filter(|_| line.closed) };
    let changes: Vec<Point> = parts
        .iter()
        .enumerate()
        .filter(|(i, p)| before(*i).is_some_and(|b| b.0 != p.0))
        .filter_map(|(_, p)| p.1.nodes.first().map(|n| n.p))
        .collect();
    if changes.is_empty() {
        return vec![(parts.first().map_or(0, |p| p.0), line.clone())];
    }
    divide_at(line, &changes).into_iter().map(|p| (of(&p), p)).collect()
}
