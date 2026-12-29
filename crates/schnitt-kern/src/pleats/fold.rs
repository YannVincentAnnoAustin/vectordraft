//! Folding on paper: the lines a piece is folded along, and the edge of the cloth that lies in a pleat.
//! The edge is cut while the pleat is folded: every layer ends where the edge of the closed piece runs,
//! and unfolding it brings that stretch of the edge to its place on the cloth.

use kurbo::{Affine, ParamCurveArclen, Point, Vec2};

use super::raw::Way;
use crate::meet::hits;
use crate::shape::{Line, Node, SAME, backwards};

/// How far a fold is looked along for the edge (cm).
const FARTHEST: f64 = 2_000.0;
/// Two lines that lean less than this against each other are parallel (radians).
const PARALLEL: f64 = 1e-7;
/// How exactly a length is worked out (cm).
const ACCURACY: f64 = 1e-7;

/// A straight line without ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Fold {
    pub p: Point,
    /// Its direction, 1 long.
    pub d: Vec2,
}

impl Fold {
    pub fn through(a: Point, b: Point) -> Self {
        let v = b - a;
        Self { p: a, d: if v.hypot() > 0.0 { v.normalize() } else { Vec2::new(0.0, 1.0) } }
    }

    pub fn mirror(self) -> Affine {
        Affine::reflect(self.p, self.d)
    }

    pub fn turned(self, by: Affine) -> Self {
        Self::through(by * self.p, by * (self.p + self.d))
    }

    /// Where it meets the straight line through `a` and `b`; their middle when they are one point or
    /// the line runs beside it.
    pub fn meets(self, a: Point, b: Point) -> Point {
        let v = b - a;
        let across = self.d.cross(v);
        if across.abs() <= PARALLEL * v.hypot().max(SAME) {
            return a.midpoint(b);
        }
        a + v * (-self.d.cross(a - self.p) / across)
    }

    fn drawn(self) -> kurbo::Line {
        kurbo::Line::new(self.p - self.d * FARTHEST, self.p + self.d * FARTHEST)
    }
}

/// The cloth in a pleat between two lines that come to lie on each other: `a` and `b`, each from its
/// end at the edge of the piece on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Frame {
    pub a: [Point; 2],
    pub b: [Point; 2],
}

impl Frame {
    pub fn first(&self) -> Fold {
        Fold::through(self.a[0], self.a[1])
    }

    pub fn last(&self) -> Fold {
        Fold::through(self.b[0], self.b[1])
    }

    /// The same cloth seen from the other line.
    pub fn swapped(self) -> Self {
        Self { a: self.b, b: self.a }
    }

    fn angle(&self) -> f64 {
        let (a, b) = (self.first().d, self.last().d);
        a.cross(b).atan2(a.dot(b))
    }

    /// The motion that brings line `a` onto line `b`.
    pub fn over(&self) -> Affine {
        Affine::translate(self.b[0] - self.a[0]) * Affine::rotate_about(self.angle(), self.a[0])
    }

    /// The line at `share` of the way from `a` to `b`: by distance between parallel lines, by angle
    /// otherwise. Mirroring at `a` and at the line in the middle, one after the other, is what brings `a`
    /// onto `b`.
    pub fn crease(&self, share: f64) -> Fold {
        let (a, b, angle) = (self.first(), self.last(), self.angle());
        if angle.abs() < PARALLEL {
            let square = Vec2::new(-a.d.y, a.d.x);
            return Fold { p: a.p + square * (share * square.dot(b.p - a.p)), d: a.d };
        }
        let apex = a.p + a.d * ((b.p - a.p).cross(b.d) / a.d.cross(b.d));
        let d = Affine::rotate(share * angle) * a.d.to_point();
        let d = d.to_vec2();
        Fold { p: apex + d * (a.p - apex).dot(a.d), d }
    }
}

/// Under which side the cloth in the pleat lies, seen along the edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Under {
    First,
    Last,
    Both,
}

/// The edge of the cloth in a pleat, layer by layer from the first side to the last.
#[derive(Clone, Debug)]
pub(super) struct Trimmed {
    pub runs: Vec<Line>,
    /// How far the cloth reaches under either side, along the edge (cm).
    pub reach: [f64; 2],
    /// How far a hidden corner is from where it would lie exactly (cm).
    pub off: f64,
}

