//! The waist with its darts: drawn so that it runs without a kink once they are closed.

use kurbo::{Point, Vec2};

use super::{Half, NEAR, SkirtError, arrives, bow, chain_over, first, last, leaves, right};
use crate::made::curve::{along, part, solved};
use crate::measure::length;
use crate::shape::{Line, Node, SAME};
use crate::split::crossings;

/// A dart to be drawn: the middle of its mouth, which way it points from the tip up, how long it is and how
/// wide.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Dart {
    pub middle: Point,
    pub up: Vec2,
    pub deep: f64,
    pub width: f64,
    /// Its legs come to the tip along its middle, as a seam does that goes on there.
    pub curved: bool,
}

impl Dart {
    pub fn to(middle: Point, tip: Point, width: f64) -> Self {
        Self { middle, up: (middle - tip).normalize(), deep: middle.distance(tip), width, curved: false }
    }

    pub fn tip(&self) -> Point {
        self.middle - self.up * self.deep
    }

    /// The ends of its mouth, and the directions the waist passes them in: square to its legs.
    fn ends(&self) -> [(Point, Vec2); 2] {
        let across = right(self.up) * (0.5 * self.width);
        [-1.0, 1.0].map(|way| {
            let p = self.middle + across * way;
            (p, if self.deep < 1e-4 { right(self.up) } else { right((p - self.tip()).normalize()) })
        })
    }

    fn legs(&self) -> [Line; 2] {
        let ([(a, _), (b, _)], tip) = (self.ends(), self.tip());
        let h = if self.curved && self.deep > 1.0 { self.up * (0.4 * self.deep) } else { Vec2::ZERO };
        let toward = |p: Point| if h == Vec2::ZERO { p } else { p + (tip + 0.6 * (p - tip) - p) * 0.5 };
        let down = Line { nodes: vec![Node::new(a, a, toward(a)), Node::new(tip, tip + h, tip)], closed: false };
        let up = Line { nodes: vec![Node::new(tip, tip, tip + h), Node::new(b, toward(b), b)], closed: false };
        [down, up]
    }
}

/// The stretches of a waist between `darts`, from the centre `a` to the side `b`, each with the direction the
/// waist has there.
pub(super) fn waist(a: (Point, Vec2), darts: &[Dart], b: (Point, Vec2)) -> (Vec<Line>, Vec<[Line; 2]>) {
    let mut from = a;
    let mut parts = vec![];
    for d in darts {
        let [one, two] = d.ends();
        parts.push(bow(from.0, from.1, one.0, one.1));
        from = two;
    }
    parts.push(bow(from.0, from.1, b.0, b.1));
    (parts, darts.iter().map(Dart::legs).collect())
}

impl Half {
    /// The place where `line` meets the waist, with its darts bridged.
    pub(crate) fn on_level(&self, line: &Line) -> Result<Point, SkirtError> {
        crossings(&self.level(), line).into_iter().min_by(|a, b| a.y.total_cmp(&b.y)).ok_or(SkirtError::NoRoom)
    }

    /// The same waist with `darts` instead of its own ones: as wide in their proportions as it takes for the
    /// waist to stay as long as it is once they are closed.
    pub(crate) fn redarted(&self, darts: &[Dart]) -> Result<Self, SkirtError> {
        self.redarted_to(darts, self.sewn(), self.top())
    }

    /// The same for a waist of the length `goal` that begins at `top`.
    pub(super) fn redarted_to(&self, darts: &[Dart], goal: f64, top: Point) -> Result<Self, SkirtError> {
        let level = self.level();
        let weights: f64 = darts.iter().map(|d| d.width).sum();
        if self.taken() < 0.02 && top.distance(self.top()) < NEAR && (length(&level) - goal).abs() < 1e-3 {
            // Nothing to take away: the waist is only divided.
            let mut at = 0.0;
            let mut parts = vec![];
            for d in darts {
                let near = level.nearest(d.middle).ok_or(SkirtError::NoRoom)?;
                let to = (0..near.seg).map(|k| crate::measure::segment_length(&level, k)).sum::<f64>() + level.into_segment(&near);
                parts.push(part(&level, at, to));
                at = to;
            }
            parts.push(part(&level, at, length(&level)));
            let legs = darts.iter().map(|d| Dart { width: 0.0, curved: false, ..*d }.legs()).collect();
            return Ok(Self { waist: parts, legs, ..self.clone() });
        }
        if weights < SAME {
            return Err(SkirtError::DartsTooSmall);
        }
        let ends = [(top, if top.distance(self.top()) < NEAR { leaves(&level) } else { Vec2::new(1.0, 0.0) }), (last(&level), arrives(&level))];
        let made = |s: f64| {
            let all: Vec<Dart> = darts.iter().map(|d| Dart { width: d.width * s, ..*d }).collect();
            waist(ends[0], &all, ends[1])
        };
        let far = |s: f64| goal - made(s).0.iter().map(length).sum::<f64>();
        let s = solved(0.0, 0.8 * length(&level) / weights, far).ok_or(SkirtError::DartsTooSmall)?;
        let (waist, legs) = made(s);
        Ok(Self { waist, legs, ..self.clone() })
    }

    /// The darts it has, as they can be drawn anew.
    pub(super) fn darts(&self) -> Vec<Dart> {
        let one = |[a, b]: &[Line; 2]| {
            let middle = first(a).midpoint(last(b));
            Dart::to(middle, last(a), first(a).distance(last(b)))
        };
        self.legs.iter().map(one).collect()
    }

    /// The waist without its darts, straight across them.
    pub(crate) fn filled(&self) -> Self {
        Self { waist: vec![chain_over(&self.waist)], legs: vec![], ..self.clone() }
    }

    /// The place at the height of the hip, `share` of the way from the centre to the side, and the one on the
    /// hem as far along: a line through both divides the skirt there. `up` is how far above the hem the hip is.
    pub(super) fn cut_at(&self, share: f64, up: f64) -> [Point; 2] {
        let hip = along(&self.side, length(&self.side) - up);
        let centre = Point::new(first(&self.centre).x, first(&self.centre).y - up);
        [centre.lerp(hip, share), along(&self.hem, (1.0 - share) * length(&self.hem))]
    }
}

/// The line through `hip` and `hem` run on over the waist.
pub(super) fn run_up([hip, hem]: [Point; 2]) -> Line {
    let up = (hip - hem).normalize();
    Line::polyline([hem, hip + up * 80.0])
}
