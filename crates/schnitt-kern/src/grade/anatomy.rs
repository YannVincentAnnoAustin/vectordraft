//! What the parts of an outline are: its darts, its two long sides from top to bottom, the hem below
//! and the edge above. The outline turns from x to y, and the grain is upright.

use kurbo::{ParamCurve, Point, Vec2};

use crate::allowance::darts;
use crate::measure::{Seam, directions, seams, segment_length};
use crate::shape::{Line, STRAIGHT};

/// A side goes on over a corner that turns less than this (radians).
const GOES_ON: f64 = 0.6;
/// Parts of the two legs of a dart that differ by less are equally long (cm).
const LIKE: f64 = 0.05;
/// A step in a side is not longer than this (cm).
pub(super) const STEP: f64 = 1.5;

/// A seam from corner to corner that is no leg of a dart.
#[derive(Clone, Debug)]
pub(super) struct Edge {
    pub from: usize,
    pub to: usize,
    pub segs: Vec<usize>,
    /// The number of the dart between this seam and the next.
    dart: Option<usize>,
}

/// A dart by its points: where its mouth begins, its tip, and where its mouth ends.
#[derive(Clone, Debug)]
pub(super) struct DartPoints {
    pub mouth: [usize; 2],
    pub tip: usize,
    pub legs: [Vec<usize>; 2],
}

/// The seams of an outline by what they are, each list in the order of the outline: over the top from left to
/// right, down the right side, along the hem to the left and up the left side.
#[derive(Clone, Debug, Default)]
pub(super) struct Anatomy {
    pub edges: Vec<Edge>,
    pub darts: Vec<DartPoints>,
    pub top: Vec<usize>,
    pub right: Vec<usize>,
    pub hem: Vec<usize>,
    pub left: Vec<usize>,
    /// Look closer, as a table needs it: a side goes on over a small step, a half garment never closes to a ring,
    /// a shoulder may be steep beside an open dart, and a yoke hangs on by the longest of its edges that fits.
    pub keen: bool,
}

/// The left or the right side of a piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hand {
    Left,
    Right,
}

impl Hand {
    pub const BOTH: [Self; 2] = [Self::Left, Self::Right];

    pub fn other(self) -> Self {
        if self == Self::Left { Self::Right } else { Self::Left }
    }
}

pub(super) fn at(line: &Line, i: usize) -> Point {
    line.nodes.get(i % line.nodes.len().max(1)).map(|n| n.p).unwrap_or_default()
}

/// How long `segs` of `line` are together.
pub(super) fn long(line: &Line, segs: &[usize]) -> f64 {
    segs.iter().map(|s| segment_length(line, *s)).sum()
}

/// The legs of a dart may run on over a bend, as over the waist down to the hem: so many seams beyond the first of
/// each leg still belong to the dart with its tip after seam `corner`, because both are equally long.
fn legs_below(line: &Line, all: &[Seam], corner: usize) -> usize {
    let n = all.len();
    let seam = |i: usize| all.get(i % n);
    let bends = |at: usize| match directions(line, at) {
        (Some(arrive), Some(leave)) => arrive.cross(leave).atan2(arrive.dot(leave)).abs(),
        _ => f64::MAX,
    };
    let goes_on = |k: &usize| {
        let (Some(a), Some(b)) = (seam(corner + n - k), seam(corner + 1 + k)) else { return false };
        (a.length - b.length).abs() < LIKE && bends(a.to) < GOES_ON && bends(b.from) < GOES_ON
    };
    // An edge has to be left on both sides and between them.
    (1..n.saturating_sub(4) / 2 + 1).take_while(goes_on).count()
}

impl Anatomy {
    pub fn of(line: &Line) -> Self {
        Self::found(line, false)
    }

