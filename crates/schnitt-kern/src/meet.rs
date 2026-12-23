//! Where a curve meets a straight line, and whether a place lies inside an outline.
//!
//! kurbo solves the cubic equation for this by dividing by its leading coefficient. For a curve that
//! is evenly shaped, with its handles at a third of its length, that coefficient is all but zero, and
//! the places come out millimetres beside the curve or not at all. Such curves are the most common
//! ones in a pattern. Here the curve is divided where it turns back, and each part is searched.

use kurbo::common::{solve_itp, solve_quadratic};
use kurbo::{BezPath, CubicBez, Line, ParamCurve, Point};

/// A place where a curve and a straight line meet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    /// Where on the line, from 0 to 1.
    pub on_line: f64,
    /// Where on the curve, from 0 to 1.
    pub on_curve: f64,
}

/// One coordinate of a cubic curve, by its four control values.
#[derive(Clone, Copy)]
struct Along([f64; 4]);

impl Along {
    fn at(&self, t: f64) -> f64 {
        let [a, b, c, d] = self.0;
        // The ends exactly, so that two segments that share a point agree about it.
        if t <= 0.0 {
            return a;
        }
        if t >= 1.0 {
            return d;
        }
        let u = 1.0 - t;
        u * u * u * a + 3.0 * u * t * (u * b + t * c) + t * t * t * d
    }

    /// The places from 0 to 1 between which it only rises or only falls.
    fn turns(&self) -> Vec<f64> {
        let [a, b, c, d] = self.0;
        let (p, q, r) = (b - a, c - b, d - c);
        let mut out = vec![0.0];
        let mut between: Vec<f64> = solve_quadratic(p, 2.0 * (q - p), p - 2.0 * q + r).into_iter().filter(|t| *t > 0.0 && *t < 1.0).collect();
        between.sort_by(f64::total_cmp);
        out.append(&mut between);
        out.push(1.0);
        out
    }

    /// Where it is 0 between `from` and `to`, where it has the values `at_from` and `at_to` of
    /// opposite sign.
    fn zero(&self, (from, at_from): (f64, f64), (to, at_to): (f64, f64)) -> f64 {
        let sign = if at_from < 0.0 { 1.0 } else { -1.0 };
        solve_itp(|t| sign * self.at(t), from, to, 1e-14, 1, 0.2 / (to - from), sign * at_from, sign * at_to)
    }
}

/// Where `curve` meets `line`, in the order of the curve.
pub fn hits(curve: &CubicBez, line: Line) -> Vec<Hit> {
    let v = line.p1 - line.p0;
    let len2 = v.hypot2();
    if len2 <= 0.0 || !len2.is_finite() {
        return vec![];
    }
    let beside = Along([curve.p0, curve.p1, curve.p2, curve.p3].map(|p| v.cross(p - line.p0)));
    if beside.0.iter().all(|d| *d > 0.0) || beside.0.iter().all(|d| *d < 0.0) {
        return vec![];
    }
    let mut at: Vec<f64> = vec![];
    let turns: Vec<(f64, f64)> = beside.turns().into_iter().map(|t| (t, beside.at(t))).collect();
    // Lying on the line it meets it nowhere in particular.
    if turns.iter().all(|(_, d)| *d == 0.0) {
        return vec![];
    }
    for pair in turns.windows(2) {
        let &[a, b] = pair else { continue };
        if a.1 == 0.0 {
            at.push(a.0);
        } else if a.1 * b.1 < 0.0 {
            at.push(beside.zero(a, b));
        }
    }
    if turns.last().is_some_and(|(_, d)| *d == 0.0) {
        at.push(1.0);
    }
    at.dedup();
    let hit = |t: f64| Hit { on_line: (curve.eval(t) - line.p0).dot(v) / len2, on_curve: t };
    at.into_iter().map(hit).filter(|h| (0.0..=1.0).contains(&h.on_line)).collect()
}

/// How often `path` runs around `p`; 0 is outside.
pub fn winding(path: &BezPath, p: Point) -> i32 {
    path.segments().map(|s| passes(&s.to_cubic(), p)).sum()
}

/// Is `p` inside the closed line `path`?
pub fn inside(path: &BezPath, p: Point) -> bool {
    winding(path, p) != 0
}

/// How often `c` passes the ray from `p` to the left: up counts 1, down counts -1.
fn passes(c: &CubicBez, p: Point) -> i32 {
    let (xs, ys) = ([c.p0.x, c.p1.x, c.p2.x, c.p3.x], [c.p0.y, c.p1.y, c.p2.y, c.p3.y]);
    if xs.iter().all(|x| *x > p.x) || ys.iter().all(|y| *y > p.y) || ys.iter().all(|y| *y < p.y) {
        return 0;
    }
    let (across, down) = (Along(xs), Along(ys.map(|y| y - p.y)));
    let turns: Vec<(f64, f64)> = down.turns().into_iter().map(|t| (t, down.at(t))).collect();
    let mut sum = 0;
    for pair in turns.windows(2) {
        let &[a, b] = pair else { continue };
        // Each part has its start but not its end, so that no point counts twice.
        let way = match (a.1 <= 0.0, b.1 <= 0.0) {
            (true, false) => -1,
            (false, true) => 1,
            _ => continue,
        };
        let t = if a.1 == 0.0 {
            a.0
        } else if b.1 == 0.0 {
            b.0
        } else {
            down.zero(a, b)
        };
        if across.at(t) <= p.x {
            sum += way;
        }
    }
    sum
}
