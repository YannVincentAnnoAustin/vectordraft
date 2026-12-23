//! The edge of one seam's allowance: the seam line moved outwards by its width.
//!
//! Everything here works on an outline that turns from x to y, so that outside is to the right of
//! the direction `(x, y)` in the sense of `(y, -x)`.

use kurbo::common::solve_quadratic;
use kurbo::{
    Affine, CubicBez, CurveFitSample, Line as Straight, ParamCurve, ParamCurveArclen, ParamCurveDeriv, ParamCurveFit, Point, QuadBez, Rect, Vec2,
    fit_to_cubic,
};
use std::ops::Range;

use super::Width;
use super::contour::crossings;

/// How near the fitted curve stays to the true one (cm). Well below what is promised, because the
/// fit measures itself at some places only.
const FIT: f64 = 0.002;
/// Ends of neighbouring stretches nearer than this are one point (cm).
pub(super) const WELD: f64 = 1e-9;
/// A gap this small between two stretches of a smooth seam is closed by moving a point (cm).
const SMALL_GAP: f64 = 1e-4;
/// A curve bent less than this is a straight line (cm).
const FLAT: f64 = 1e-9;
/// Where a curve is looked at for places tighter than the width, besides an even spread.
const NEAR_ENDS: [f64; 5] = [1e-4, 1e-3, 3e-3, 6e-3, 1e-2];
const LOOKS: usize = 48;
/// The most even parts a curve is fitted in before it is halved instead, and how often that is done.
const MOST_PARTS: usize = 6;
const DEEPEST: usize = 8;
/// The direction at the very end of a curve whose handle is on its point is taken this far inside.
const INSIDE: f64 = 1e-5;

/// A stretch of a line, which remembers the curve it is a part of: parts that belong together can
/// be put together again without a trace.
#[derive(Clone, Copy, Debug)]
pub(super) struct Seg {
    pub c: CubicBez,
    whole: CubicBez,
    from: f64,
    to: f64,
}

impl Seg {
    pub fn new(c: CubicBez) -> Self {
        Self { c, whole: c, from: 0.0, to: 1.0 }
    }

    pub fn line(a: Point, b: Point) -> Self {
        Self::new(CubicBez::new(a, a, b, b))
    }

    pub fn is_line(&self) -> bool {
        self.c.p1 == self.c.p0 && self.c.p2 == self.c.p3
    }

    pub fn start(&self) -> Point {
        self.c.p0
    }

    pub fn end(&self) -> Point {
        self.c.p3
    }

    /// The point at `u`, 0 to 1. On a straight stretch `u` is the part of its length.
    pub fn at(&self, u: f64) -> Point {
        if self.is_line() { self.c.p0.lerp(self.c.p3, u) } else { self.c.eval(u) }
    }

    pub fn part(&self, a: f64, b: f64) -> Self {
        if a <= 0.0 && b >= 1.0 {
            return *self;
        }
        let at = |u: f64| self.from + (self.to - self.from) * u;
        let (from, to) = (if a <= 0.0 { self.from } else { at(a) }, if b >= 1.0 { self.to } else { at(b) });
        let c = if self.is_line() {
            let (p, q) = (self.at(a.max(0.0)), if b >= 1.0 { self.c.p3 } else { self.at(b) });
            CubicBez::new(p, p, q, q)
        } else {
            self.whole.subsegment(from..to)
        };
        Self { c, whole: self.whole, from, to }
    }

    pub fn reversed(&self) -> Self {
        let back = |c: CubicBez| CubicBez::new(c.p3, c.p2, c.p1, c.p0);
        Self { c: back(self.c), whole: back(self.whole), from: 1.0 - self.to, to: 1.0 - self.from }
    }

    pub fn turned(&self, by: Affine) -> Self {
        Self { c: turned(self.c, by), whole: turned(self.whole, by), ..*self }
    }

