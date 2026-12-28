//! The shapes: a point of a line, a line, and a pattern piece.

use kurbo::{Affine, BezPath, CubicBez, ParamCurve, ParamCurveArclen, ParamCurveNearest, Point, Shape};

pub use crate::meet::inside;

/// Two points nearer than this are the same point (cm).
pub const SAME: f64 = 1e-5;
/// Two neighbouring points nearer than this are meant to be one (cm).
pub const DOUBLE: f64 = 0.005;
/// A curve that bends less than this off its chord counts as straight (cm).
pub const STRAIGHT: f64 = 0.005;

/// `at` when it lies in the area of `outline`, else the place in it that is farthest from its edge: a mark
/// or a text there belongs to the piece, however thin and bent that is.
pub fn roomy(outline: &Line, at: Point) -> Point {
    const STEPS: u32 = 32;
    let path = outline.to_path();
    if inside(&path, at) {
        return at;
    }
    let b = path.bounding_box();
    let step = |i: u32| (f64::from(i) + 0.5) / f64::from(STEPS);
    let all = (0..STEPS).flat_map(|i| (0..STEPS).map(move |k| Point::new(b.x0 + b.width() * step(i), b.y0 + b.height() * step(k))));
    let room = |p: &Point| outline.nearest(*p).map_or(0.0, |n| n.distance);
    all.filter(|p| inside(&path, *p)).max_by(|p, q| room(p).total_cmp(&room(q))).unwrap_or(at)
}

/// A point of a line with its two handles. A handle on the point is no handle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Node {
    pub p: Point,
    pub h_in: Point,
    pub h_out: Point,
    /// The line runs through the point without a corner.
    pub smooth: bool,
    /// The line is divided here though it runs through the point without a corner: one seam ends and
    /// the next begins, as at a corner.
    pub divides: bool,
}

impl Node {
    pub fn corner(p: impl Into<Point>) -> Self {
        let p = p.into();
        Self { p, h_in: p, h_out: p, smooth: false, divides: false }
    }

    pub fn new(p: impl Into<Point>, h_in: impl Into<Point>, h_out: impl Into<Point>) -> Self {
        Self { p: p.into(), h_in: h_in.into(), h_out: h_out.into(), smooth: false, divides: false }
    }

    pub fn turned(self, by: Affine) -> Self {
        // A handle that is on the point stays exactly on it.
        let p = by * self.p;
        let handle = |h: Point| if h == self.p { p } else { by * h };
        Self { p, h_in: handle(self.h_in), h_out: handle(self.h_out), ..self }
    }

    pub(crate) fn without_out(self) -> Self {
        Self { h_out: self.p, smooth: false, ..self }
    }

    pub(crate) fn without_in(self) -> Self {
        Self { h_in: self.p, smooth: false, ..self }
    }
}

/// A place on a line: segment `seg` (from point `seg` to the next one) at `t` (0 to 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub seg: usize,
    pub t: f64,
    pub p: Point,
    pub distance: f64,
}

/// An open or closed line of straight and curved segments.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub nodes: Vec<Node>,
    pub closed: bool,
}

impl Line {
    pub fn polygon<P: Into<Point>>(points: impl IntoIterator<Item = P>) -> Self {
        Self { nodes: points.into_iter().map(Node::corner).collect(), closed: true }
    }

    pub fn polyline<P: Into<Point>>(points: impl IntoIterator<Item = P>) -> Self {
        Self { nodes: points.into_iter().map(Node::corner).collect(), closed: false }
    }

    pub fn segments(&self) -> usize {
        match self.nodes.len() {
            0 | 1 => 0,
            n if self.closed => n,
            n => n - 1,
        }
    }

    /// Segment `i`; the last one of a closed line leads back to its first point.
    pub fn segment(&self, i: usize) -> Option<CubicBez> {
        if i >= self.segments() {
            return None;
        }
        let (a, b) = (self.nodes.get(i)?, self.nodes.get((i + 1) % self.nodes.len())?);
        Some(CubicBez::new(a.p, a.h_out, b.h_in, b.p))
    }

