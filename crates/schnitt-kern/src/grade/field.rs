//! What lies on a piece goes along with its outline: the nearer to an edge, the more as that edge does.
//! The displacement inside is the one of the outline, weighed with mean value coordinates.

use kurbo::{ParamCurve, Point, Vec2};

use super::anatomy::at;
use crate::shape::{Line, Node};

/// How many places of each curve are taken.
const PLACES: u32 = 12;
/// So near to the outline a point lies on it (cm).
const ON_EDGE: f64 = 0.05;
/// Shorter lines are signs that keep their size, such as buttonholes (cm).
const SIGN: f64 = 4.0;

/// How the ground of a piece moves when its outline becomes another one with the same points.
pub(super) struct Field<'a> {
    old: &'a Line,
    new: &'a Line,
    edge: Vec<(Point, Vec2)>,
}

impl<'a> Field<'a> {
    pub fn new(old: &'a Line, new: &'a Line) -> Self {
        let mut edge = vec![];
        for (a, b) in old.iter_segments().zip(new.iter_segments()) {
            let places = if a.p1 == a.p0 && a.p2 == a.p3 { 1 } else { PLACES };
            for k in 0..places {
                let t = f64::from(k) / f64::from(places);
                edge.push((a.eval(t), b.eval(t) - a.eval(t)));
            }
        }
        Self { old, new, edge }
    }

    /// Where the point `p` goes.
    pub fn by(&self, p: Point) -> Vec2 {
        if let Some(near) = self.old.nearest(p).filter(|n| n.distance < ON_EDGE)
            && let (Some(a), Some(b)) = (self.old.segment(near.seg), self.new.segment(near.seg))
        {
            let place = |c: &kurbo::CubicBez| if c.p1 == c.p0 && c.p2 == c.p3 { c.p0.lerp(c.p3, near.t) } else { c.eval(near.t) };
            return place(&b) - place(&a);
        }
        let n = self.edge.len();
        let half = |i: usize| {
            let (u, v) = (self.edge[i % n].0 - p, self.edge[(i + 1) % n].0 - p);
            (0.5 * u.cross(v).atan2(u.dot(v))).tan()
        };
        let (mut sum, mut weights) = (Vec2::ZERO, 0.0);
        for (i, (at, by)) in self.edge.iter().enumerate() {
            let w = (half(i + n - 1) + half(i)) / at.distance(p).max(1e-9);
            sum += *by * w;
            weights += w;
        }
        if weights.abs() < 1e-12 { Vec2::ZERO } else { sum / weights }
    }

    /// A line on the piece. One that is closed, or a short sign, keeps its size when `rigid`, unless it
    /// touches the edge.
    pub fn line(&self, line: &Line, rigid: bool) -> Line {
        let touches = |p: Point| self.old.nearest(p).is_none_or(|n| n.distance < 0.3);
        let small = line.closed || crate::measure::length(line) < SIGN;
        if rigid && small && !line.nodes.iter().any(|n| touches(n.p)) {
            let middle = line.nodes.iter().fold(Vec2::ZERO, |sum, n| sum + n.p.to_vec2()) / line.nodes.len().max(1) as f64;
            return line.turned(kurbo::Affine::translate(self.by(middle.to_point())));
        }
        let one = |n: &Node| {
            let p = n.p + self.by(n.p);
            let handle = |h: Point| if h == n.p { p } else { h + self.by(h) };
            Node { p, h_in: handle(n.h_in), h_out: handle(n.h_out), ..*n }
        };
        Line { nodes: line.nodes.iter().map(one).collect(), closed: line.closed }
    }
}

/// The place on `new` that is the same share of the way along its seam as `p` is on `old`; a place that is
/// on no seam goes with the piece.
pub(super) fn along(old: &Line, new: &Line, p: Point) -> Point {
    let Some(near) = old.nearest(p).filter(|n| n.distance < 0.5) else { return p + Field::new(old, new).by(p) };
    let n = old.nodes.len().max(1);
    let before = crate::measure::seams(old);
    let holds = |s: &&crate::measure::Seam| {
        let count = if s.to > s.from { s.to - s.from } else { s.to + n - s.from };
        (near.seg + n - s.from) % n < count
    };
    let Some(seam) = before.iter().find(holds) else { return p };
    let into: f64 = (0..(near.seg + n - seam.from) % n).map(|k| crate::measure::segment_length(old, (seam.from + k) % n)).sum::<f64>();
    let share = (into + old.into_segment(&near)) / seam.length.max(1e-9);
    let after = crate::measure::Seam { start: at(new, seam.from), end: at(new, seam.to), ..*seam };
    let long = crate::measure::length(&crate::measure::seam_line(new, &after));
    crate::measure::place_on(new, &after, share * long) + (p - near.p)
}