    /// This stretch and the next as one, when they are parts of the same curve or one straight line.
    pub fn joined(&self, next: &Self) -> Option<Self> {
        if self.is_line() && next.is_line() {
            let v = next.end() - self.start();
            let middle = self.end() - self.start();
            let len = v.hypot();
            let straight = len > WELD && (middle.cross(v) / len).abs() < 1e-8 && middle.dot(v) > 0.0 && middle.dot(v) < v.hypot2();
            return straight.then(|| Self::line(self.start(), next.end()));
        }
        let (a, b) = (self.whole, next.whole);
        let same = [(a.p0, b.p0), (a.p1, b.p1), (a.p2, b.p2), (a.p3, b.p3)].iter().all(|(p, q)| p.distance(*q) < 1e-9);
        if !same || (self.to - next.from).abs() > 1e-9 || self.is_line() || next.is_line() {
            return None;
        }
        let c = if self.from <= 0.0 && next.to >= 1.0 { a } else { a.subsegment(self.from..next.to) };
        Some(Self { c, whole: a, from: self.from, to: next.to })
    }

    /// Move the start to `p`, which is almost there.
    pub fn start_moved(&self, p: Point) -> Self {
        let by = p - self.c.p0;
        Self::new(CubicBez { p0: p, p1: self.c.p1 + by, ..self.c })
    }

    pub fn end_moved(&self, p: Point) -> Self {
        let by = p - self.c.p3;
        Self::new(CubicBez { p3: p, p2: self.c.p2 + by, ..self.c })
    }

    pub fn start_dir(&self) -> Vec2 {
        toward(self.c.p0, [self.c.p1, self.c.p2, self.c.p3])
    }

    pub fn end_dir(&self) -> Vec2 {
        -toward(self.c.p3, [self.c.p2, self.c.p1, self.c.p0])
    }

    pub fn bounds(&self) -> Rect {
        let c = &self.c;
        Rect::from_points(c.p0, c.p1).union_pt(c.p2).union_pt(c.p3)
    }

    /// Where the stretch meets the endless line through `o` along `d` (a direction of length 1):
    /// `u` on the stretch and the distance from `o`.
    pub fn on_line(&self, o: Point, d: Vec2) -> Vec<(f64, f64)> {
        let off = |p: Point| (p - o).cross(d);
        let (a, b) = (off(self.c.p0), off(self.c.p3));
        let mut out: Vec<f64> = vec![];
        if self.is_line() {
            if a.abs() < WELD {
                out.push(0.0);
            }
            if b.abs() < WELD {
                out.push(1.0);
            }
            if out.is_empty() && a * b < 0.0 {
                out.push(a / (a - b));
            }
        } else {
            let (h, k) = (off(self.c.p1), off(self.c.p2));
            out = zeros([a, h, k, b]);
            // The ends themselves, however the zeros are rounded.
            if a.abs() < WELD && out.iter().all(|u| *u > 1e-6) {
                out.push(0.0);
            }
            if b.abs() < WELD && out.iter().all(|u| *u < 1.0 - 1e-6) {
                out.push(1.0);
            }
        }
        out.sort_by(f64::total_cmp);
        out.into_iter().map(|u| (u, (self.at(u) - o).dot(d))).collect()
    }
}

fn turned(c: CubicBez, by: Affine) -> CubicBez {
    let (p0, p3) = (by * c.p0, by * c.p3);
    CubicBez::new(p0, if c.p1 == c.p0 { p0 } else { by * c.p1 }, if c.p2 == c.p3 { p3 } else { by * c.p2 }, p3)
}

fn toward(from: Point, to: [Point; 3]) -> Vec2 {
    to.into_iter().map(|q| q - from).find(|v| v.hypot() > 1e-9).map_or(Vec2::ZERO, Vec2::normalize)
}

pub(super) fn reversed(segs: &[Seg]) -> Vec<Seg> {
    segs.iter().rev().map(Seg::reversed).collect()
}