    pub fn found(line: &Line, keen: bool) -> Self {
        let n = line.nodes.len().max(1);
        let all = seams(line);
        let segs = |from: usize, to: usize| (0..if to > from { to - from } else { to + n - from }).map(|k| (from + k) % n).collect::<Vec<_>>();
        let count = all.len();
        let mut leg = vec![false; count];
        let mut found = vec![];
        for d in darts(line) {
            let far = legs_below(line, &all, d.corner);
            let legs = [
                (0..=far).rev().map(|k| (d.corner + count - k) % count).collect::<Vec<_>>(),
                (1..=far + 1).map(|k| (d.corner + k) % count).collect(),
            ];
            let (Some(a), Some(b), Some(tip)) = (all.get(legs[0][0]), all.get(legs[1][far]), all.get(d.corner)) else { continue };
            legs.iter().flatten().for_each(|i| leg[*i] = true);
            let segs = legs.map(|l| l.iter().filter_map(|i| all.get(*i)).flat_map(|s| segs(s.from, s.to)).collect());
            found.push(DartPoints { mouth: [a.from, b.to], tip: tip.to, legs: segs });
        }
        let edges: Vec<Edge> = all
            .iter()
            .zip(&leg)
            .filter(|(_, leg)| !**leg)
            .map(|(s, _)| Edge { from: s.from, to: s.to, segs: segs(s.from, s.to), dart: found.iter().position(|d| d.mouth[0] == s.to) })
            .collect();
        let mut out = Self { edges, darts: found, keen, ..Self::default() };
        out.sort(line);
        out
    }

    /// Find hem, sides and top.
    fn sort(&mut self, line: &Line) {
        let n = self.edges.len();
        if n < 3 {
            return;
        }
        let chord = |i: usize| self.edges.get(i % n).map_or(Vec2::ZERO, |e| at(line, e.to) - at(line, e.from));
        let low = |i: usize| {
            self.edges.get(i).map_or(f64::MIN, |e| at(line, e.from).y.max(at(line, e.to).y) + 0.1 * (at(line, e.from).y + at(line, e.to).y))
        };
        let level = |i: usize| chord(i).x < 0.0 && chord(i).y.abs() < chord(i).x.abs();
        let Some(start) = (0..n).filter(|i| level(*i)).max_by(|a, b| low(*a).total_cmp(&low(*b))) else { return };
        let height = line.nodes.iter().map(|p| p.p.y).fold(f64::MIN, f64::max) - line.nodes.iter().map(|p| p.p.y).fold(f64::MAX, f64::min);
        let near = |i: usize| level(i) && low(start) - low(i) < 0.45 * height;
        let mut hem = vec![start];
        for k in 1..n {
            if !near((start + k) % n) {
                break;
            }
            hem.push((start + k) % n);
        }
        for k in 1..n - hem.len() + 1 {
            if !near((start + n - k) % n) {
                break;
            }
            hem.insert(0, (start + n - k) % n);
        }
        let (first, last) = (hem[0], hem[hem.len() - 1]);
        let steep = |v: Vec2| v.y.abs() > 0.7 * v.x.abs();
        let (mut right, mut left) = (vec![], vec![]);
        for k in 1..=n - hem.len() {
            let i = (first + n - k) % n;
            if k > 1 && self.steps(line, i) && steep(chord(i + n - 1)) && chord(i + n - 1).y > 0.0 {
                right.insert(0, i);
                continue;
            }
            if !(chord(i).y > 0.0 && steep(chord(i))) || (k > 1 && !self.steps(line, i + 1) && self.turn(line, i) > GOES_ON) {
                break;
            }
            right.insert(0, i);
        }
        for k in 1..=n - hem.len() - right.len() {
            let i = (last + k) % n;
            if k > 1 && self.steps(line, i) && steep(chord(i + 1)) && chord(i + 1).y < 0.0 {
                left.push(i);
                continue;
            }
            if !(chord(i).y < 0.0 && steep(chord(i))) || (k > 1 && !self.steps(line, i + n - 1) && self.turn(line, (i + n - 1) % n) > GOES_ON) {
                break;
            }
            left.push(i);
        }
        let from = last + left.len() + 1;
        self.top = (0..n - hem.len() - right.len() - left.len()).map(|k| (from + k) % n).collect();
        (self.right, self.hem, self.left) = (right, hem, left);
    }

