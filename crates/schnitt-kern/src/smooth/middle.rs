//! The line in the middle of two that run beside each other: halfway between the places that are the same
//! share of the way along each.

use kurbo::{CubicBez, ParamCurve, ParamCurveNearest, Point, Vec2};

use super::{Run, through};
use crate::measure::is_corner;
use crate::shape::{Line, backwards};

/// How near the drawn curve comes to the line exactly in the middle (cm).
const NEAR: f64 = 0.01;
/// The most curves between two corners.
const MOST: u32 = 8;
/// Into how many places a curve is divided to compare it.
const PLACES: u32 = 40;
/// Corners nearer to each other than this share of the length are one.
const ONE: f64 = 0.02;

/// The middle of `a` and `b`, running as `a` does. None when they are farther apart than they are long.
pub(super) fn between(a: &Line, b: &Line) -> Option<Line> {
    let end = |l: &Line, last: bool| (if last { l.nodes.last() } else { l.nodes.first() }).map(|n| n.p);
    let (a0, a1, b0, b1) = (end(a, false)?, end(a, true)?, end(b, false)?, end(b, true)?);
    let turned = a0.distance(b0) + a1.distance(b1) > a0.distance(b1) + a1.distance(b0);
    let b = if turned { backwards(b) } else { b.clone() };
    let runs = [Run::of(a, 256), Run::of(&b, 256)];
    let shorter = runs[0].length().min(runs[1].length());
    let apart = (0..=20).map(|k| f64::from(k) / 20.0).map(|t| runs[0].at(t).distance(runs[1].at(t))).sum::<f64>() / 21.0;
    if shorter <= 0.0 || apart > shorter {
        return None;
    }
    let at = |t: f64| runs[0].at(t).midpoint(runs[1].at(t));
    let mut breaks: Vec<f64> = [corners(a), corners(&b)].concat();
    breaks.sort_by(f64::total_cmp);
    breaks.dedup_by(|x, y| (*x - *y).abs() < ONE);
    let marks: Vec<f64> = std::iter::once(0.0).chain(breaks).chain([1.0]).collect();
    let mut curves = vec![];
    let mut corner = vec![];
    for (from, to) in marks.iter().zip(marks.iter().skip(1)) {
        corner.push(curves.len());
        curves.extend(fitted(&at, *from, *to));
    }
    Some(through(&curves, |i| !corner.contains(&i)))
}

/// Where along `line` its corners are, from 0 to 1, without its ends.
fn corners(line: &Line) -> Vec<f64> {
    let whole = crate::measure::length(line);
    let mut far = 0.0;
    let mut out = vec![];
    for i in 0..line.segments() {
        if i > 0 && is_corner(line, i) {
            out.push(far / whole);
        }
        far += crate::measure::segment_length(line, i);
    }
    out.retain(|t| (ONE..1.0 - ONE).contains(t));
    out
}

/// As few curves as follow `at` from `from` to `to`.
fn fitted(at: &impl Fn(f64) -> Point, from: f64, to: f64) -> Vec<CubicBez> {
    let mut best = vec![];
    for count in 1..=MOST {
        let place = |k: u32| from + (to - from) * f64::from(k) / f64::from(count);
        best.clear();
        let mut worst: f64 = 0.0;
        for k in 0..count {
            let (curve, off) = fit(at, (place(k), place(k + 1)), (from, to));
            worst = worst.max(off);
            best.push(curve);
        }
        if worst < NEAR {
            break;
        }
    }
    best
}

/// The curve nearest to `at` between two places, with its directions there, and how far it is off at most.
fn fit(at: &impl Fn(f64) -> Point, (from, to): (f64, f64), ends: (f64, f64)) -> (CubicBez, f64) {
    let step = 1e-3 * (to - from);
    let direction = |t: f64| (at((t + step).min(ends.1)) - at((t - step).max(ends.0))).normalize();
    let (p, q, u, v) = (at(from), at(to), direction(from), direction(to));
    let chord = p.distance(q);
    let places: Vec<Point> = (0..=PLACES).map(|k| at(from + (to - from) * f64::from(k) / f64::from(PLACES))).collect();
    let mut on: Vec<f64> = (0..=PLACES).map(|k| f64::from(k) / f64::from(PLACES)).collect();
    let curve = |a: f64, b: f64| CubicBez::new(p, p + u * a, q - v * b, q);
    let mut best = (curve(chord / 3.0, chord / 3.0), f64::INFINITY);
    for _ in 0..12 {
        let (a, b) = handles((p, q, u, v), &places, &on).unwrap_or((chord / 3.0, chord / 3.0));
        let c = curve(a.clamp(0.02 * chord, 2.0 * chord), b.clamp(0.02 * chord, 2.0 * chord));
        let near: Vec<(f64, f64)> = places.iter().map(|q| c.nearest(*q, 1e-9)).map(|n| (n.t, n.distance_sq.sqrt())).collect();
        let off = near.iter().map(|n| n.1).fold(0.0, f64::max);
        if off < best.1 {
            best = (c, off);
        }
        on = near.into_iter().map(|n| n.0).collect();
    }
    best
}

/// How long the handles are with which the curve passes nearest to `places` at `on`.
fn handles((p, q, u, v): (Point, Point, Vec2, Vec2), places: &[Point], on: &[f64]) -> Option<(f64, f64)> {
    let (mut uu, mut uv, mut vv, mut ur, mut vr) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (place, t) in places.iter().zip(on) {
        let s = 1.0 - t;
        let (one, two) = (u * (3.0 * s * s * t), -v * (3.0 * s * t * t));
        let rest = *place - CubicBez::new(p, p, q, q).eval(*t);
        uu += one.dot(one);
        uv += one.dot(two);
        vv += two.dot(two);
        ur += one.dot(rest);
        vr += two.dot(rest);
    }
    let det = uu * vv - uv * uv;
    (det.abs() > 1e-12 * uu * vv).then(|| ((ur * vv - vr * uv) / det, (vr * uu - ur * uv) / det))
}