pub(super) fn all_turned(segs: &[Seg], by: Affine) -> Vec<Seg> {
    segs.iter().map(|s| s.turned(by)).collect()
}

/// Where the cubic with these Bézier values changes its sign between 0 and 1: between its turning
/// points it only rises or falls, and there the zero is closed in from both sides. Slower than a
/// formula, but it never misses one.
fn zeros(v: [f64; 4]) -> Vec<f64> {
    let [a, b, c, d] = v;
    let (p, q, r) = (b - a, c - b, d - c);
    let mut at = vec![0.0];
    at.extend(solve_quadratic(p, 2.0 * (q - p), r - 2.0 * q + p).into_iter().filter(|t| *t > 0.0 && *t < 1.0));
    at.sort_by(f64::total_cmp);
    at.push(1.0);
    let value = |t: f64| {
        let u = 1.0 - t;
        u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d
    };
    let mut out = vec![];
    for w in at.windows(2) {
        let &[mut low, mut high] = w else { continue };
        let rising = value(low) < 0.0;
        if rising == (value(high) < 0.0) {
            continue;
        }
        for _ in 0..52 {
            let m = 0.5 * (low + high);
            if (value(m) < 0.0) == rising { low = m } else { high = m }
        }
        out.push(0.5 * (low + high));
    }
    out
}

/// Outside, for a line that runs along `dir`.
pub(super) fn outwards(dir: Vec2) -> Vec2 {
    Vec2::new(dir.y, -dir.x)
}

/// A curve moved outwards by a width that changes evenly along its length.
struct Moved {
    c: CubicBez,
    d: QuadBez,
    dd: Straight,
    width: f64,
    /// How much the width grows per centimetre.
    slope: f64,
}

impl Moved {
    fn new(c: CubicBez, width: f64, slope: f64) -> Self {
        let d = c.deriv();
        Self { c, d, dd: d.deriv(), width, slope }
    }

    fn dir(&self, t: f64) -> Vec2 {
        let ends = Seg::new(self.c);
        if t <= 0.0 {
            return ends.start_dir();
        }
        if t >= 1.0 {
            return ends.end_dir();
        }
        let v = self.d.eval(t).to_vec2();
        if v.hypot() > 1e-9 { v.normalize() } else { toward(self.c.eval(t), [self.c.p3, self.c.p2, self.c.p1]) }
    }

    fn width_at(&self, t: f64) -> f64 {
        if self.slope == 0.0 { self.width } else { self.width + self.slope * self.c.subsegment(0.0..t).arclen(1e-7) }
    }

    fn point(&self, t: f64) -> Point {
        self.c.eval(t) + self.width_at(t) * outwards(self.dir(t))
    }

    /// The radius of curvature towards outside, when the curve is hollow there.
    fn hollow_radius(&self, t: f64) -> f64 {
        let (speed, turn) = self.speeds(t);
        if turn < 0.0 { -speed / turn } else { f64::INFINITY }
    }

    /// How fast the curve runs at `t` and how fast it turns.
    fn speeds(&self, t: f64) -> (f64, f64) {
        let t = t.clamp(INSIDE, 1.0 - INSIDE);
        let (v, a) = (self.d.eval(t).to_vec2(), self.dd.eval(t).to_vec2());
        (v.hypot(), v.cross(a) / v.hypot2().max(1e-300))
    }

    /// How fast the moved curve runs along the direction of the curve: negative where the curve is
    /// tighter than the width, and the moved curve runs backwards.
    fn forward(&self, t: f64) -> f64 {
        let (speed, turn) = self.speeds(t);
        speed + self.width_at(t) * turn
    }