/// The first `line` up to where it meets `fold`, and how long that is. The line's start doesn't count.
pub(super) fn upto(line: &Line, fold: Fold) -> Option<(Line, f64)> {
    let first = line.nodes.first()?.p;
    for i in 0..line.segments() {
        let s = line.segment(i)?;
        for h in hits(&s, fold.drawn()) {
            let p = fold.drawn();
            let p = p.p0 + (p.p1 - p.p0) * h.on_line;
            if p.distance(first) < 10.0 * SAME {
                continue;
            }
            let straight = s.p1 == s.p0 && s.p2 == s.p3;
            let t = if straight { p.distance(s.p0) / s.p3.distance(s.p0) } else { h.on_curve };
            let mut line = line.clone();
            let at = line.insert(i, t)?;
            line.nodes.truncate(at + 1);
            if let Some(n) = line.nodes.last_mut() {
                *n = n.without_out();
            }
            let length = line.iter_segments().map(|s| s.arclen(ACCURACY)).sum();
            return Some((line, length));
        }
    }
    None
}

/// The edge of the cloth between the two lines of `frame`. `ways` are the edge of the closed piece
/// from either line on, away from the pleat. None when the piece ends before the cloth does.
pub(super) fn trim(frame: &Frame, ways: [&Way; 2], under: Under) -> Option<Trimmed> {
    let (a, b, over) = (frame.first(), frame.last(), frame.over());
    let there = |line: &Line, by: Affine| line.turned(by);
    let back = |line: &Line, by: Affine| backwards(line).turned(by);
    let (mut reach, mut runs) = ([0.0; 2], vec![]);
    match under {
        Under::First => {
            let (edge, length) = upto(&ways[0].line, frame.crease(0.5).turned(a.mirror()))?;
            reach[0] = length;
            runs.extend([there(&edge, a.mirror()), back(&edge, over)]);
        }
        Under::Last => {
            let (edge, length) = upto(&ways[1].line, frame.crease(0.5).turned(b.mirror()))?;
            reach[1] = length;
            runs.extend([there(&edge, over.inverse()), back(&edge, b.mirror())]);
        }
        Under::Both => {
            let (c, d) = (frame.crease(0.25), frame.crease(0.75));
            let (one, first) = upto(&ways[0].line, c.turned(a.mirror()))?;
            let (two, last) = upto(&ways[1].line, d.turned(b.mirror()))?;
            reach = [first, last];
            runs.extend([there(&one, a.mirror()), back(&one, c.mirror() * a.mirror())]);
            runs.extend([there(&two, d.mirror() * b.mirror()), back(&two, b.mirror())]);
        }
    }
    let off = join(&mut runs, frame.a[0], frame.b[0]);
    Some(Trimmed { runs, reach, off })
}

/// Let each run begin where the one before it ends: halfway, where they differ. Returns by how much.
fn join(runs: &mut [Line], start: Point, end: Point) -> f64 {
    let ends = |l: &Line| (l.nodes.first().map(|n| n.p), l.nodes.last().map(|n| n.p));
    let mut at = vec![start];
    let mut off: f64 = 0.0;
    for pair in runs.windows(2) {
        if let [a, b] = pair
            && let (Some(p), Some(q)) = (ends(a).1, ends(b).0)
        {
            off = off.max(p.distance(q));
            at.push(p.midpoint(q));
        }
    }
    at.push(end);
    for (run, to) in runs.iter_mut().zip(at.windows(2)) {
        let &[p, q] = to else { continue };
        run.nodes.first_mut().into_iter().for_each(|n| *n = crate::split::moved(*n, p).without_in());
        run.nodes.last_mut().into_iter().for_each(|n| *n = crate::split::moved(*n, q).without_out());
    }
    off
}

/// Several open lines, each starting where the one before it ends, as one.
pub(super) fn chained<'a>(lines: impl IntoIterator<Item = &'a Line>) -> Line {
    let mut nodes: Vec<Node> = vec![];
    for line in lines {
        let mut next = line.nodes.iter().copied();
        if let (Some(last), Some(first)) = (nodes.last_mut(), next.next()) {
            *last = Node { h_out: first.h_out, smooth: false, ..*last };
        } else {
            nodes.extend(line.nodes.first());
        }
        nodes.extend(next);
    }
    Line { nodes, closed: false }
}

/// Several open lines, each starting where the one before it ends and the last one ending where the first
/// one starts, as a closed one. Lines without length are left out.
pub(super) fn ring<'a>(lines: impl IntoIterator<Item = &'a Line>) -> Line {
    let long = |l: &&Line| l.iter_segments().any(|s| s.p0.distance(s.p3) > SAME);
    let mut line = chained(lines.into_iter().filter(long));
    if let (Some(last), Some(first)) = (line.nodes.pop(), line.nodes.first_mut()) {
        first.h_in = if last.h_in == last.p { first.p } else { last.h_in };
    }
    line.closed = true;
    line
}
