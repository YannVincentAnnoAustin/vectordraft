//! One curve through two lines that follow each other. It keeps both outer ends and the directions there
//! and passes as near to both lines as an even curve can: how far it is off them and how unevenly it bends
//! are weighed against each other. Near the place where the lines meet, or miss each other, they count less.

use kurbo::{CubicBez, ParamCurve, ParamCurveDeriv, Point, Vec2};

use super::{Run, outer_directions, through};
use crate::shape::Line;

/// How many places of each line the curve is held to.
const PLACES: u32 = 60;
/// Into how many pieces a curve is divided to measure it.
const PIECES: u32 = 24;
/// One curve will do when two with a point between them come nearer to the lines only by this (cm).
const ENOUGH: f64 = 0.03;
/// Bends less than this turn no way (as a share of a full arc over the length).
const EVEN: f64 = 0.15;

/// The curve from the start of `a` to the end of `b`, which begins near where `a` ends.
pub(super) fn along(a: &Line, b: &Line, gap: f64, roundness: f64) -> Line {
    let Some((u, v)) = outer_directions(a, b) else { return a.clone() };
    let share = (roundness / 100.0).clamp(0.0, 1.0);
    let work = Work::new(a, b, gap, share, (u, v));
    let mut even = 10f64.powf(-4.0 + 1.8 * share);
    let allowed = turns(a) + turns(b) + usize::from(ways(a).1 * ways(b).0 < 0);
    let mut best = work.solved(even);
    // A wave that neither line had is worse than being a little farther off.
    for _ in 0..8 {
        if waves(&best, work.length) <= allowed {
            break;
        }
        even *= 1.8;
        best = work.solved(even);
    }
    through(&best, |_| true)
}

/// Places the curve should pass, each with how much it counts.
struct Work {
    places: Vec<(Point, f64)>,
    ends: (Point, Point),
    directions: (Vec2, Vec2),
    /// The point between two curves to begin with, and the direction there.
    middle: (Point, Vec2),
    length: f64,
}

impl Work {
    fn new(a: &Line, b: &Line, gap: f64, share: f64, directions: (Vec2, Vec2)) -> Self {
        let runs = [Run::of(a, 48), Run::of(b, 48)];
        let (la, lb) = (runs[0].length(), runs[1].length());
        let mut places = vec![];
        // The part of each line beside the place where they meet that counts less.
        let soft = 0.12 + 0.4 * share;
        for (run, inner_last, own) in [(&runs[0], true, la), (&runs[1], false, lb)] {
            for k in 0..=PLACES {
                let t = f64::from(k) / f64::from(PLACES);
                let from_inner = if inner_last { 1.0 - t } else { t };
                let w = (from_inner / soft).clamp(0.0, 1.0);
                places.push((run.at(t), (w * w * (3.0 - 2.0 * w)).max(0.02) * own));
            }
        }
        let sum: f64 = places.iter().map(|p| p.1).sum();
        places.iter_mut().for_each(|p| p.1 = (p.1 / sum).sqrt());
        // Halfway along both.
        let half = 0.5 * (la + lb);
        let at = |far: f64| if far <= la { runs[0].at(far / la) } else { runs[1].at((far - la) / lb) };
        let (before, after) = (at(half - 0.15 * (la + lb)), at(half + 0.15 * (la + lb)));
        let smooth = before.midpoint(after).lerp(at(half), 0.7);
        let middle = (smooth, (after - before).normalize());
        Self { places, ends: (runs[0].at(0.0), runs[1].at(1.0)), directions, middle, length: la + lb + gap }
    }

    fn curves(&self, p: &[f64]) -> Vec<CubicBez> {
        let (s, e) = self.ends;
        let (u, v) = self.directions;
        let l = |i: usize| self.length * p.get(i).copied().unwrap_or(0.0).clamp(-5.0, 1.0).exp();
        let (out, back) = (s + u * l(0), e - v * l(1));
        let &[_, _, x, y, way, ..] = p else { return vec![CubicBez::new(s, out, back, e)] };
        let (m, w) = (Point::new(x, y), Vec2::from_angle(way));
        vec![CubicBez::new(s, out, m - w * l(5), m), CubicBez::new(m, m + w * l(6), back, e)]
    }

    /// How far each place is off the curve, and how unevenly it bends, weighed by `even`.
    fn off(&self, p: &[f64], even: f64) -> Vec<f64> {
        let curves = self.curves(p);
        let points: Vec<Point> = flat(&curves);
        let mut out: Vec<f64> = self.places.iter().map(|(q, w)| w * beside(&points, *q)).collect();
        let bends = bends(&curves);
        for (a, b) in bends.iter().zip(bends.iter().skip(1)) {
            let far = (b.0 - a.0).max(self.length * 0.5 / f64::from(PIECES) / curves.len() as f64);
            out.push(even * self.length.powf(2.5) * (b.1 - a.1) / far.sqrt());
        }
        out
    }

    /// The best curve: one, or two with a point between them where that is much nearer to the lines.
    fn solved(&self, even: f64) -> Vec<CubicBez> {
        let third = (1.0f64 / 3.0).ln();
        let one = self.least(vec![third, third], even);
        let (m, w) = self.middle;
        let sixth = (1.0f64 / 6.0).ln();
        let two = self.least(vec![sixth, sixth, m.x, m.y, w.angle(), sixth, sixth], even);
        let sum = |p: &[f64]| self.off(p, even).iter().map(|r| r * r).sum::<f64>().sqrt();
        if sum(&one) <= sum(&two) + ENOUGH { self.curves(&one) } else { self.curves(&two) }
    }

