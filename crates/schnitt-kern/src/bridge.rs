//! An outline put together again from parts that moved apart: where a dart was closed the edge runs on
//! evenly, where the piece was opened one even line leads over the gap, and what has to stay as long as it
//! was does.

use kurbo::{Affine, Point, Vec2};

use crate::lay_on::run::{arrives, close, curve, cut, end, leaves, long, pulled, pulled_at_start, start, straight};
use crate::measure::{seam_line, seams};
use crate::shape::{Line, SAME};

/// A part shorter than this is only a point (cm).
const DOT: f64 = 1e-6;

/// How a stretch of the edge goes on to the next one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Join {
    /// As it is: a corner, or a seam that runs on.
    On,
    /// In one even line, over a gap as well.
    Even,
    /// In one even line that stays as long as both parts were together.
    Kept,
}

/// A stretch of the edge where it lies now.
#[derive(Clone, Debug)]
pub struct Bit {
    pub line: Line,
    pub join: Join,
}

impl Bit {
    pub fn new(line: Line, join: Join) -> Self {
        Self { line, join }
    }
}

/// `parts`, one after the other, as one even line. It leaves each of them no farther than `reach` before a
/// gap, and a longer one in its middle. Of a part that is only a point the direction is free. A fan of many
/// parts gives one sweep through their middles.
pub fn bridged(parts: &[Line], reach: f64) -> Line {
    if let [a, b, c] = parts
        && long(b) < reach
    {
        return bridged(&[a.clone(), c.clone()], reach);
    }
    let last = parts.len().saturating_sub(1);
    let mut kept: Vec<Line> = vec![];
    for (i, l) in parts.iter().enumerate() {
        let whole = long(l);
        let ends = if i == 0 || i == last { whole } else { 0.5 * whole };
        let r = reach.min(ends);
        let from = if i == 0 { 0.0 } else { r };
        let to = if i == last { whole } else { whole - r };
        kept.push(crate::lay_on::run::part(l, from.min(to), to).unwrap_or_else(|| l.clone()));
    }
    // The direction at the end of what was kept, or that of the part there when only a point was.
    let fan = parts.len() > 3;
    let way = |i: usize, out: bool| {
        let (l, k) = (parts.get(i)?, kept.get(i)?);
        let ends = i == 0 || i == last;
        if fan && !ends && long(k) < DOT {
            return Some((start(kept.get(i + 1)?) - end(kept.get(i - 1)?)).normalize());
        }
        if ends && fan && long(k) < DOT {
            return None;
        }
        if long(l) < DOT {
            return None;
        }
        if long(k) > DOT {
            return Some(if out { arrives(k) } else { leaves(k) });
        }
        let cm = crate::lay_on::run::far_along(l, start(k));
        let [a, b] = cut(l, cm)?;
        Some(if long(&b) > DOT { leaves(&b) } else { arrives(&a) })
    };
    let mut lines: Vec<Line> = vec![];
    for i in 0..kept.len() {
        let Some(k) = kept.get(i) else { continue };
        if long(k) > DOT {
            lines.push(k.clone());
        }
        let Some(next) = kept.get(i + 1) else { continue };
        lines.push(over(end(k), way(i, true), start(next), way(i + 1, false)));
    }
    crate::lay_on::run::chain(&lines.iter().filter(|l| long(l) > DOT).collect::<Vec<_>>())
}

/// A line from `a` to `b` in the directions that are given; a free one mirrors the other.
fn over(a: Point, out: Option<Vec2>, b: Point, into: Option<Vec2>) -> Line {
    let chord = b - a;
    if chord.hypot() < SAME {
        return straight(a, b);
    }
    let c = chord.normalize();
    let mirrored = |v: Vec2| c * (2.0 * v.dot(c)) - v;
    let (out, into) = match (out, into) {
        (Some(u), Some(v)) => (u, v),
        (Some(u), None) => (u, mirrored(u)),
        (None, Some(v)) => (mirrored(v), v),
        _ => (c, c),
    };
    let flat = |v: Vec2| v.cross(c).abs() < 1e-7 && v.dot(c) > 0.0;
    if flat(out) && flat(into) { straight(a, b) } else { curve(a, out, b, into) }
}

