//! Seams that open darts interrupt: how they run on once the darts are closed.

use kurbo::{Affine, Point, Vec2};

use crate::allowance::{DartAt, darts};
use crate::measure::{Seam, directions, seam_line, seams};
use crate::shape::{Line, Node, SAME};

/// Two seams beside a dart that meet with less of a bend than this once it is closed are one seam.
const SMOOTH: f64 = 20.0 * std::f64::consts::PI / 180.0;
/// Legs that differ by more than this can't be laid on each other (cm).
const STEP: f64 = 1.0;

/// The seams of an outline and the darts among them.
#[derive(Clone, Debug)]
pub struct Seams {
    pub all: Vec<Seam>,
    pub darts: Vec<DartAt>,
}

/// A seam with the parts of it beyond open darts, laid together as they are once the darts are closed.
#[derive(Clone, Debug, PartialEq)]
pub struct Over {
    /// The numbers of its parts among the outline's seams, along the outline.
    pub seams: Vec<usize>,
    /// The whole seam as one open line.
    pub line: Line,
    /// A dart lies at one of its ends and can't be closed, so more of the seam may be beyond it.
    pub blocked: bool,
    /// Every part as it lies on `line`, and how it came there from its place on the piece.
    pub(crate) parts: Vec<(Line, Affine)>,
}

impl Seams {
    pub fn of(outline: &Line) -> Self {
        Self { all: seams(outline), darts: darts(outline) }
    }

    /// Is seam `i` a leg of a dart?
    pub fn is_leg(&self, i: usize) -> bool {
        let n = self.all.len().max(1);
        self.darts.iter().any(|d| d.corner == i || (d.corner + 1) % n == i)
    }

    /// The dart right beside seam `i`, after it when `on`, otherwise before it, and the seam beyond it.
    pub fn beyond(&self, i: usize, on: bool) -> Option<(&DartAt, usize)> {
        let n = self.all.len();
        let dart = self.darts.iter().find(|d| if on { d.corner == (i + 1) % n } else { (d.corner + 2) % n == i })?;
        let next = if on { (i + 3) % n } else { (dart.corner + n - 1) % n };
        (next != i).then_some((dart, next))
    }

    /// The move that closes `dart` and lays the end of its second leg on that of the first one.
    fn close(&self, dart: &DartAt) -> Option<Affine> {
        let mouth = self.all.get(dart.corner)?.start;
        let other = self.all.get((dart.corner + 1) % self.all.len())?.end;
        let (to, from) = (mouth - dart.tip, other - dart.tip);
        let turn = Affine::rotate_about(from.cross(to).atan2(from.dot(to)), dart.tip);
        Some(Affine::translate(mouth - turn * other) * turn)
    }
}

/// Seam number `seam` of `outline` with what is beyond the darts beside it. The part named stays where
/// it is. A dart at a corner ends the seam, as it does once it is closed.
pub fn over(outline: &Line, seam: usize) -> Option<Over> {
    let at = Seams::of(outline);
    let line = |i: usize| at.all.get(i).map(|s| seam_line(outline, s));
    let mut parts = vec![(seam, line(seam)?, Affine::IDENTITY)];
    let mut blocked = false;
    for on in [true, false] {
        loop {
            let (i, last, by) = (if on { parts.last() } else { parts.first() }).cloned()?;
            let Some((dart, next)) = at.beyond(i, on).filter(|(_, next)| !at.is_leg(i) && parts.iter().all(|p| p.0 != *next)) else { break };
            let close = at.close(dart)?;
            let by = by * if on { close } else { close.inverse() };
            let there = line(next)?.turned(by);
            let bend = if on { bend(&last, &there) } else { bend(&there, &last) };
            if at.is_leg(next) || (dart.legs.0 - dart.legs.1).abs() > STEP {
                blocked |= at.is_leg(next) || bend < SMOOTH;
                break;
            }
            if bend > SMOOTH {
                break;
            }
            if on {
                parts.push((next, there, by));
            } else {
                parts.insert(0, (next, there, by));
            }
        }
    }
    let mut nodes: Vec<Node> = vec![];
    for (_, part, _) in &parts {
        match (nodes.last_mut(), part.nodes.first()) {
            // A straight stretch stays exactly straight.
            (Some(last), Some(first)) => last.h_out = if first.h_out == first.p { last.p } else { first.h_out },
            _ => nodes.extend(part.nodes.first()),
        }
        nodes.extend(part.nodes.iter().skip(1));
    }
    let seams = parts.iter().map(|p| p.0).collect();
    Some(Over { seams, line: Line { nodes, closed: false }, blocked, parts: parts.into_iter().map(|(_, line, by)| (line, by)).collect() })
}

impl Over {
    /// The same with the part that ends lowest on the page where it is on the piece (y points down).
    pub fn lowest_stays(mut self) -> Self {
        let low = |l: Option<&Node>| l.map_or(f64::MIN, |n| n.p.y);
        let at_end = low(self.line.nodes.last()) > low(self.line.nodes.first());
        let Some((_, by)) = (if at_end { self.parts.last() } else { self.parts.first() }) else { return self };
        let back = by.inverse();
        self.line = self.line.turned(back);
        for (line, by) in &mut self.parts {
            *line = line.turned(back);
            *by = back * *by;
        }
        self
    }

    /// The place on the piece of a place on `line`.
    pub fn back(&self, p: Point) -> Point {
        let far = |l: &Line| l.nearest(p).map_or(f64::INFINITY, |n| n.distance);
        let part = self.parts.iter().min_by(|a, b| far(&a.0).total_cmp(&far(&b.0)));
        part.map_or(p, |(_, by)| by.inverse() * p)
    }
}

/// How much the line bends where `a` goes over into `b` (radians).
fn bend(a: &Line, b: &Line) -> f64 {
    let end = a.nodes.len().saturating_sub(1);
    let turn = |u: Vec2, v: Vec2| u.cross(v).atan2(u.dot(v)).abs();
    match (directions(a, end).0, directions(b, 0).1) {
        (Some(u), Some(v)) => turn(u, v),
        _ => 0.0,
    }
}

/// How near the closed line `outline` comes to `seam` with the legs of `dart`; 0 where they touch.
pub(crate) fn leg_distance(at: &Seams, dart: &DartAt, seam: &Line) -> f64 {
    let ends = [at.all.get(dart.corner).map(|s| s.start), at.all.get((dart.corner + 1) % at.all.len().max(1)).map(|s| s.end)];
    let places = ends.into_iter().flatten().flat_map(|m| (0..=20).map(move |k| m.lerp(dart.tip, f64::from(k) / 20.0)));
    places.filter_map(|p| seam.nearest(p)).map(|n| if n.distance < SAME { 0.0 } else { n.distance }).fold(f64::INFINITY, f64::min)
}
