//! Points on a line: those that divide it, as corners do, and those that only shape its curve.

use std::fmt;

use kurbo::{ParamCurve, ParamCurveArclen, Point, Vec2};

use crate::measure::{bends, directions, is_corner, segment_length};
use crate::shape::{Line, Place, SAME};

/// How exactly a curve's length is worked out (cm).
const ACCURACY: f64 = 1e-7;

/// Why a point cannot be put on a line or changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointError {
    /// The line has a corner there: it cannot run through.
    Sharp,
    /// The line ends there.
    End,
    /// The measure is longer than the line from the corner to the next one.
    TooFar,
    /// There is no such point on the line.
    Nowhere,
}

impl fmt::Display for PointError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Sharp => "The line has a corner here: it stays a corner point",
            Self::End => "The line ends here: its ends stay corner points",
            Self::TooFar => "The line is shorter than this measure",
            Self::Nowhere => "There is no point here",
        })
    }
}

/// The two corners a place on a line lies between, with how far it is from either along the line (cm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Between {
    /// The points before and after, in the line's own order.
    pub corners: [usize; 2],
    pub far: [f64; 2],
}

impl Between {
    /// Which of the two corners is nearer.
    pub fn nearer(&self) -> usize {
        usize::from(self.far[1] < self.far[0])
    }
}

/// Between which corners of `line` the place `at` is. A closed line without any starts at its first point.
pub fn between(line: &Line, at: &Place) -> Option<Between> {
    let (n, count) = (line.nodes.len(), line.segments());
    if at.seg >= count {
        return None;
    }
    let stops = |i: usize| is_corner(line, i) || (i == 0 && line.closed && !(0..n).any(|k| is_corner(line, k)));
    let into = line.into_segment(at);
    let mut far = [into, segment_length(line, at.seg) - into];
    let mut first = at.seg;
    while !stops(first) {
        first = (first + n - 1) % n;
        far[0] += segment_length(line, first);
    }
    let mut last = (at.seg + 1) % n;
    while !stops(last) {
        far[1] += segment_length(line, last);
        last = (last + 1) % n;
    }
    Some(Between { corners: [first, last], far })
}

/// The place that is `cm` along `line` from point `corner`, forwards or backwards, before the next corner.
pub fn place_from(line: &Line, corner: usize, forwards: bool, cm: f64) -> Result<Place, PointError> {
    let (n, count) = (line.nodes.len(), line.segments());
    let mut left = if cm >= 0.0 { cm } else { return Err(PointError::Nowhere) };
    let mut i = corner;
    for _ in 0..count {
        let seg = if forwards { i } else { (i + n - 1) % n };
        let Some(s) = line.segment(seg).filter(|_| forwards || line.closed || i > 0) else { break };
        let long = segment_length(line, seg);
        if left <= long + SAME {
            let along = if forwards { left } else { long - left }.clamp(0.0, long);
            let straight = s.p1 == s.p0 && s.p2 == s.p3;
            let t = if straight { along / long.max(SAME) } else { s.inv_arclen(along, ACCURACY) };
            let p = if straight { s.p0.lerp(s.p3, t) } else { s.eval(t) };
            return Ok(Place { seg, t, p, distance: 0.0 });
        }
        left -= long;
        i = if forwards { (i + 1) % n } else { seg };
        if is_corner(line, i) {
            break;
        }
    }
    Err(PointError::TooFar)
}

/// `line` with a point at `at` that divides it, and which one that is. The line keeps its shape. A point
/// that is there already divides it then.
pub fn divided(line: &Line, at: &Place) -> Result<(Line, usize), PointError> {
    let mut out = line.clone();
    let i = out.insert(at.seg, at.t).ok_or(PointError::Nowhere)?;
    let bent = bends(&out, i);
    out.nodes.get_mut(i).ok_or(PointError::Nowhere)?.divides = !bent;
    Ok((out, i))
}

/// `line` with point `i` changed from one that divides it into one that only shapes the curve, or back.
/// The line keeps its shape.
pub fn toggled(line: &Line, i: usize) -> Result<Line, PointError> {
    let node = line.nodes.get(i).ok_or(PointError::Nowhere)?;
    if !line.closed && (i == 0 || i + 1 == line.nodes.len()) {
        return Err(PointError::End);
    }
    if bends(line, i) {
        return Err(PointError::Sharp);
    }
    let divides = !node.divides;
    let mut out = line.clone();
    if !divides {
        with_handles(&mut out, i);
    }
    if let Some(n) = out.nodes.get_mut(i) {
        (n.divides, n.smooth) = (divides, true);
    }
    Ok(out)
}

/// Give point `i` the handles it lacks, on the straight segments beside it, so that the line keeps running
/// smoothly through it when it or a point beside it moves.
fn with_handles(line: &mut Line, i: usize) {
    let n = line.nodes.len();
    let (before, after) = ((i + n - 1) % n, (i + 1) % n);
    let at = |k: usize| line.nodes.get(k).map(|n| n.p);
    let (Some(a), Some(b)) = (at(before), at(after)) else { return };
    let (arrive, leave) = directions(line, i);
    let Some(node) = line.nodes.get_mut(i) else { return };
    let third = |to: Point| to.distance(node.p) / 3.0;
    let (back, out) = (third(a), third(b));
    if node.h_in == node.p {
        node.h_in = node.p - arrive.unwrap_or(Vec2::ZERO) * back;
    }
    if node.h_out == node.p {
        node.h_out = node.p + leave.unwrap_or(Vec2::ZERO) * out;
    }
}

/// Does point `i` only shape the curve?
pub fn shapes(line: &Line, i: usize) -> bool {
    i < line.nodes.len() && !is_corner(line, i)
}

/// `line` with point `i`, which only shapes the curve, moved to `to` with its handles.
pub fn moved(line: &Line, i: usize, to: Point) -> Result<Line, PointError> {
    if !shapes(line, i) {
        return Err(if i < line.nodes.len() { PointError::Sharp } else { PointError::Nowhere });
    }
    let mut out = line.clone();
    with_handles(&mut out, i);
    if let Some(n) = out.nodes.get_mut(i) {
        let by = to - n.p;
        (n.p, n.h_in, n.h_out, n.smooth) = (to, n.h_in + by, n.h_out + by, true);
    }
    Ok(out)
}

/// `line` with a handle of point `i` moved to `to`: the one before it, or with `out` the one after it.
/// Where the line runs through the point without a corner, the other handle turns along and keeps its length.
pub fn bent(line: &Line, i: usize, out: bool, to: Point) -> Result<Line, PointError> {
    let through = !bends(line, i);
    let mut made = line.clone();
    let n = made.nodes.get_mut(i).ok_or(PointError::Nowhere)?;
    let (moved, other) = if out { (&mut n.h_out, &mut n.h_in) } else { (&mut n.h_in, &mut n.h_out) };
    *moved = to;
    let away = to - n.p;
    let long = other.distance(n.p);
    if through && away.hypot() > SAME && long > SAME {
        *other = n.p - away.normalize() * long;
    }
    Ok(made)
}
