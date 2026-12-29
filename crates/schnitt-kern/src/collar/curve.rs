//! Curves for collars: bows between two directions, lines beside others, and measures found by trying.

use kurbo::{Affine, CubicBez, ParamCurveArclen, Point, Vec2};

use super::CollarError;
use crate::allowance::edge::beside;
use crate::cut::divide_at;
use crate::measure::{Seam, directions, place_on};
use crate::seam;
use crate::shape::{Line, Node, SAME};

/// How exactly lengths are worked out here (cm).
const ACCURACY: f64 = 1e-10;
/// Two directions nearer than this are one (radians).
const FLAT: f64 = 1e-6;

/// The length of a line, finer than [`crate::measure::length`].
pub(crate) fn long(line: &Line) -> f64 {
    line.iter_segments().map(|s| s.arclen(ACCURACY)).sum()
}

/// `v` turned by a quarter against the clock, as seen on the page.
pub(crate) fn left(v: Vec2) -> Vec2 {
    Vec2::new(v.y, -v.x)
}

/// `v` turned by `degrees` with the clock, as seen on the page.
pub(crate) fn turned(v: Vec2, degrees: f64) -> Vec2 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    Vec2::new(cos * v.x - sin * v.y, sin * v.x + cos * v.y)
}

/// `v` moved by `by` without its shift.
pub(crate) fn way(by: Affine, v: Vec2) -> Vec2 {
    by * v.to_point() - by * Point::ZERO
}

/// The curve that leaves `a` along `u` and comes to `b` along `v`, with the handles of an arc.
pub(crate) fn arc(a: Point, u: Vec2, b: Point, v: Vec2) -> CubicBez {
    let (u, v) = (u.normalize(), v.normalize());
    let angle = u.cross(v).atan2(u.dot(v)).abs();
    let chord = a.distance(b);
    let handle = if angle < FLAT { chord / 3.0 } else { chord * (2.0 / 3.0) * (0.25 * angle).tan() / (0.5 * angle).sin() };
    let handle = handle.min(0.6 * chord);
    CubicBez::new(a, a + handle * u, b - handle * v, b)
}

/// The curve from `a` to `b` that leaves along the way to `x` and arrives from there.
pub(crate) fn round(a: Point, x: Point, b: Point) -> CubicBez {
    CubicBez::new(a, a.lerp(x, 2.0 / 3.0), b.lerp(x, 2.0 / 3.0), b)
}

/// The curve from `a` to `b` through `at` halfway, which comes to `b` along `v`, over `share` of the way.
pub(crate) fn through(a: Point, at: Point, b: Point, (v, share): (Vec2, f64)) -> CubicBez {
    let p2 = b - share * a.distance(b) * v.normalize();
    let sum = (8.0 * at.to_vec2() - a.to_vec2() - b.to_vec2()) / 3.0;
    CubicBez::new(a, (sum - p2.to_vec2()).to_point(), p2, b)
}

pub(crate) fn straight(a: Point, b: Point) -> CubicBez {
    CubicBez::new(a, a, b, b)
}

/// Curves that follow each other as one open line. Where it goes on in its direction there is no corner.
pub(crate) fn line(curves: impl IntoIterator<Item = CubicBez>) -> Line {
    let mut nodes: Vec<Node> = vec![];
    for c in curves {
        match nodes.last_mut() {
            Some(n) => n.h_out = n.p + (c.p1 - c.p0),
            None => nodes.push(Node::new(c.p0, c.p0, c.p1)),
        }
        nodes.push(Node::new(c.p3, c.p2, c.p3));
    }
    for n in &mut nodes {
        let (a, b) = (n.p - n.h_in, n.h_out - n.p);
        n.smooth = a.hypot() > SAME && b.hypot() > SAME && a.cross(b).abs() < 1e-4 * a.hypot() * b.hypot() && a.dot(b) > 0.0;
    }
    Line { nodes, closed: false }
}

/// Lines that follow each other as one.
pub(crate) fn joined(lines: &[&Line]) -> Line {
    line(lines.iter().flat_map(|l| l.iter_segments()))
}

/// The outline made of lines that follow each other, the last one leading back to the first. What is
/// missing between two of them is drawn straight.
pub(crate) fn ring(lines: &[&Line]) -> Line {
    let mut curves: Vec<CubicBez> = vec![];
    for c in lines.iter().flat_map(|l| l.iter_segments()).filter(|c| c.p0.distance(c.p3) > SAME) {
        if let Some(last) = curves.last().map(|l| l.p3).filter(|p| p.distance(c.p0) > SAME) {
            curves.push(straight(last, c.p0));
        }
        curves.push(c);
    }
    if let (Some(a), Some(b)) = (curves.last().map(|c| c.p3), curves.first().map(|c| c.p0))
        && a.distance(b) > SAME
    {
        curves.push(straight(a, b));
    }
    let mut made = line(curves);
    if let Some(last) = made.nodes.pop()
        && let Some(first) = made.nodes.first_mut()
    {
        first.h_in = first.p + (last.h_in - last.p);
    }
    made.closed = true;
    made
}

/// The line `width` beside `of`, on its left as it runs, seen on the page.
pub(crate) fn parallel(of: &Line, width: f64) -> Option<Line> {
    if width <= 0.0 {
        return (width == 0.0).then(|| of.clone());
    }
    let curves: Vec<CubicBez> = of.iter_segments().collect();
    beside(&curves, width).map(line)
}

/// The place `cm` along an open line.
pub(crate) fn along(line: &Line, cm: f64) -> Option<Point> {
    let to = line.nodes.len().checked_sub(1)?;
    Some(place_on(line, &Seam { from: 0, to, start: first(line)?, end: last(line)?, length: 0.0 }, cm))
}

/// An open line up to the place `cm` along it, and from there.
pub(crate) fn parted(line: &Line, cm: f64) -> Option<[Line; 2]> {
    let parts = divide_at(line, &[along(line, cm)?]);
    let [a, b] = parts.as_slice() else { return None };
    Some([a.clone(), b.clone()])
}

/// `outline` with its corner at `at` rounded; as it is without a reach.
pub(crate) fn rounded(outline: Line, at: Point, reach: f64) -> Result<Line, CollarError> {
    if reach <= 0.0 {
        return Ok(outline);
    }
    let i = outline.nodes.iter().position(|n| n.p.distance(at) < SAME).ok_or(CollarError::NoRoom)?;
    seam::round(&outline, i, reach).map_err(|_| CollarError::NoRoom)
}

/// The direction an open line leaves in, and the one it arrives in.
pub(crate) fn ends(line: &Line) -> Option<(Vec2, Vec2)> {
    Some((directions(line, 0).1?, directions(line, line.nodes.len().checked_sub(1)?).0?))
}

pub(crate) fn first(line: &Line) -> Option<Point> {
    line.nodes.first().map(|n| n.p)
}

pub(crate) fn last(line: &Line) -> Option<Point> {
    line.nodes.last().map(|n| n.p)
}

/// Where `f`, which rises between `low` and `high`, is 0.
pub(crate) fn solve((mut low, mut high): (f64, f64), f: impl Fn(f64) -> f64) -> Option<f64> {
    if !(f(low) <= 0.0 && f(high) >= 0.0) {
        return None;
    }
    for _ in 0..60 {
        let middle = 0.5 * (low + high);
        if f(middle) < 0.0 { low = middle } else { high = middle }
    }
    Some(0.5 * (low + high))
}
