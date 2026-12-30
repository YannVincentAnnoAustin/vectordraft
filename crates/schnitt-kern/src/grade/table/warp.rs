//! A line whose corners go somewhere, and the smooth way of what lies between them.

use kurbo::{Point, Vec2};

use super::super::anatomy::at;
use crate::measure::{Seam, bends, directions, is_corner, place_on, seams, segment_length};
use crate::shape::{Line, Node};

/// Lines that bend more than before by this are made round (radians).
const ROUND: f64 = 0.004;

/// Values at places in between which nothing bulges: it rises and falls only where they do.
#[derive(Clone, Debug, Default)]
pub(super) struct Smooth {
    at: Vec<(f64, f64)>,
    slope: Vec<f64>,
}

impl Smooth {
    /// Places nearer to each other than `apart` count once; those named first win.
    pub fn new(all: &[(f64, f64)], apart: f64) -> Self {
        let mut at: Vec<(f64, f64)> = vec![];
        for p in all {
            if at.iter().all(|q| (q.0 - p.0).abs() > apart) {
                at.push(*p);
            }
        }
        at.sort_by(|a, b| a.0.total_cmp(&b.0));
        let rise: Vec<(f64, f64)> =
            at.iter().zip(at.iter().skip(1)).map(|(a, b)| (b.0 - a.0, (b.1 - a.1) / (b.0 - a.0))).collect();
        let slope = (0..at.len()).map(|i| {
            let (before, after) = (i.checked_sub(1).and_then(|k| rise.get(k)), rise.get(i));
            match (before, after) {
                (Some((h, m)), Some((k, n))) if m * n > 0.0 => {
                    let (a, b) = (2.0 * k + h, k + 2.0 * h);
                    (a + b) / (a / m + b / n)
                }
                (Some(_), Some(_)) | (None, None) => 0.0,
                (Some((_, m)), None) | (None, Some((_, m))) => *m,
            }
        });
        let slope = slope.collect();
        Self { at, slope }
    }

    pub fn value(&self, x: f64) -> f64 {
        let next = self.at.iter().position(|(k, _)| *k >= x);
        let (Some(first), Some(last)) = (self.at.first(), self.at.last()) else { return 0.0 };
        let Some(i) = next else { return last.1 };
        let Some(k) = i.checked_sub(1) else { return first.1 };
        let (Some((a, v)), Some((b, w)), Some(m), Some(n)) = (self.at.get(k), self.at.get(i), self.slope.get(k), self.slope.get(i)) else {
            return first.1;
        };
        let h = b - a;
        let t = (x - a) / h;
        let (t2, t3) = (t * t, t * t * t);
        (2.0 * t3 - 3.0 * t2 + 1.0) * v + (t3 - 2.0 * t2 + t) * h * m + (3.0 * t2 - 2.0 * t3) * w + (t3 - t2) * h * n
    }
}

/// How the points between two corners go: by their place, and by how far they are along the seam (cm).
pub(super) type Way<'a> = Box<dyn Fn(Point, f64) -> Vec2 + 'a>;

/// `line` with every corner `i` moved by `to[i]`. What is between two corners goes the `way` of its seam, and is
/// led to where the corners are.
pub(super) fn warped<'a>(line: &Line, to: &[Vec2], way: &dyn Fn(&Seam) -> Way<'a>) -> Line {
    let n = line.nodes.len().max(1);
    let mut out = line.clone();
    // For each point how it moves, and how fast that changes along the line before and behind it.
    let mut turn: Vec<[Vec2; 2]> = vec![[Vec2::ZERO; 2]; line.nodes.len()];
    let mut by: Vec<Vec2> = vec![Vec2::ZERO; line.nodes.len()];
    for s in seams(line) {
        let own = way(&s);
        let goal = |i: usize| to.get(i).copied().unwrap_or_default();
        let ends = [goal(s.from) - own(at(line, s.from), 0.0), goal(s.to) - own(at(line, s.to), s.length)];
        let [a, b] = ends;
        let moves = |along: f64| {
            let p = place_on(line, &s, along);
            own(p, along) + a.lerp(b, along / s.length.max(1e-9))
        };
        let count = if s.to > s.from { s.to - s.from } else { s.to + n - s.from };
        let mut along = 0.0;
        for k in 0..=count {
            let i = (s.from + k) % n;
            let step = 0.02_f64.min(0.25 * s.length);
            let (low, high) = ((along - step).max(0.0), (along + step).min(s.length));
            let speed = (moves(high) - moves(low)) / (high - low).max(1e-9);
            if let Some(t) = turn.get_mut(i) {
                let [before, behind] = t;
                if k > 0 {
                    *before = speed;
                }
                if k < count {
                    *behind = speed;
                }
            }
            if let Some(v) = by.get_mut(i) {
                *v = if k == 0 || k == count { goal(i) } else { moves(along) };
            }
            along += segment_length(line, i);
        }
    }
    for (i, ((o, v), [before, behind])) in out.nodes.iter_mut().zip(&by).zip(&turn).enumerate() {
        let old = *o;
        let to = old.p + *v;
        let (before, behind) = if bends(line, i) { (*before, *behind) } else { (0.5 * (*before + *behind), 0.5 * (*before + *behind)) };
        // A handle lies along the line, so it changes by its length times that speed.
        let handle = |h: Point, speed: Vec2, back: f64| if h == old.p { to } else { to + (h - old.p) + speed * (back * (h - old.p).hypot()) };
        *o = Node { p: to, h_in: handle(old.h_in, before, -1.0), h_out: handle(old.h_out, behind, 1.0), ..old };
    }
    rounded(line, out)
}

/// Where straight lines met almost in line with each other and now bend more, the line gets round there.
fn rounded(old: &Line, mut new: Line) -> Line {
    let n = old.nodes.len().max(1);
    let turn = |l: &Line, i: usize| match directions(l, i) {
        (Some(a), Some(b)) => a.cross(b).atan2(a.dot(b)).abs(),
        _ => 0.0,
    };
    for i in (0..old.nodes.len()).filter(|i| !is_corner(old, *i)) {
        let Some(own) = new.nodes.get(i).copied().filter(|p| p.h_in == p.p && p.h_out == p.p) else { continue };
        if turn(&new, i) < turn(old, i) + ROUND {
            continue;
        }
        let (a, b) = (at(&new, i + n - 1), at(&new, i + 1));
        let way = ((own.p - a).normalize() + (b - own.p).normalize()).normalize();
        if !way.is_finite() {
            continue;
        }
        let share = 1.0 / 3.0;
        if let Some(p) = new.nodes.get_mut(i) {
            p.h_in = own.p - way * (share * own.p.distance(a));
            p.h_out = own.p + way * (share * own.p.distance(b));
        }
    }
    new
}