    /// The stretches where the moved curve runs forwards.
    fn valid(&self) -> Vec<Range<f64>> {
        let even = (0..=LOOKS).map(|k| k as f64 / LOOKS as f64);
        let mut ts: Vec<f64> = even.chain(NEAR_ENDS).chain(NEAR_ENDS.map(|t| 1.0 - t)).collect();
        ts.sort_by(f64::total_cmp);
        let mut out = vec![];
        let mut open = (self.forward(0.0) > 0.0).then_some(0.0);
        for w in ts.windows(2) {
            let &[a, b] = w else { continue };
            let (fa, fb) = (self.forward(a) > 0.0, self.forward(b) > 0.0);
            if fa == fb {
                continue;
            }
            let t = self.change(a, b, fa);
            match open.take() {
                Some(start) => out.push(start..t),
                None => open = Some(t),
            }
        }
        out.extend(open.map(|start| start..1.0));
        out.retain(|r| r.end - r.start > 1e-6);
        out
    }

    fn change(&self, mut a: f64, mut b: f64, forward_at_a: bool) -> f64 {
        for _ in 0..50 {
            let m = 0.5 * (a + b);
            if (self.forward(m) > 0.0) == forward_at_a { a = m } else { b = m }
        }
        0.5 * (a + b)
    }

    /// One curve that keeps near enough to the moved curve and never runs backwards, as the best
    /// fit of a very short stretch sometimes does.
    fn fit(&self, range: Range<f64>) -> Option<Seg> {
        let (c, _) = fit_to_cubic(self, range, FIT)?;
        let v = c.p3 - c.p0;
        let forwards = [c.p1 - c.p0, c.p2 - c.p1, c.p3 - c.p2].iter().all(|l| l.dot(v) >= 0.0);
        (forwards && c.is_finite()).then(|| Seg::new(c))
    }

    /// The moved curve between two places, as few curves as keep near enough to it.
    fn fitted(&self, range: Range<f64>) -> Vec<Seg> {
        for n in 1..=MOST_PARTS {
            let at = |k: usize| if k == n { range.end } else { range.start + (range.end - range.start) * k as f64 / n as f64 };
            let parts: Option<Vec<Seg>> = (0..n).map(|k| self.fit(at(k)..at(k + 1))).collect();
            if let Some(parts) = parts {
                return parts;
            }
        }
        let mut out = vec![];
        self.halved(range, 0, &mut out);
        out
    }

    /// Fit both halves on their own, over and over, where a curve bends very unevenly.
    fn halved(&self, range: Range<f64>, depth: usize, out: &mut Vec<Seg>) {
        if let Some(s) = self.fit(range.clone()) {
            out.push(s);
        } else if depth >= DEEPEST {
            out.push(Seg::line(self.point(range.start), self.point(range.end)));
        } else {
            let middle = 0.5 * (range.start + range.end);
            self.halved(range.start..middle, depth + 1, out);
            self.halved(middle..range.end, depth + 1, out);
        }
    }
}

impl ParamCurveFit for Moved {
    fn sample_pt_tangent(&self, t: f64, _sign: f64) -> CurveFitSample {
        let v = self.sample_pt_deriv(t).1;
        let tangent = if self.slope == 0.0 || v.hypot() < 1e-6 { self.dir(t) } else { v.normalize() };
        CurveFitSample { p: self.point(t), tangent }
    }

    fn sample_pt_deriv(&self, t: f64) -> (Point, Vec2) {
        let dir = self.dir(t);
        (self.point(t), self.forward(t) * dir + self.slope * self.speeds(t).0 * outwards(dir))
    }

    fn break_cusp(&self, _range: Range<f64>) -> Option<f64> {
        None
    }
}

/// A place of the edge so much nearer to the seam than the width does not belong to it (cm).
const TOO_NEAR: f64 = 0.02;

/// The edge of a seam's allowance.
#[derive(Clone, Debug)]
pub(super) struct Edge {
    pub segs: Vec<Seg>,
    /// Where the seam is hollow and tighter than its width, so that a part of the edge falls away.
    pub tight: Option<Point>,
}