    /// Edge `i` is a small step across in a side, as beside a pocket whose dart was turned away.
    fn steps(&self, line: &Line, i: usize) -> bool {
        let edge = |i: usize| self.edges.get(i % self.edges.len().max(1));
        let v = |i: usize| edge(i).map_or(Vec2::ZERO, |e| at(line, e.to) - at(line, e.from));
        let (own, before, after) = (v(i), v(i + self.edges.len() - 1), v(i + 1));
        let turn = before.cross(after).atan2(before.dot(after)).abs();
        self.keen && own.hypot() < STEP && own.y.abs() < own.x.abs() && turn < GOES_ON
    }

    /// How far the outline turns between edge `i` and the next one, with the dart between them closed.
    pub fn turn(&self, line: &Line, i: usize) -> f64 {
        let n = self.edges.len().max(1);
        let (Some(a), Some(b)) = (self.edges.get(i), self.edges.get((i + 1) % n)) else { return 0.0 };
        let (Some(arrive), Some(leave)) = (directions(line, a.to).0, directions(line, b.from).1) else { return 0.0 };
        let open = a.dart.and_then(|d| self.darts.get(d)).map_or(0.0, |d| {
            let (u, v) = (at(line, d.mouth[0]) - at(line, d.tip), at(line, d.mouth[1]) - at(line, d.tip));
            u.cross(v).atan2(u.dot(v))
        });
        let leave = Vec2::from_angle(leave.atan2() - open);
        arrive.cross(leave).atan2(arrive.dot(leave)).abs()
    }

    /// How long the side is from the hem up to each of its corners.
    fn reaches(&self, line: &Line, hand: Hand) -> Vec<f64> {
        let mut up: Vec<usize> = self.side(hand).to_vec();
        if hand == Hand::Right {
            up.reverse();
        }
        let mut sum = 0.0;
        let mut add = |e: &usize| {
            sum += self.edges.get(*e).map_or(0.0, |e| long(line, &e.segs));
            sum
        };
        up.iter().map(&mut add).collect()
    }

    /// Leave only the lowest `count` edges to a side; the others are part of the edge above.
    fn cut_side(&mut self, hand: Hand, count: usize) {
        match hand {
            Hand::Right => {
                let more = self.right.len().saturating_sub(count);
                self.top.extend(self.right.drain(..more));
            }
            Hand::Left => {
                let more = self.left.split_off(count.min(self.left.len()));
                self.top.splice(0..0, more);
            }
        }
    }

    pub fn side(&self, hand: Hand) -> &[usize] {
        match hand {
            Hand::Left => &self.left,
            Hand::Right => &self.right,
        }
    }

    /// All segments of the edges `list`.
    pub fn segs(&self, list: &[usize]) -> Vec<usize> {
        list.iter().filter_map(|i| self.edges.get(*i)).flat_map(|e| e.segs.iter().copied()).collect()
    }

    /// The points at the upper and the lower end of a side.
    pub fn ends(&self, hand: Hand) -> Option<(usize, usize)> {
        let side = self.side(hand);
        let (a, b) = (self.edges.get(*side.first()?)?, self.edges.get(*side.last()?)?);
        Some(match hand {
            Hand::Right => (a.from, b.to),
            Hand::Left => (b.to, a.from),
        })
    }

    /// Hem and both sides are there.
    pub fn whole(&self) -> bool {
        !(self.left.is_empty() || self.right.is_empty() || self.hem.is_empty())
    }

    /// Where the side is at the height `y`; above and below its ends it is as at the end.
    pub fn x_at(&self, line: &Line, hand: Hand, y: f64) -> f64 {
        cross(line, &self.segs(self.side(hand)), y).map_or(0.0, |c| c.x)
    }