    pub fn iter_segments(&self) -> impl Iterator<Item = CubicBez> + '_ {
        (0..self.segments()).filter_map(|i| self.segment(i))
    }

    pub fn to_path(&self) -> BezPath {
        let mut path = BezPath::new();
        let Some(first) = self.nodes.first() else { return path };
        path.move_to(first.p);
        for s in self.iter_segments() {
            path.curve_to(s.p1, s.p2, s.p3);
        }
        if self.closed {
            path.close_path();
        }
        path
    }

    /// The line with points that lie on each other, or nearly, made one: such a pair is no edge, but
    /// would count as a corner. The point keeps the handle on either side of the pair.
    pub fn without_doubles(mut self) -> Self {
        let mut i = 0;
        while i < self.segments() && self.nodes.len() > 2 {
            let n = self.nodes.len();
            let short = |s: CubicBez| [s.p1, s.p2, s.p3].iter().all(|p| p.distance(s.p0) < DOUBLE);
            if !self.segment(i).is_some_and(short) {
                i += 1;
                continue;
            }
            let k = (i + 1) % n;
            let (Some(a), Some(b)) = (self.nodes.get(i).copied(), self.nodes.get(k).copied()) else { break };
            let h_out = if b.h_out == b.p { a.p } else { b.h_out };
            let one = Node { h_out, smooth: a.smooth && b.smooth, divides: a.divides || b.divides, ..a };
            self.nodes.iter_mut().skip(i).take(1).for_each(|n| *n = one);
            self.nodes.remove(k);
        }
        self
    }

    /// The area with its sign: positive when the line turns from x to y.
    pub fn signed_area(&self) -> f64 {
        self.to_path().area()
    }

    pub fn turned(&self, by: Affine) -> Self {
        Self { nodes: self.nodes.iter().map(|n| n.turned(by)).collect(), closed: self.closed }
    }

    /// The place on the line nearest to `p`.
    pub fn nearest(&self, p: Point) -> Option<Place> {
        let mut best: Option<Place> = None;
        for i in 0..self.segments() {
            let Some(s) = self.segment(i) else { continue };
            let (t, d) = if s.p1 == s.p0 && s.p2 == s.p3 {
                // A straight segment is worked out exactly, and `t` is where the point lies on it.
                let v = s.p3 - s.p0;
                let t = if v.hypot2() > 0.0 { ((p - s.p0).dot(v) / v.hypot2()).clamp(0.0, 1.0) } else { 0.0 };
                (t, p.distance(s.p0.lerp(s.p3, t)))
            } else {
                let n = s.nearest(p, 1e-9);
                (n.t, n.distance_sq.sqrt())
            };
            if best.is_none_or(|b| d < b.distance) {
                let at = if s.p1 == s.p0 && s.p2 == s.p3 { s.p0.lerp(s.p3, t) } else { s.eval(t) };
                best = Some(Place { seg: i, t, p: at, distance: d });
            }
        }
        best
    }

    /// How far `at` is along its segment from the segment's start (cm).
    pub fn into_segment(&self, at: &Place) -> f64 {
        let Some(s) = self.segment(at.seg) else { return 0.0 };
        if s.p1 == s.p0 && s.p2 == s.p3 {
            return at.p.distance(s.p0);
        }
        if at.t <= 0.0 { 0.0 } else { s.subsegment(0.0..at.t).arclen(1e-7) }
    }

    /// Put a point at `t` of segment `seg` without changing the line, and return where it is among
    /// the points. An end of the segment is the point that is there already.
    pub fn insert(&mut self, seg: usize, t: f64) -> Option<usize> {
        let s = self.segment(seg)?;
        let next = (seg + 1) % self.nodes.len();
        let split = split_segment(&s, t);
        if split.p.distance(s.p0) < SAME {
            return Some(seg);
        }
        if split.p.distance(s.p3) < SAME {
            return Some(next);
        }
        self.nodes.get_mut(seg)?.h_out = split.first_out;
        self.nodes.get_mut(next)?.h_in = split.last_in;
        self.nodes.insert(seg + 1, Node { smooth: split.h_in != split.p, ..Node::new(split.p, split.h_in, split.h_out) });
        Some(seg + 1)
    }

    /// Divide this line at its points that lie on one where one of `lines` is divided, too.
    pub(crate) fn divided_as(mut self, lines: &[Line]) -> Self {
        let places: Vec<Point> = lines.iter().flat_map(|l| &l.nodes).filter(|n| n.divides).map(|n| n.p).collect();
        for n in &mut self.nodes {
            n.divides |= places.iter().any(|p| p.distance(n.p) < DOUBLE);
        }
        self
    }

    /// Start a closed line at point `first` instead.
    pub(crate) fn start_at(&mut self, first: usize) {
        if self.closed && first < self.nodes.len() {
            self.nodes.rotate_left(first);
        }
    }
}

