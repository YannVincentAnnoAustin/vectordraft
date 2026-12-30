//! Open lines as the parts of an outline: cutting them, bending them and putting them together.

use kurbo::{Affine, ParamCurve, Point, Vec2};

use crate::measure::{directions, length};
use crate::points::along;
use crate::shape::{Line, Node, Place, SAME, backwards};

/// Two handles in line within this make a point run through without a corner (the sine).
const IN_LINE: f64 = 0.01;

pub(crate) fn long(line: &Line) -> f64 {
    length(line)
}

pub(crate) fn ends(line: &Line) -> Option<(Point, Point)> {
    Some((line.nodes.first()?.p, line.nodes.last()?.p))
}

pub(crate) fn start(line: &Line) -> Point {
    line.nodes.first().map_or(Point::ZERO, |n| n.p)
}

pub(crate) fn end(line: &Line) -> Point {
    line.nodes.last().map_or(Point::ZERO, |n| n.p)
}

/// The direction the line leaves its start in.
pub(crate) fn leaves(line: &Line) -> Vec2 {
    directions(line, 0).1.unwrap_or(Vec2::ZERO)
}

/// The direction the line arrives at its end in.
pub(crate) fn arrives(line: &Line) -> Vec2 {
    directions(line, line.nodes.len().saturating_sub(1)).0.unwrap_or(Vec2::ZERO)
}

/// Square to `v`: to the right of it as the page is seen, which is inside of an outline from x to y.
pub(crate) fn right(v: Vec2) -> Vec2 {
    Vec2::new(-v.y, v.x).normalize()
}

pub(crate) fn straight(a: Point, b: Point) -> Line {
    Line::polyline([a, b])
}

/// A curve from `a` in direction `out` to `b`, where it arrives in direction `into`: an arc if there is one.
pub(crate) fn curve(a: Point, out: Vec2, b: Point, into: Vec2) -> Line {
    let chord = a.distance(b);
    let (out, into) = (out.normalize(), into.normalize());
    let angle = out.cross(into).atan2(out.dot(into)).abs();
    let handle = if angle < 1e-6 { chord / 3.0 } else { chord * (2.0 / 3.0) * (0.25 * angle).tan() / (0.5 * angle).sin() };
    let nodes = vec![Node::new(a, a, a + out * handle), Node::new(b, b - into * handle, b)];
    Line { nodes, closed: false }
}

/// A curve like a quarter of an ellipse from `a` in direction `out` to `b`, where it arrives in direction
/// `into`: each handle is as long as the way in its direction asks for.
pub(crate) fn quarter(a: Point, out: Vec2, b: Point, into: Vec2) -> Line {
    let (chord, out, into) = (b - a, out.normalize(), into.normalize());
    let handle = |v: Vec2| (0.55 * chord.dot(v)).max(0.15 * chord.hypot());
    let nodes = vec![Node::new(a, a, a + out * handle(out)), Node::new(b, b - into * handle(into), b)];
    Line { nodes, closed: false }
}

/// A curve from `a` to `b` that arrives in direction `into` and lies `bow` to the right of the straight
/// line halfway (to the left when less than 0).
pub(crate) fn bow_to(a: Point, b: Point, into: Vec2, bow: f64) -> Line {
    let chord = b - a;
    let p2 = b - into.normalize() * (0.3 * chord.hypot());
    let middle = a.midpoint(b) + right(chord) * bow;
    // The curve runs through `middle` halfway.
    let p1 = ((middle.to_vec2() * 8.0 - a.to_vec2() - b.to_vec2()) / 3.0 - p2.to_vec2()).to_point();
    Line { nodes: vec![Node::new(a, a, p1), Node::new(b, p2, b)], closed: false }
}

/// The points of a closed line from point `i` on to point `k`, as an open line.
pub(crate) fn between(line: &Line, i: usize, k: usize) -> Line {
    let n = line.nodes.len().max(1);
    let steps = (k + n - i) % n;
    trimmed((0..=steps).filter_map(|s| line.nodes.get((i + s) % n).copied()).collect())
}

/// An open line without handles beyond its ends.
fn trimmed(mut nodes: Vec<Node>) -> Line {
    if let Some(n) = nodes.first_mut() {
        *n = n.without_in();
    }
    if let Some(n) = nodes.last_mut() {
        *n = n.without_out();
    }
    Line { nodes, closed: false }
}

/// The two parts of an open line on either side of the place `cm` along it. None beyond its ends.
pub(crate) fn cut(line: &Line, cm: f64) -> Option<[Line; 2]> {
    let whole = long(line);
    if !(cm > -SAME && cm < whole + SAME) {
        return None;
    }
    if line.nodes.len() < 2 {
        return Some([line.clone(), line.clone()]);
    }
    let from = Place { seg: 0, t: 0.0, p: start(line), distance: 0.0 };
    let at = along(line, &from, true, cm.clamp(0.0, whole)).ok()?.0;
    let mut line = line.clone();
    let i = line.insert(at.seg, at.t)?;
    let dot = |p: Point| Line { nodes: vec![Node::corner(p)], closed: false };
    let part = |from: usize, to: usize| trimmed(line.nodes.get(from..=to).unwrap_or(&[]).to_vec());
    let last = line.nodes.len() - 1;
    let first = if i == 0 { dot(start(&line)) } else { part(0, i) };
    let second = if i == last { dot(end(&line)) } else { part(i, last) };
    Some([first, second])
}

/// The place `cm` along an open line.
pub(crate) fn at(line: &Line, cm: f64) -> Option<Point> {
    cut(line, cm).map(|[a, _]| end(&a))
}