/// `line` with its end moved along itself until it is `want` long.
pub fn stretched(line: &Line, want: f64) -> Line {
    let mut by = 0.0;
    let mut made = line.clone();
    for _ in 0..30 {
        let off = want - long(&made);
        if off.abs() < 1e-10 {
            break;
        }
        by += off;
        made = pulled(line, arrives(line) * by);
    }
    if (long(&made) - want).abs() < 1e-6 { made } else { line.clone() }
}

/// `line` with its start and its end moved; what lies between moves by its share of both.
fn pulled_apart(line: &Line, first: Vec2, last: Vec2) -> Line {
    let v = end(line) - start(line);
    if v.hypot() < SAME {
        return line.clone();
    }
    let g = v / v.hypot2();
    let by = last - first;
    let shear = Affine::new([1.0 + by.x * g.x, by.y * g.x, by.x * g.y, 1.0 + by.y * g.y, 0.0, 0.0]);
    let a = start(line).to_vec2();
    line.turned(Affine::translate(a + first) * shear * Affine::translate(-a))
}

/// `line` with both of its ends moved along itself by the same amount until it is `want` long.
pub fn stretched_evenly(line: &Line, want: f64) -> Line {
    let mut by = 0.0;
    let mut made = line.clone();
    for _ in 0..40 {
        let off = want - long(&made);
        if off.abs() < 1e-10 {
            break;
        }
        by += 0.5 * off;
        made = pulled_apart(line, leaves(line) * -by, arrives(line) * by);
    }
    if (long(&made) - want).abs() < 1e-6 { made } else { line.clone() }
}

/// The closed line through all `bits`. Evened stretches reach no farther than from corner to corner, nor
/// farther than `reach` from where the parts meet. Where one has to stay as long as it was, its end moves.
pub fn outline(bits: &[Bit], reach: f64) -> Line {
    let mut all: Vec<Bit> = vec![];
    for b in bits {
        let parts: Vec<Line> = seams(&b.line).iter().map(|s| seam_line(&b.line, s)).collect();
        if parts.is_empty() {
            all.push(b.clone());
            continue;
        }
        let last = parts.len() - 1;
        all.extend(parts.into_iter().enumerate().map(|(i, l)| Bit::new(l, if i == last { b.join } else { Join::On })));
    }
    // From behind a place where nothing is evened.
    let Some(first) = all.iter().position(|b| b.join == Join::On) else { return close(&all.iter().map(|b| &b.line).collect::<Vec<_>>()) };
    let count = all.len();
    all.rotate_left((first + 1) % count);
    let mut made: Vec<Line> = vec![];
    let mut group: Vec<Bit> = vec![];
    let mut shift = Vec2::ZERO;
    for b in all {
        let ends = b.join == Join::On;
        group.push(b);
        if !ends {
            continue;
        }
        let parts: Vec<Line> = group.iter().map(|b| b.line.clone()).collect();
        let keep = group.iter().any(|b| b.join == Join::Kept);
        let mut line = if parts.len() > 1 { bridged(&parts, reach) } else { parts.first().cloned().unwrap_or_default() };
        if shift.hypot() > 0.0 {
            line = pulled_at_start(&line, shift);
        }
        let was = end(&line);
        if keep {
            line = stretched(&line, parts.iter().map(long).sum());
        }
        shift = end(&line) - was;
        made.push(line);
        group.clear();
    }
    if let Some(first) = made.first_mut().filter(|_| shift.hypot() > 0.0) {
        *first = pulled_at_start(first, shift);
    }
    close(&made.iter().collect::<Vec<_>>())
}

/// The turn about `pivot` that moves `at` straight across by `by`, along `way`. None when that is too far.
pub fn wedge(at: Point, pivot: Point, way: Vec2, by: f64) -> Option<Affine> {
    let arm = at - pivot;
    let half = 0.5 * by / arm.hypot().max(SAME);
    (half.abs() < 0.7).then(|| Affine::rotate_about(2.0 * half.asin() * arm.cross(way).signum(), pivot))
}