    /// The values with the least sum of squares, from `p` on (Levenberg's way).
    fn least(&self, mut p: Vec<f64>, even: f64) -> Vec<f64> {
        let cost = |r: &[f64]| r.iter().map(|v| v * v).sum::<f64>();
        let mut now = self.off(&p, even);
        let mut damp = 1e-3;
        for _ in 0..60 {
            let n = p.len();
            let columns: Vec<Vec<f64>> = (0..n)
                .map(|i| {
                    let step = 1e-6 * if i == 2 || i == 3 { self.length } else { 1.0 };
                    let mut q = p.clone();
                    q.iter_mut().skip(i).take(1).for_each(|v| *v += step);
                    self.off(&q, even).iter().zip(&now).map(|(a, b)| (a - b) / step).collect()
                })
                .collect();
            let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
            let normal: Vec<Vec<f64>> = columns.iter().map(|a| columns.iter().map(|b| dot(a, b)).collect()).collect();
            let right: Vec<f64> = columns.iter().map(|a| -dot(a, &now)).collect();
            let mut gained = 0.0;
            for _ in 0..12 {
                let mut m = normal.clone();
                m.iter_mut().enumerate().for_each(|(i, row)| row.iter_mut().skip(i).take(1).for_each(|v| *v += damp * *v + 1e-12));
                let Some(by) = solve(m, right.clone()) else { break };
                let q: Vec<f64> = p.iter().zip(&by).map(|(a, b)| a + b).collect();
                let next = self.off(&q, even);
                if cost(&next) < cost(&now) {
                    gained = cost(&now) - cost(&next);
                    (p, now, damp) = (q, next, damp * 0.3);
                    break;
                }
                damp = (damp * 4.0).min(1e9);
            }
            if gained <= 1e-10 * cost(&now) {
                break;
            }
        }
        p
    }
}

/// The curves as a row of points.
fn flat(curves: &[CubicBez]) -> Vec<Point> {
    let first = curves.first().map(|c| c.p0);
    first.into_iter().chain(curves.iter().flat_map(|c| (1..=PIECES).map(move |k| c.eval(f64::from(k) / f64::from(PIECES))))).collect()
}

/// How far `q` is beside the row of points, negative on one side.
fn beside(points: &[Point], q: Point) -> f64 {
    let mut best = f64::INFINITY;
    for (a, b) in points.iter().zip(points.iter().skip(1)) {
        let v = *b - *a;
        let t = if v.hypot2() > 0.0 { ((q - *a).dot(v) / v.hypot2()).clamp(0.0, 1.0) } else { 0.0 };
        let far = q.distance(a.lerp(*b, t));
        if far < best.abs() {
            best = if v.cross(q - *a) < 0.0 { -far } else { far };
        }
    }
    best
}

/// How far along the curves are, and how much they bend there (1/cm, with its sign).
fn bends(curves: &[CubicBez]) -> Vec<(f64, f64)> {
    let mut far = 0.0;
    let mut out = vec![];
    for c in curves {
        let (d, dd) = (c.deriv(), c.deriv().deriv());
        let mut last = c.p0;
        for k in 0..=PIECES {
            let t = f64::from(k) / f64::from(PIECES);
            let p = c.eval(t);
            far += last.distance(p);
            last = p;
            let (v, w) = (d.eval(t).to_vec2(), dd.eval(t).to_vec2());
            out.push((far, v.cross(w) / v.hypot().max(1e-9).powi(3)));
        }
    }
    out
}

/// How often the curves change the way they bend.
fn waves(curves: &[CubicBez], length: f64) -> usize {
    signs(curves, length).windows(2).filter(|w| w[0] != w[1]).count()
}

/// The ways the curves bend, one after the other; what is all but straight counts for none.
fn signs(curves: &[CubicBez], length: f64) -> Vec<i32> {
    let mut out: Vec<i32> =
        bends(curves).into_iter().map(|b| b.1 * length).filter(|b| b.abs() > EVEN).map(|b| if b > 0.0 { 1 } else { -1 }).collect();
    out.dedup();
    out
}

fn turns(line: &Line) -> usize {
    ways_of(line).len().saturating_sub(1)
}

/// The way `line` bends first and last; 0 for a straight one.
fn ways(line: &Line) -> (i32, i32) {
    let all = ways_of(line);
    (all.first().copied().unwrap_or(0), all.last().copied().unwrap_or(0))
}

fn ways_of(line: &Line) -> Vec<i32> {
    let curves: Vec<CubicBez> = line.iter_segments().collect();
    signs(&curves, crate::measure::length(line))
}

/// Solve a small set of linear equations.
fn solve(mut m: Vec<Vec<f64>>, mut r: Vec<f64>) -> Option<Vec<f64>> {
    let n = r.len();
    for i in 0..n {
        let pivot = (i..n).max_by(|a, b| at(&m, *a, i).abs().total_cmp(&at(&m, *b, i).abs()))?;
        m.swap(i, pivot);
        r.swap(i, pivot);
        let d = at(&m, i, i);
        if d.abs() < 1e-300 || !d.is_finite() {
            return None;
        }
        let (row, value) = (m.get(i)?.clone(), *r.get(i)?);
        for k in i + 1..n {
            let f = at(&m, k, i) / d;
            m.get_mut(k)?.iter_mut().zip(&row).for_each(|(a, b)| *a -= f * b);
            *r.get_mut(k)? -= f * value;
        }
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        let sum: f64 = m.get(i)?.iter().zip(&x).skip(i + 1).map(|(a, b)| a * b).sum();
        *x.get_mut(i)? = (r.get(i)? - sum) / at(&m, i, i);
    }
    x.iter().all(|v| v.is_finite()).then_some(x)
}

fn at(m: &[Vec<f64>], i: usize, k: usize) -> f64 {
    m.get(i).and_then(|r| r.get(k)).copied().unwrap_or(0.0)
}
