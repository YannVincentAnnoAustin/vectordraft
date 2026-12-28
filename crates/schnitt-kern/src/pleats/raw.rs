//! The outline of a piece that was opened for its pleats, before the edges of the pleats are cut.

use kurbo::{Affine, CubicBez, Point};

use super::fold::{Fold, Frame};
use crate::measure::{directions, is_corner, segment_length};
use crate::shape::{Line, Node, SAME};

/// The widest opening at its tip that still counts as a dart (radians).
const WIDEST_DART: f64 = 75.0 * std::f64::consts::PI / 180.0;
/// How near two places are one (cm).
const NEAR: f64 = 1e-4;

/// Where a pleat meets the edge: the points of the outline between which its cloth lies. They are one point
/// where it has no depth.
#[derive(Clone, Copy, Debug)]
pub(super) struct End {
    pub first: usize,
    pub last: usize,
    /// The lines the pleat brings together here: `a` at the first point, `b` at the last.
    pub frame: Frame,
    /// The parts of the piece at the first and at the last point.
    pub parts: [usize; 2],
    /// The other end of the same pleat.
    pub partner: Option<usize>,
}

/// The edge of the closed piece, away from a pleat. Other pleats on the way are closed, too.
#[derive(Clone, Debug)]
pub(super) struct Way {
    pub line: Line,
    /// How far along it another pleat begins, and which end of a pleat that is.
    pub next: Option<(f64, usize)>,
}

#[derive(Clone, Debug)]
pub(super) struct Raw {
    pub line: Line,
    /// For each segment, the one of the piece's old outline that it was.
    pub from: Vec<usize>,
    pub ends: Vec<End>,
}

impl Raw {
    pub fn point(&self, i: usize) -> Point {
        self.line.nodes.get(i).map_or(Point::ZERO, |n| n.p)
    }

    /// The first of two points in a row that lie at `p` and `q`.
    pub fn pair(&self, p: Point, q: Point) -> Option<usize> {
        let n = self.line.nodes.len();
        (0..n).find(|i| self.point(*i).distance(p) < NEAR && self.point((i + 1) % n).distance(q) < NEAR)
    }

    /// The point at `p`.
    pub fn at(&self, p: Point) -> Option<usize> {
        (0..self.line.nodes.len()).find(|i| self.point(*i).distance(p) < NEAR)
    }

    /// The point at `p`, on the way from point `i` on, or back.
    pub fn from(&self, i: usize, p: Point, back: bool) -> Option<usize> {
        let n = self.line.nodes.len();
        (0..n).map(|k| if back { (i + n - k) % n } else { (i + k) % n }).find(|k| self.point(*k).distance(p) < NEAR)
    }

    /// Put a corner at `p` between point `i` and the next one.
    pub fn put_after(&mut self, i: usize, p: Point) -> usize {
        self.line.nodes.insert(i + 1, Node::corner(p));
        self.shifted(i, i + 1)
    }

    /// Let the edge run straight on from point `i`.
    pub fn straighten(&mut self, i: usize) {
        let n = self.line.nodes.len();
        self.line.nodes.get_mut(i).into_iter().for_each(|k| *k = k.without_out());
        self.line.nodes.get_mut((i + 1) % n).into_iter().for_each(|k| *k = k.without_in());
    }

    /// Put a point `cm` along the edge from point `i`, or back from it, and return where it is. None when
    /// a pleat begins before that.
    pub fn put_beside(&mut self, i: usize, cm: f64, back: bool) -> Option<usize> {
        let n = self.line.nodes.len();
        let (mut left, mut i) = (cm, i);
        for k in 0..n {
            if k > 0 && self.ends.iter().any(|e| e.first == i || e.last == i) {
                return None;
            }
            let seg = if back { (i + n - 1) % n } else { i };
            let long = segment_length(&self.line, seg);
            if left <= long {
                let s = self.line.segment(seg)?;
                let from_start = if back { long - left } else { left };
                let straight = s.p1 == s.p0 && s.p2 == s.p3;
                let t = if straight { from_start / long.max(SAME) } else { kurbo::ParamCurveArclen::inv_arclen(&s, from_start, 1e-9) };
                let at = self.line.insert(seg, t)?;
                return Some(if self.line.nodes.len() > n { self.shifted(seg, at) } else { at });
            }
            left -= long;
            i = if back { seg } else { (i + 1) % n };
        }
        None
    }

    /// A point was put into segment `seg`, as point `at`.
    fn shifted(&mut self, seg: usize, at: usize) -> usize {
        let was = self.from.get(seg).copied().unwrap_or(0);
        self.from.insert((seg + 1).min(self.from.len()), was);
        for e in &mut self.ends {
            e.first += usize::from(e.first >= at);
            e.last += usize::from(e.last >= at);
        }
        at
    }