struct Split {
    first_out: Point,
    h_in: Point,
    p: Point,
    h_out: Point,
    last_in: Point,
}

fn split_segment(s: &CubicBez, t: f64) -> Split {
    if s.p1 == s.p0 && s.p2 == s.p3 {
        let p = s.p0.lerp(s.p3, t);
        return Split { first_out: s.p0, h_in: p, p, h_out: p, last_in: s.p3 };
    }
    let (a, b, c) = (s.p0.lerp(s.p1, t), s.p1.lerp(s.p2, t), s.p2.lerp(s.p3, t));
    let (d, e) = (a.lerp(b, t), b.lerp(c, t));
    Split { first_out: a, h_in: d, p: d.lerp(e, t), h_out: e, last_in: c }
}

/// How far a segment bends off the straight line between its ends.
pub fn bend(s: &CubicBez) -> f64 {
    let v = s.p3 - s.p0;
    let len = v.hypot();
    let off = |p: Point| if len < SAME { p.distance(s.p0) } else { ((p - s.p0).cross(v) / len).abs() };
    off(s.p1).max(off(s.p2))
}

/// `s` bent so that it runs through `to` where it was at `t`; its ends stay.
pub fn bowed(s: &CubicBez, t: f64, to: Point) -> CubicBez {
    let t = t.clamp(0.2, 0.8);
    let by = to - s.eval(t);
    let u = 1.0 - t;
    // A straight segment gets handles first, a third of its length from either end.
    let (p1, p2) = if s.p1 == s.p0 && s.p2 == s.p3 { (s.p0.lerp(s.p3, 1.0 / 3.0), s.p0.lerp(s.p3, 2.0 / 3.0)) } else { (s.p1, s.p2) };
    let by = by + (s.eval(t) - CubicBez::new(s.p0, p1, p2, s.p3).eval(t));
    CubicBez::new(s.p0, p1 + by / (3.0 * t * u), p2 + by / (3.0 * t * u), s.p3)
}

/// A pattern piece: its outline and the lines drawn inside it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Piece {
    pub outline: Line,
    pub inner: Vec<Line>,
}

/// Do two edges of `outline` that are not neighbours cross?
pub fn crosses_itself(outline: &Line) -> bool {
    let n = outline.segments();
    let flat = |i: usize| outline.segment(i).map(|c| (0..=8).map(|k| c.eval(f64::from(k) / 8.0)).collect::<Vec<_>>()).unwrap_or_default();
    let all: Vec<Vec<Point>> = (0..n).map(flat).collect();
    let cross = |a: &[Point], b: &[Point]| match (a, b) {
        ([a, b], [c, d]) => {
            let side = |p: Point, q: Point, r: Point| (q - p).cross(r - p);
            side(*a, *b, *c) * side(*a, *b, *d) < 0.0 && side(*c, *d, *a) * side(*c, *d, *b) < 0.0
        }
        _ => false,
    };
    let apart = |i: usize, k: usize| k > i + 1 && (i, k + 1) != (0, n);
    all.iter().enumerate().any(|(i, a)| all.iter().enumerate().any(|(k, b)| apart(i, k) && a.windows(2).any(|s| b.windows(2).any(|t| cross(s, t)))))
}

/// `line` from its end to its start.
pub fn backwards(line: &Line) -> Line {
    let turned = |n: &Node| Node { h_in: n.h_out, h_out: n.h_in, ..*n };
    Line { nodes: line.nodes.iter().rev().map(turned).collect(), closed: line.closed }
}
