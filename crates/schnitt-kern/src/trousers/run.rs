//! A stretch of an outline: a seam, the waist, the hem.

use kurbo::{Affine, CubicBez, ParamCurve, Point, Vec2};

use crate::measure::length;
use crate::meet::hits;
use crate::shape::{Line, Node, Place, backwards};

/// An open line, and for each segment the one of the old outline it lies on or takes the place of.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    pub line: Line,
    pub from: Vec<Option<usize>>,
}

/// A level line is looked at this far to either side (cm).
const WIDE: f64 = 500.0;

pub(crate) fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

/// `v` with length 1; nothing for one without a direction.
pub(crate) fn unit(v: Vec2) -> Vec2 {
    if v.hypot() < 1e-9 { Vec2::ZERO } else { v.normalize() }
}

impl Run {
    /// A straight line, or one with corners.
    pub fn straight(points: impl IntoIterator<Item = Point>, from: Option<usize>) -> Self {
        Self::of(Line::polyline(points), from)
    }

    /// The curve from `a` to `b` with the handles `out` and `back`.
    pub fn curve(a: Point, out: Point, back: Point, b: Point, from: Option<usize>) -> Self {
        Self::of(Line { nodes: vec![Node::new(a, a, out), Node::new(b, back, b)], closed: false }, from)
    }

    /// The curve that leaves `a` in the direction `out` and arrives at `b` in the direction `into`.
    pub fn bent(a: Point, out: Vec2, b: Point, into: Vec2, from: Option<usize>) -> Self {
        let third = a.distance(b) / 3.0;
        Self::curve(a, a + third * unit(out), b - third * unit(into), b, from)
    }

    pub fn of(line: Line, from: Option<usize>) -> Self {
        let from = vec![from; line.segments()];
        Self { line, from }
    }

    pub fn start(&self) -> Point {
        self.line.nodes.first().map(|n| n.p).unwrap_or_default()
    }

    pub fn end(&self) -> Point {
        self.line.nodes.last().map(|n| n.p).unwrap_or_default()
    }

    pub fn length(&self) -> f64 {
        length(&self.line)
    }

    /// The old segment of its first segment.
    pub fn first(&self) -> Option<usize> {
        self.from.iter().flatten().next().copied()
    }

    /// The old segment of its last segment.
    pub fn last(&self) -> Option<usize> {
        self.from.iter().rev().flatten().next().copied()
    }

    /// The direction it leaves its start in.
    pub fn out(&self) -> Vec2 {
        let s = self.line.segment(0);
        s.and_then(|s| [s.p1, s.p2, s.p3].into_iter().map(|p| p - s.p0).find(|v| v.hypot() > 1e-6)).map_or(Vec2::ZERO, unit)
    }

    /// The direction it arrives at its end in.
    pub fn into_end(&self) -> Vec2 {
        -self.back().out()
    }

    /// From its end to its start.
    pub fn back(&self) -> Self {
        Self { line: backwards(&self.line), from: self.from.iter().rev().copied().collect() }
    }

    pub fn turned(&self, by: Affine) -> Self {
        Self { line: self.line.turned(by), from: self.from.clone() }
    }

    pub fn moved(&self, by: Vec2) -> Self {
        self.turned(Affine::translate(by))
    }

    /// Every point and handle moved by what `f` says of its place.
    pub fn bent_by(&self, f: impl Fn(Point) -> Vec2) -> Self {
        let node = |n: &Node| {
            let p = n.p + f(n.p);
            let handle = |h: Point| if h == n.p { p } else { h + f(h) };
            Node { p, h_in: handle(n.h_in), h_out: handle(n.h_out), ..*n }
        };
        Self { line: Line { nodes: self.line.nodes.iter().map(node).collect(), closed: false }, from: self.from.clone() }
    }

    /// The same shape from `a` to `b`: turned and made longer or shorter.
    pub fn fitted(&self, a: Point, b: Point) -> Self {
        let (v, w) = (self.end() - self.start(), b - a);
        if v.hypot() < 1e-6 {
            return Self::straight([a, b], self.first());
        }
        let turn = Affine::rotate(v.cross(w).atan2(v.dot(w))) * Affine::scale(w.hypot() / v.hypot());
        let mut out = self.turned(Affine::translate(a.to_vec2()) * turn * Affine::translate(-self.start().to_vec2()));
        if let Some(n) = out.line.nodes.last_mut() {
            *n = crate::split::moved(*n, b);
        }
        out
    }