    /// The edge of the closed piece from end `end` on: from its first point back, or from its last point on.
    pub fn way(&self, end: usize, first: bool) -> Way {
        let mut way = Way { line: Line::default(), next: None };
        let Some(own) = self.ends.get(end) else { return way };
        let n = self.line.nodes.len();
        let mut i = if first { own.first } else { own.last };
        let mut by = Affine::IDENTITY;
        let mut length = 0.0;
        way.line.nodes.push(Node::corner(self.point(i)));
        // From part to part, so that pleats that meet in one point are closed in their order.
        let mut part = own.parts[usize::from(!first)];
        let mut open: Vec<bool> = (0..self.ends.len()).map(|k| k != end).collect();
        for _ in 0..n {
            for _ in 0..self.ends.len() {
                let near = |e: &End| if first { (e.last, e.parts[1]) } else { (e.first, e.parts[0]) };
                let here = self.ends.iter().zip(&open).position(|(e, open)| *open && near(e) == (i, part));
                let Some((k, e)) = here.and_then(|k| Some((k, self.ends.get(k)?))) else { break };
                if own.partner == Some(k) {
                    return way;
                }
                open.iter_mut().skip(k).take(1).for_each(|o| *o = false);
                part = e.parts[usize::from(!first)];
                if e.first != e.last {
                    way.next.get_or_insert((length, k));
                }
                // Over the closed pleat: what lies beyond it comes to lie beside this.
                (i, by) = if first { (e.first, by * e.frame.over()) } else { (e.last, by * e.frame.over().inverse()) };
            }
            let seg = if first { (i + n - 1) % n } else { i };
            let Some(s) = self.line.segment(seg) else { break };
            let s = if first { CubicBez::new(s.p3, s.p2, s.p1, s.p0) } else { s };
            go(&mut way.line.nodes, by * s);
            length += segment_length(&self.line, seg);
            i = if first { seg } else { (i + 1) % n };
            if i == (if first { own.last } else { own.first }) {
                break;
            }
        }
        way
    }
}

/// Go on along `s` from the last of `nodes`.
pub(super) fn go(nodes: &mut Vec<Node>, s: CubicBez) {
    if let Some(last) = nodes.last_mut() {
        // A straight segment stays exactly straight.
        last.h_out = if s.p1 == s.p0 { last.p } else { s.p1 };
    }
    nodes.push(Node { h_in: s.p2, ..Node::corner(s.p3) });
}

/// A dart in the edge of a piece.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Wedge {
    pub tip: Point,
    /// The ends of its legs at the edge, in the order of the outline.
    pub legs: [Point; 2],
}

/// The darts that are cut into `outline`.
pub(super) fn wedges(outline: &Line) -> Vec<Wedge> {
    let n = outline.nodes.len();
    let sense = if outline.signed_area() < 0.0 { -1.0 } else { 1.0 };
    let node = |i: usize| outline.nodes.get(i % n).map_or(Point::ZERO, |n| n.p);
    let leg = |tip: usize, back: bool| {
        let steps = (1..n).map(|k| if back { (tip + n - k) % n } else { (tip + k) % n });
        steps.into_iter().find(|i| is_corner(outline, *i))
    };
    let wedge = |i: usize| {
        let (Some(arrive), Some(leave)) = directions(outline, i) else { return None };
        let open = (sense * (-arrive).cross(leave)).atan2((-arrive).dot(leave));
        let (a, b) = (leg(i, true)?, leg(i, false)?);
        let (tip, a, b) = (node(i), node(a), node(b));
        let (long, short) = (tip.distance(a).max(tip.distance(b)), tip.distance(a).min(tip.distance(b)));
        let dart = (1e-4..=WIDEST_DART).contains(&open) && long - short < 0.15 * long && a.distance(b) > NEAR;
        dart.then_some(Wedge { tip, legs: [a, b] })
    };
    if n < 4 { vec![] } else { (0..n).filter_map(wedge).collect() }
}

impl Wedge {
    /// How far `p` is from the opening between the legs.
    pub fn away(&self, p: Point) -> f64 {
        let [a, b] = self.legs;
        let around = Line::polygon([a, b, self.tip]);
        if crate::shape::inside(&around.to_path(), p) { 0.0 } else { around.nearest(p).map_or(f64::MAX, |n| n.distance) }
    }

    pub fn frame(&self) -> Frame {
        Frame { a: [self.legs[0], self.tip], b: [self.legs[1], self.tip] }
    }

    /// Does the line from its tip to `p` go on where the dart points?
    pub fn points_to(&self, p: Point) -> f64 {
        let along = Fold::through(self.legs[0].midpoint(self.legs[1]), self.tip).d;
        along.dot(Fold::through(self.tip, p).d)
    }
}
