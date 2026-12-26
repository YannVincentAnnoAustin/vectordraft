//! Measuring lines: the lengths of seams from corner to corner, and areas.

use kurbo::{ParamCurve, ParamCurveArclen, Point, Vec2};

use crate::shape::{Line, SAME, STRAIGHT};

/// How exactly a curve's length is worked out (cm).
const ACCURACY: f64 = 1e-7;
/// A bend of more than this makes a point of the line a corner, where one seam ends and the next begins.
const CORNER_DEGREES: f64 = 8.0;

/// A stretch of a line from corner to corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seam {
    /// The index of the point it starts at, and of the one it ends at.
    pub from: usize,
    pub to: usize,
    pub start: Point,
    pub end: Point,
    pub length: f64,
}

/// The length of one segment of a line.
pub fn segment_length(line: &Line, i: usize) -> f64 {
    line.segment(i).map_or(0.0, |s| s.arclen(ACCURACY))
}

pub fn length(line: &Line) -> f64 {
    (0..line.segments()).map(|i| segment_length(line, i)).sum()
}

/// The area a closed line surrounds (cm²).
pub fn area(line: &Line) -> f64 {
    line.signed_area().abs()
}

/// Where a seam that should be straight bends most.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bend {
    pub at: Point,
    /// How far that is from the seam's upper end, straight (cm; y points down).
    pub from_top: f64,
}

/// Where `seam` of `line`, which was meant to be straight, is off the straight line between its ends by
/// more than [`STRAIGHT`]. None for a straight one, and for one that is clearly a curve.
pub fn bend_of(line: &Line, seam: &Seam) -> Option<Bend> {
    let (a, b) = (seam.start, seam.end);
    let v = b - a;
    let off = |p: Point| (v.cross(p - a) / v.hypot().max(SAME)).abs();
    let places = seam_line(line, seam).iter_segments().flat_map(|c| (1..=16).map(move |k| c.eval(f64::from(k) / 16.0))).collect::<Vec<_>>();
    let at = places.into_iter().max_by(|a, b| off(*a).total_cmp(&off(*b))).filter(|p| (STRAIGHT..0.05 * v.hypot()).contains(&off(*p)))?;
    Some(Bend { at, from_top: at.distance(if a.y <= b.y { a } else { b }) })
}

/// `seam` of `line` as an open line of its own.
pub fn seam_line(line: &Line, seam: &Seam) -> Line {
    let n = line.nodes.len().max(1);
    let count = if seam.to > seam.from { seam.to - seam.from } else { seam.to + n - seam.from };
    Line { nodes: (0..=count).filter_map(|k| line.nodes.get((seam.from + k) % n).copied()).collect(), closed: false }
}

/// The place that is `cm` along `seam` from its start.
pub fn place_on(line: &Line, seam: &Seam, cm: f64) -> Point {
    let n = line.nodes.len().max(1);
    let count = if seam.to > seam.from { seam.to - seam.from } else { seam.to + n - seam.from };
    let mut left = cm.max(0.0);
    for c in (0..count).filter_map(|k| line.segment((seam.from + k) % n)) {
        let l = c.arclen(ACCURACY);
        if left <= l {
            let straight = c.p1 == c.p0 && c.p2 == c.p3;
            return if straight { c.p0.lerp(c.p3, left / l.max(SAME)) } else { c.eval(c.inv_arclen(left, ACCURACY)) };
        }
        left -= l;
    }
    seam.end
}

/// The direction a line arrives in at point `i`, and the one it leaves in.
pub(crate) fn directions(line: &Line, i: usize) -> (Option<Vec2>, Option<Vec2>) {
    let n = line.nodes.len();
    let before = if i > 0 { Some(i - 1) } else { line.closed.then(|| n.saturating_sub(1)) };
    let pick = |from: Point, to: [Point; 3]| to.into_iter().map(|q| q - from).find(|v| v.hypot() > SAME).map(Vec2::normalize);
    let arrive = before.and_then(|b| line.segment(b)).and_then(|s| pick(s.p3, [s.p2, s.p1, s.p0])).map(|v| -v);
    let leave = line.segment(i).and_then(|s| pick(s.p0, [s.p1, s.p2, s.p3]));
    (arrive, leave)
}

/// Is point `i` a corner, or meant to divide the line as one does? The ends of an open line do.
pub fn is_corner(line: &Line, i: usize) -> bool {
    line.nodes.get(i).is_some_and(|n| n.divides) || bends(line, i)
}

/// Does the line change its direction at point `i`, or end there?
pub fn bends(line: &Line, i: usize) -> bool {
    match directions(line, i) {
        (Some(a), Some(b)) => a.cross(b).atan2(a.dot(b)).abs() > CORNER_DEGREES.to_radians(),
        _ => true,
    }
}

/// The seams of a line, from corner to corner, in its own order.
pub fn seams(line: &Line) -> Vec<Seam> {
    let n = line.nodes.len();
    let count = line.segments();
    if count == 0 {
        return vec![];
    }
    let first = if line.closed { (0..n).find(|i| is_corner(line, *i)).unwrap_or(0) } else { 0 };
    let mut out = vec![];
    let mut from = first;
    let mut length = 0.0;
    for k in 0..count {
        let i = (first + k) % n;
        length += segment_length(line, i);
        let to = (i + 1) % n;
        if k + 1 == count || is_corner(line, to) {
            if let (Some(a), Some(b)) = (line.nodes.get(from), line.nodes.get(to)) {
                out.push(Seam { from, to, start: a.p, end: b.p, length });
            }
            from = to;
            length = 0.0;
        }
    }
    out
}
