//! Lines the pieces are drawn with: arcs, curves given by a formula, and outlines put together from them.

use kurbo::{Point, Vec2};

use crate::measure::{self, Seam, bends, length};
use crate::shape::{Line, Node, SAME};

/// The most an arc turns from one point to the next (radians).
const STEP: f64 = 0.2;

pub(super) fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

pub(super) fn straight(a: Point, b: Point) -> Line {
    Line::polyline([a, b])
}

/// A curve from `a`, where it leaves along `out`, to `b`, where it arrives along `into`. The lengths of
/// both are those of the handles.
pub(super) fn bent(a: Point, out: Vec2, b: Point, into: Vec2) -> Line {
    Line { nodes: vec![Node::new(a, a, a + out), Node::new(b, b - into, b)], closed: false }
}

/// The curve `f`, which says the point and how fast it moves, from `from` to `to` in `steps` pieces.
pub(super) fn drawn(from: f64, to: f64, steps: usize, handle: f64, f: impl Fn(f64) -> (Point, Vec2)) -> Line {
    let steps = steps.max(1);
    let each = (to - from) / steps as f64;
    let node = |k: usize| {
        let (p, v) = f(from + each * k as f64);
        let h = v * each * handle;
        let (h_in, h_out) = (if k == 0 { p } else { p - h }, if k == steps { p } else { p + h });
        Node { smooth: k > 0 && k < steps, ..Node::new(p, h_in, h_out) }
    };
    Line { nodes: (0..=steps).map(node).collect(), closed: false }
}

/// The arc around `z` with radius `r` from angle `from` to `to` (radians, from x to y).
pub(super) fn arc(z: Point, r: f64, from: f64, to: f64) -> Line {
    let steps = ((to - from).abs() / STEP).ceil().max(1.0) as usize;
    let each = (to - from) / steps as f64;
    let handle = if each.abs() < 1e-9 { 1.0 / 3.0 } else { 4.0 / 3.0 * (0.25 * each).tan() / each };
    drawn(from, to, steps, handle, |a| (z + r * Vec2::from_angle(a), r * Vec2::from_angle(a + std::f64::consts::FRAC_PI_2)))
}

/// Lines that follow each other as one open line.
pub(super) fn chain(parts: &[Line]) -> Line {
    let mut nodes: Vec<Node> = vec![];
    for part in parts {
        let mut rest = part.nodes.as_slice();
        if let (Some(last), Some(first)) = (nodes.last_mut(), rest.first())
            && last.p.distance(first.p) < 1e-3
        {
            last.h_out = if first.h_out == first.p { last.p } else { first.h_out };
            last.smooth = false;
            rest = rest.get(1..).unwrap_or(&[]);
        }
        nodes.extend_from_slice(rest);
    }
    Line { nodes, closed: false }
}

/// Lines that follow each other as a closed outline. Each is a seam of its own, even where the next one
/// goes on without a corner.
pub(super) fn closed(parts: &[Line]) -> Line {
    let mut line = chain(parts);
    let ends: Vec<Point> = parts.iter().filter_map(|l| l.nodes.last()).map(|n| n.p).collect();
    if let [first, .., last] = line.nodes.as_mut_slice()
        && first.p.distance(last.p) < 1e-3
    {
        first.h_in = if last.h_in == last.p { first.p } else { last.h_in };
        line.nodes.pop();
    }
    line.closed = true;
    let soft: Vec<usize> = (0..line.nodes.len()).filter(|i| !bends(&line, *i)).collect();
    for (i, n) in line.nodes.iter_mut().enumerate() {
        n.divides |= soft.contains(&i) && ends.iter().any(|p| p.distance(n.p) < 1e-3);
    }
    line
}

/// The place `cm` along an open line.
pub(super) fn along(line: &Line, cm: f64) -> Point {
    let (Some(a), Some(b)) = (line.nodes.first(), line.nodes.last()) else { return Point::ORIGIN };
    let whole = Seam { from: 0, to: line.nodes.len() - 1, start: a.p, end: b.p, length: 0.0 };
    measure::place_on(line, &whole, cm)
}

/// The places at `shares` of the length of an open line.
pub(super) fn at_shares(line: &Line, shares: &[f64]) -> Vec<Point> {
    let long = length(line);
    shares.iter().map(|s| along(line, s * long)).collect()
}

/// The part of an open line from `from` to `to` (cm along it).
pub(super) fn part(line: &Line, from: f64, to: f64) -> Line {
    let mut line = line.clone();
    let long = length(&line);
    let mut put = |cm: f64| {
        let p = along(&line, cm.clamp(0.0, long));
        let at = line.nearest(p)?;
        line.insert(at.seg, at.t)?;
        Some(p)
    };
    let (Some(a), Some(b)) = (put(from), put(to)) else { return Line::default() };
    let find = |p: Point| line.nodes.iter().position(|n| n.p.distance(p) < 10.0 * SAME).unwrap_or(0);
    let mut nodes = line.nodes.get(find(a)..=find(b)).unwrap_or(&[]).to_vec();
    if let Some(n) = nodes.first_mut() {
        *n = n.without_in();
    }
    if let Some(n) = nodes.last_mut() {
        *n = n.without_out();
    }
    Line { nodes, closed: false }
}

/// The value between `low` and `high` for which `f`, which rises, is 0.
pub(super) fn solved(mut low: f64, mut high: f64, f: impl Fn(f64) -> f64) -> Option<f64> {
    if !(f(low) <= 0.0 && f(high) >= 0.0) {
        return None;
    }
    for _ in 0..60 {
        let m = 0.5 * (low + high);
        if f(m) < 0.0 { low = m } else { high = m }
    }
    Some(0.5 * (low + high))
}