/// The part of an open line from `from` to `to` (cm along it).
pub(crate) fn part(line: &Line, from: f64, to: f64) -> Option<Line> {
    let [head, _] = cut(line, to)?;
    let [_, tail] = cut(&head, from)?;
    Some(tail)
}

/// How far along an open line the place nearest to `p` is (cm).
pub(crate) fn far_along(line: &Line, p: Point) -> f64 {
    let Some(at) = line.nearest(p) else { return 0.0 };
    (0..at.seg).map(|i| crate::measure::segment_length(line, i)).sum::<f64>() + line.into_segment(&at)
}

/// `line` with its end moved by `by` and its start held; what lies between moves by its share.
pub(crate) fn pulled(line: &Line, by: Vec2) -> Line {
    let Some((a, b)) = ends(line) else { return line.clone() };
    let v = b - a;
    if v.hypot() < SAME || by.hypot() == 0.0 {
        return line.clone();
    }
    let g = v / v.hypot2();
    // p + by * (p - a)·g as a linear map.
    let shear = Affine::new([1.0 + by.x * g.x, by.y * g.x, by.x * g.y, 1.0 + by.y * g.y, 0.0, 0.0]);
    line.turned(Affine::translate(a.to_vec2()) * shear * Affine::translate(-a.to_vec2()))
}

/// `line` with its start moved by `by` and its end held.
pub(crate) fn pulled_at_start(line: &Line, by: Vec2) -> Line {
    backwards(&pulled(&backwards(line), by))
}

/// Lines that go on where the one before ends, as one open line.
pub(crate) fn chain(lines: &[&Line]) -> Line {
    let mut nodes: Vec<Node> = vec![];
    for line in lines {
        let mut rest = line.nodes.iter();
        match (nodes.last_mut(), rest.next()) {
            (Some(last), Some(first)) => meet(last, first),
            (None, Some(first)) => nodes.push(*first),
            _ => {}
        }
        nodes.extend(rest);
    }
    Line { nodes, closed: false }
}

/// Lines that go on where the one before ends, as a closed one.
pub(crate) fn close(lines: &[&Line]) -> Line {
    let mut line = chain(lines);
    if line.nodes.len() > 2
        && let Some(last) = line.nodes.pop()
        && let Some(first) = line.nodes.first_mut()
    {
        let mut point = last;
        meet(&mut point, first);
        *first = Node { divides: first.divides, ..point };
    }
    line.closed = true;
    line
}

/// Let the line that ends at `last` go on as the one that starts at `first`.
fn meet(last: &mut Node, first: &Node) {
    let p = if last.p.distance(first.p) < SAME { last.p } else { last.p.midpoint(first.p) };
    let moved = |h: Point, q: Point| if h == q { p } else { h + (p - q) };
    let (h_in, h_out) = (moved(last.h_in, last.p), moved(first.h_out, first.p));
    let (a, b) = (p - h_in, h_out - p);
    let smooth = a.hypot() > SAME && b.hypot() > SAME && a.normalize().cross(b.normalize()).abs() < IN_LINE && a.dot(b) > 0.0;
    *last = Node { p, h_in, h_out, smooth, divides: last.divides || first.divides };
}

/// Where the ray from `p` in direction `way` first meets an open line: how far along the line (cm).
pub(crate) fn hit(line: &Line, p: Point, way: Vec2) -> Option<f64> {
    let ray = kurbo::Line::new(p, p + way.normalize() * 500.0);
    let hits = line.iter_segments().flat_map(|s| crate::meet::hits(&s, ray).into_iter().map(move |h| (h.on_line, s.eval(h.on_curve))));
    let first = hits.min_by(|a, b| a.0.total_cmp(&b.0))?;
    Some(far_along(line, first.1))
}

/// The number at which `f` is 0: from `near` outwards in steps, no farther than `lo` and `hi`. Where `f`
/// has no value it is not looked farther.
pub(crate) fn solve(f: impl Fn(f64) -> Option<f64>, near: f64, step: f64, [lo, hi]: [f64; 2]) -> Option<f64> {
    let near = near.clamp(lo, hi);
    let first = f(near)?;
    if first == 0.0 {
        return Some(near);
    }
    let mut sides = [Some((near, first)), Some((near, first))];
    while sides.iter().any(Option::is_some) {
        for (side, way) in sides.iter_mut().zip([step, -step]) {
            let Some(a) = *side else { continue };
            let x = (a.0 + way).clamp(lo, hi);
            let b = if x == a.0 { None } else { f(x).map(|y| (x, y)) };
            if let Some(b) = b
                && a.1 * b.1 <= 0.0
                && let Some(x) = narrowed(&f, a, b)
            {
                return Some(x);
            }
            *side = b;
        }
    }
    None
}

/// The zero between `a` and `b`, where `f` has opposite signs. None when it jumps there.
fn narrowed(f: &impl Fn(f64) -> Option<f64>, mut a: (f64, f64), mut b: (f64, f64)) -> Option<f64> {
    for k in 0..80 {
        if b.1.abs() < 1e-10 {
            return Some(b.0);
        }
        // Straight between the two, now and then the middle so that it always gets there.
        let x = if k % 4 == 3 || a.1 == b.1 { 0.5 * (a.0 + b.0) } else { b.0 - b.1 * (b.0 - a.0) / (b.1 - a.1) };
        let y = f(x)?;
        if y * b.1 < 0.0 {
            a = b;
        } else {
            a.1 *= 0.5;
        }
        b = (x, y);
        if (a.0 - b.0).abs() < 1e-13 {
            break;
        }
    }
    (b.1.abs() < 1e-7).then_some(b.0)
}