fn is_straight(c: &CubicBez) -> bool {
    let v = c.p3 - c.p0;
    let along = |p: Point| (p - c.p0).dot(v);
    let within = |p: Point| (0.0..=v.hypot2()).contains(&along(p));
    crate::shape::bend(c) < FLAT && within(c.p1) && within(c.p2)
}

/// The `curves` moved to the side that [`moved`] calls outside. None where they are too tight for that.
pub(crate) fn beside(curves: &[CubicBez], width: f64) -> Option<Vec<CubicBez>> {
    let edge = moved(curves, Width::even(width));
    let segs = without_loops(edge.segs, curves, width).filter(|segs| !segs.is_empty() && edge.tight.is_none())?;
    Some(segs.iter().map(|s| s.c).collect())
}

/// The edge `segs` without the stretches that lie nearer to the seam than `width`: where the seam
/// bends more tightly than that, or its short pieces do, the edge crosses itself and what lies between
/// falls away. None where nothing is left to join.
fn without_loops(mut segs: Vec<Seg>, seam: &[CubicBez], width: f64) -> Option<Vec<Seg>> {
    let near = |p: Point| seam.iter().map(|c| kurbo::ParamCurveNearest::nearest(c, p, 1e-6).distance_sq.sqrt()).fold(f64::INFINITY, f64::min);
    let falls = |s: &Seg| [0.0, 0.5, 1.0].iter().any(|t| near(s.at(*t)) < width - TOO_NEAR);
    // Each step takes out one segment at least.
    while let Some(at) = segs.iter().position(falls) {
        let pairs = (0..=at).rev().flat_map(|i| (at.max(i + 1)..segs.len()).map(move |k| (i, k)));
        let meets = |(i, k): (usize, usize)| {
            let (a, b) = (segs.get(i)?, segs.get(k)?);
            let on_edge = |(u, _): &(f64, f64)| near(a.at(*u)) >= width - TOO_NEAR;
            let (u, v) = crossings(a, b).into_iter().filter(on_edge).max_by(|p, q| p.0.total_cmp(&q.0))?;
            let (a, b) = (a.part(0.0, u), b.part(v, 1.0));
            // What falls away must be gone afterwards.
            ((i < at || !falls(&a)) && (k > at || !falls(&b))).then_some((i, k, a, b))
        };
        let (i, k, a, b) = pairs.filter_map(meets).min_by_key(|(i, k, ..)| k - i)?;
        segs.splice(i..=k, [a, b]);
    }
    Some(segs)
}

/// Move the seam `curves` outwards by `width`.
pub(super) fn moved(curves: &[CubicBez], width: Width) -> Edge {
    let lengths: Vec<f64> = curves.iter().map(|c| c.arclen(1e-9)).collect();
    let total: f64 = lengths.iter().sum();
    let slope = if total > 0.0 { (width.end - width.start) / total } else { 0.0 };
    let mut edge = Edge { segs: vec![], tight: None };
    let mut gone = 0.0;
    for (i, (c, len)) in curves.iter().zip(lengths).enumerate() {
        let (from, to) = (width.start + slope * gone, width.start + slope * (gone + len));
        gone += len;
        if len < 1e-7 {
            continue;
        }
        let (part, tight) = moved_curve(c, from, to, slope);
        edge.tight = edge.tight.or(tight);
        append(&mut edge.segs, part, (i > 0).then_some(c.p0));
    }
    edge
}