    /// The bend between two edges is so small that they look like one line.
    pub fn runs_on(&self, line: &Line, i: usize) -> bool {
        self.turn(line, i) < 0.5
    }
}

/// A dividing seam may run on into the armhole or the neck without much of a corner. There a side ends where
/// the one it is sewn to ends, which is told by their lengths.
pub(super) fn matched(lines: &[Line], parts: &mut [Anatomy], equal: f64) {
    let all: Vec<[Vec<f64>; 2]> = lines.iter().zip(parts.iter()).map(|(l, p)| Hand::BOTH.map(|h| p.reaches(l, h))).collect();
    for (i, part) in parts.iter_mut().enumerate() {
        for (hand, own) in Hand::BOTH.into_iter().zip(&all[i]) {
            let other = |k: usize, h: usize| k != i || (h == 0) != (hand == Hand::Left);
            let lengths = || all.iter().enumerate().flat_map(|(k, o)| o.iter().enumerate().filter(move |(h, _)| other(k, *h)).flat_map(|(_, l)| l));
            let meets = |long: &&f64| lengths().any(|x| (x - **long).abs() < equal);
            if own.len() > 1
                && let Some(count) = own.iter().rposition(|long| meets(&long))
            {
                part.cut_side(hand, count + 1);
            }
        }
    }
}

/// How far the stretch `segs` is off the straight line between its ends at most.
pub(super) fn sag(line: &Line, segs: &[usize]) -> f64 {
    let (Some(a), Some(b)) = (segs.first(), segs.last()) else { return 0.0 };
    let (a, b) = (at(line, *a), at(line, *b + 1));
    let v = b - a;
    let off = |p: Point| if v.hypot() < 1e-6 { p.distance(a) } else { (v.cross(p - a) / v.hypot()).abs() };
    let places = segs.iter().filter_map(|s| line.segment(*s)).flat_map(|c| (1..=8).map(move |k| c.eval(f64::from(k) / 8.0)));
    places.map(off).fold(0.0, f64::max)
}

pub(super) fn is_straight(line: &Line, segs: &[usize]) -> bool {
    sag(line, segs) < STRAIGHT
}

/// Where a side is at some height.
pub(super) struct Crossing {
    pub x: f64,
    /// The segment and the place on it.
    pub seg: usize,
    pub t: f64,
    /// It lies above or below the whole side, and is taken at the end.
    pub end: bool,
}

/// Where the side `segs` crosses the height `y`.
pub(super) fn cross(line: &Line, segs: &[usize], y: f64) -> Option<Crossing> {
    let mut near: Option<(f64, Crossing)> = None;
    for s in segs {
        let c = line.segment(*s)?;
        let down = c.p3.y >= c.p0.y;
        let (top, low) = if down { (0.0, 1.0) } else { (1.0, 0.0) };
        let (high, deep) = (c.p0.y.min(c.p3.y), c.p0.y.max(c.p3.y));
        if (high..=deep).contains(&y) && deep > high {
            let t = if c.p1 == c.p0 && c.p2 == c.p3 {
                (y - c.p0.y) / (c.p3.y - c.p0.y)
            } else {
                let (mut a, mut b) = (top, low);
                for _ in 0..50 {
                    let m = 0.5 * (a + b);
                    if c.eval(m).y <= y { a = m } else { b = m }
                }
                0.5 * (a + b)
            };
            let x = if c.p1 == c.p0 && c.p2 == c.p3 { c.p0.lerp(c.p3, t).x } else { c.eval(t).x };
            return Some(Crossing { x, seg: *s, t, end: false });
        }
        // The end that is nearest: beyond the side, or beside the mouth of a dart.
        let (t, off) = if y < high { (top, high - y) } else { (low, y - deep) };
        if near.as_ref().is_none_or(|(o, _)| off < *o) {
            near = Some((off, Crossing { x: c.eval(t).x, seg: *s, t, end: true }));
        }
    }
    near.map(|(_, c)| c)
}