    /// This one and then `next`, which starts where it ends.
    pub fn then(mut self, next: Self) -> Self {
        let mut nodes = next.line.nodes.into_iter();
        if self.line.nodes.is_empty() {
            return Self { line: Line { nodes: nodes.collect(), closed: false }, from: next.from };
        }
        if let (Some(last), Some(first)) = (self.line.nodes.last_mut(), nodes.next()) {
            last.h_out = if first.h_out == first.p { last.p } else { last.p + (first.h_out - first.p) };
            last.smooth = false;
        }
        self.line.nodes.extend(nodes);
        self.from.extend(next.from);
        self
    }

    /// The closed line through `all`, one after the other. The last of them ends where the first begins.
    pub fn ring(all: impl IntoIterator<Item = Self>) -> Self {
        let mut out = all.into_iter().filter(|r| !r.line.nodes.is_empty()).fold(Self::default(), Self::then);
        if let Some(last) = out.line.nodes.pop()
            && let Some(first) = out.line.nodes.first_mut()
        {
            first.h_in = if last.h_in == last.p { first.p } else { first.p + (last.h_in - last.p) };
        }
        out.line.closed = true;
        out
    }

    /// The part between the places `from` and `to`, so many cm along it.
    pub fn part(&self, from: f64, to: f64) -> Self {
        self.split_along(to).0.split_along(from).1
    }

    /// How far along it the place nearest to `p` is.
    pub fn far(&self, p: Point) -> f64 {
        crate::lay_on::run::far_along(&self.line, p)
    }

    /// Its line from the corner nearest to `a` on to the one nearest to `b`; it must be closed.
    pub fn from_to(&self, a: Point, b: Point) -> Self {
        let nodes = &self.line.nodes;
        let n = nodes.len().max(1);
        let near = |p: Point| (0..nodes.len()).min_by(|i, k| at(nodes, *i).distance(p).total_cmp(&at(nodes, *k).distance(p))).unwrap_or(0);
        let (i, k) = (near(a), near(b));
        let line = crate::lay_on::run::between(&self.line, i, k);
        let from = (0..line.segments()).map(|s| self.from.get((i + s) % n).copied().flatten()).collect();
        Self { line, from }
    }

    /// The two parts before and behind `at`.
    pub fn split(&self, at: &Place) -> (Self, Self) {
        let mut line = self.line.clone();
        let count = line.nodes.len();
        let Some(i) = line.insert(at.seg, at.t) else { return (self.clone(), Self::default()) };
        let mut from = self.from.clone();
        if line.nodes.len() > count {
            from.insert(at.seg, from.get(at.seg).copied().flatten());
        }
        let mut first = line.nodes.get(..=i).unwrap_or(&[]).to_vec();
        let mut rest = line.nodes.get(i..).unwrap_or(&[]).to_vec();
        if let Some(n) = first.last_mut() {
            *n = n.without_out();
        }
        if let Some(n) = rest.first_mut() {
            *n = n.without_in();
        }
        let of = |nodes, from: Option<&[Option<usize>]>| Self { line: Line { nodes, closed: false }, from: from.unwrap_or(&[]).to_vec() };
        (of(first, from.get(..i)), of(rest, from.get(i..)))
    }

    /// The place `cm` along it.
    pub fn along(&self, cm: f64) -> Option<Place> {
        crate::points::along(&self.line, &self.place(0, 0.0)?, true, cm.clamp(0.0, self.length() - 1e-7)).ok().map(|(p, _)| p)
    }

    fn place(&self, seg: usize, t: f64) -> Option<Place> {
        self.line.segment(seg).map(|s| Place { seg, t, p: s.eval(t), distance: 0.0 })
    }