/// One curve of a seam moved outwards, and the place where it is too tight for that.
fn moved_curve(c: &CubicBez, from: f64, to: f64, slope: f64) -> (Vec<Seg>, Option<Point>) {
    if from == 0.0 && to == 0.0 {
        return (vec![Seg::new(*c)], None);
    }
    let ends = Seg::new(*c);
    if is_straight(c) {
        let out = outwards((c.p3 - c.p0).normalize());
        return (vec![Seg::line(c.p0 + from * out, c.p3 + to * out)], None);
    }
    let m = Moved::new(*c, from, slope);
    let valid = m.valid();
    let whole = valid.first().is_some_and(|r| r.start == 0.0 && r.end == 1.0);
    // A handle on its point makes the curve endlessly tight there, but only over a hair's breadth.
    let hair = |a: f64, b: f64| c.eval(a).distance(c.eval(b)) < 0.05;
    let edges = [0.0].into_iter().chain(valid.iter().flat_map(|r| [r.start, r.end])).chain([1.0]).collect::<Vec<_>>();
    let gap = edges.chunks(2).filter_map(|w| if let &[a, b] = w { Some((a, b)) } else { None }).find(|(a, b)| !hair(*a, *b));
    let tight = gap.filter(|_| !whole).map(|(a, b)| c.eval(0.5 * (a + b)));
    if valid.is_empty() {
        // As far out as the centres of the curve's circles: the neighbours' edges cover the rest.
        let place = |t: f64, w: f64, dir: Vec2| c.eval(t) + w.min(0.999 * m.hollow_radius(t)) * outwards(dir);
        let (a, b) = (place(0.0, from, ends.start_dir()), place(1.0, to, ends.end_dir()));
        let b = if a.distance(b) < 1e-6 { a + 1e-6 * ends.start_dir() } else { b };
        return (vec![Seg::line(a, b)], tight);
    }
    let mut out = vec![];
    for r in valid {
        let part = m.fitted(r);
        append(&mut out, part, None);
    }
    (out, tight)
}

/// Add the next stretch. Where the seam has a slight bend at its point `node`, the edges on both
/// sides are run on, or cut off, where they meet. A gap at a place too tight is bridged straight.
fn append(edge: &mut Vec<Seg>, mut part: Vec<Seg>, node: Option<Point>) {
    let (Some(last), Some(first)) = (edge.last().copied(), part.first().copied()) else {
        edge.append(&mut part);
        return;
    };
    let gap = last.end().distance(first.start());
    if gap < SMALL_GAP {
        if gap > 0.0 {
            part.iter_mut().take(1).for_each(|f| *f = first.start_moved(last.end()));
        }
        edge.append(&mut part);
        return;
    }
    let Some(node) = node else {
        edge.push(Seg::line(last.end(), first.start()));
        edge.append(&mut part);
        return;
    };
    let hollow = (last.end() - node).cross(first.start() - node) <= 0.0;
    let meets = if hollow { crossings(&last, &first) } else { vec![] };
    if let Some((u, v)) = meets.into_iter().max_by(|a, b| a.0.total_cmp(&b.0)) {
        edge.iter_mut().rev().take(1).for_each(|l| *l = last.part(0.0, u));
        part.iter_mut().take(1).for_each(|f| *f = first.part(v, 1.0));
    } else {
        edge.extend(around(&last, &first, node));
    }
    edge.append(&mut part);
}

/// The way from one edge to the next around the seam's point `node`.
fn around(last: &Seg, first: &Seg, node: Point) -> Vec<Seg> {
    let (from, to) = (last.end(), first.start());
    let (p, q) = (from - node, to - node);
    let over = if p.cross(q) <= 0.0 {
        // The two lie on each other: back to the seam, and what is covered twice falls away later.
        node
    } else {
        let (a, b) = (last.end_dir(), first.start_dir());
        let meet = from + (to - from).cross(b) / a.cross(b) * a;
        let out = (meet - node).hypot() / p.hypot();
        let ahead = (meet - from).dot(a) > 0.0 && (to - meet).dot(b) > 0.0;
        // Where an edge is about to run backwards its direction says little: take the middle.
        if ahead && (1.0..1.01).contains(&out) { meet } else { node + (p + q) / (1.0 + p.dot(q) / (p.hypot() * q.hypot())) }
    };
    vec![Seg::line(from, over), Seg::line(over, to)]
}