    /// The parts before and behind the place `cm` along it.
    pub fn split_along(&self, cm: f64) -> (Self, Self) {
        match self.along(cm) {
            Some(at) if cm > 1e-7 => self.split(&at),
            _ => (
                Self { line: Line { nodes: self.line.nodes.first().map(|n| n.without_out()).into_iter().collect(), closed: false }, from: vec![] },
                self.clone(),
            ),
        }
    }

    /// Where it is at the height `y`, from its start on. An end that just misses the height counts.
    pub fn at_height(&self, y: f64) -> Option<Place> {
        let level = kurbo::Line::new((-WIDE, y), (WIDE, y));
        let first = |(i, s): (usize, CubicBez)| hits(&s, level).first().map(|h| (i, h.on_curve));
        let hit = self.line.iter_segments().enumerate().find_map(first).and_then(|(i, t)| self.place(i, t));
        let last = self.line.segments().saturating_sub(1);
        hit.or_else(|| self.place(0, 0.0).filter(|p| (p.p.y - y).abs() < 1e-6)).or_else(|| self.place(last, 1.0).filter(|p| (p.p.y - y).abs() < 1e-6))
    }

    /// The short straight stretch at `at`, `long`, taken into the longer of its neighbours, so that the line runs on
    /// there without a corner.
    pub fn without_gap(&self, at: Point, long: f64) -> Self {
        let nodes = &self.line.nodes;
        let is_gap = |w: &[Node]| {
            let [a, b] = w else { return false };
            (a.p.distance(b.p) - long).abs() < 1e-3 && a.p.distance(at).min(b.p.distance(at)) < 1e-3
        };
        let Some(i) = nodes.windows(2).position(is_gap) else { return self.clone() };
        let long = |k: usize| self.line.segment(k).map_or(0.0, |s| s.p0.distance(s.p3));
        let before = i.checked_sub(1).map_or(0.0, long);
        if before.max(long(i + 1)) < 1e-6 {
            return self.clone();
        }
        if before > long(i + 1) {
            return self.back().without_gap(at, long(i)).back();
        }
        let (Some(gap), Some(next)) = (self.line.segment(i), self.line.segment(i + 1)) else { return self.clone() };
        let way = match i.checked_sub(1).and_then(|k| self.line.segment(k)) {
            Some(s) => -Self::curve(s.p0, s.p1, s.p2, s.p3, None).back().out(),
            None => unit(next.p3 - gap.p0),
        };
        let far = gap.p0.distance(next.p3);
        let reach = if next.p1 == next.p0 { far / 3.0 } else { gap.p0.distance(gap.p3) + next.p0.distance(next.p1) };
        let back = if next.p2 == next.p3 { next.p3 - far / 3.0 * unit(next.p3 - next.p0) } else { next.p2 };
        let mut out = self.clone();
        if let Some(n) = out.line.nodes.get_mut(i) {
            (n.h_out, n.smooth) = (gap.p0 + reach * way, n.h_in != n.p);
        }
        if let Some(n) = out.line.nodes.get_mut(i + 2) {
            n.h_in = back;
        }
        out.line.nodes.remove(i + 1);
        out.from.remove(i);
        out
    }

    /// The same with its end moved along its last direction until it is `long`. For small changes only:
    /// none when that does not come out.
    pub fn with_length(&self, long: f64) -> Option<Self> {
        let way = self.into_end();
        let mut out = self.clone();
        for _ in 0..40 {
            let missing = long - out.length();
            if missing.abs() < 1e-10 {
                return Some(out);
            }
            let last = out.line.nodes.last_mut()?;
            *last = crate::split::moved(*last, last.p + missing * way);
        }
        ((long - out.length()).abs() < 1e-6).then_some(out)
    }
}

fn at(nodes: &[Node], i: usize) -> Point {
    nodes.get(i).map(|n| n.p).unwrap_or_default()
}

/// Where `f`, which rises or falls between `low` and `high`, is 0.
pub(crate) fn solved(mut low: f64, mut high: f64, f: impl Fn(f64) -> f64) -> Option<f64> {
    let first = f(low);
    if first * f(high) > 0.0 || !first.is_finite() {
        return None;
    }
    for _ in 0..60 {
        let m = 0.5 * (low + high);
        if f(m) * first > 0.0 { low = m } else { high = m }
    }
    Some(0.5 * (low + high))
}
