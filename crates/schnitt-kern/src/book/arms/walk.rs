//! Seams as somebody sees them: a stretch of an outline whose parts belong together, even where a dart or a
//! point that was set divides it. What a click leaves open is read from the neighbours.

use kurbo::{Affine, ParamCurve, ParamCurveNearest, Point, Vec2};

use crate::cut::{Amount, Cut, Side};
use crate::lay_on::run::{at, between, long};
use crate::measure::{Seam, directions, seam_line};
use crate::over::{Seams, over};
use crate::points::ON_LINE;
use crate::shape::{Line, Node, Piece, STRAIGHT, backwards};

/// A bend up to this many degrees is within one seam: in an armhole or a cap, and down a side.
pub const CURVE: f64 = 30.0;
pub const SIDE: f64 = 42.0;

/// The seams `first` to `last` of an outline, in its own order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stretch {
    pub first: usize,
    pub last: usize,
    n: usize,
}

impl Stretch {
    pub fn seams(self) -> impl Iterator<Item = usize> {
        (0..=(self.last + self.n - self.first) % self.n).map(move |k| (self.first + k) % self.n)
    }

    pub fn has(self, i: usize) -> bool {
        self.seams().any(|k| k == i)
    }

    /// The seam before it, or after it.
    pub fn beside(self, after: bool) -> usize {
        if after { (self.last + 1) % self.n } else { (self.first + self.n - 1) % self.n }
    }
}

/// An outline with its seams.
pub struct Edge<'a> {
    pub line: &'a Line,
    pub at: Seams,
}

impl<'a> Edge<'a> {
    pub fn of(line: &'a Line) -> Self {
        Self { line, at: Seams::of(line) }
    }

    fn seam(&self, i: usize) -> Option<&Seam> {
        self.at.all.get(i)
    }

    /// The seam `i` with all that goes on from it with bends of less than `most` degrees, across darts too.
    pub fn whole(&self, i: usize, most: f64) -> Stretch {
        self.going(i, most, &[true, false], |_| true)
    }

    /// The same, but only on after the seam (true) or before it (false).
    pub fn towards(&self, i: usize, most: f64, ways: &[bool]) -> Stretch {
        self.going(i, most, ways, |_| true)
    }

    /// The same as [`Self::whole`], but it goes on only over seams that `goes` says yes to.
    pub fn whole_while(&self, i: usize, most: f64, goes: impl Fn(&Seam) -> bool) -> Stretch {
        self.going(i, most, &[true, false], goes)
    }

    fn going(&self, i: usize, most: f64, ways: &[bool], goes: impl Fn(&Seam) -> bool) -> Stretch {
        let n = self.at.all.len().max(1);
        let mut s = Stretch { first: i, last: i, n };
        for after in ways.iter().copied() {
            loop {
                let end = if after { s.last } else { s.first };
                let next = s.beside(after);
                let far = match self.at.beyond(end, after) {
                    Some((_, far)) if over(self.line, end).is_some_and(|o| o.seams.contains(&far)) => far,
                    _ if s.has(next)
                        || self.at.is_leg(next)
                        || self.at.is_leg(end)
                        || self.bend(end, after) > most
                        || !self.seam(next).is_some_and(&goes) =>
                    {
                        break;
                    }
                    _ => next,
                };
                if s.has(far) {
                    break;
                }
                if after { s.last = far } else { s.first = far }
            }
        }
        s
    }

    /// How much the outline bends where seam `i` ends or starts (degrees).
    fn bend(&self, i: usize, after: bool) -> f64 {
        let Some(node) = self.seam(i).map(|s| if after { s.to } else { s.from }) else { return 180.0 };
        match directions(self.line, node) {
            (Some(a), Some(b)) => a.cross(b).atan2(a.dot(b)).abs().to_degrees(),
            _ => 180.0,
        }
    }

    /// The stretch as an open line, with the darts in it as they are.
    pub fn run(&self, s: Stretch) -> Line {
        let ends = self.seam(s.first).zip(self.seam(s.last));
        ends.map_or_else(|| Line { nodes: vec![], closed: false }, |(a, b)| between(self.line, a.from, b.to))
    }

    /// How long it is once its darts are closed.
    pub fn long(&self, s: Stretch) -> f64 {
        s.seams().filter(|i| !self.at.is_leg(*i)).filter_map(|i| self.seam(i)).map(|s| s.length).sum()
    }

    /// The tips of the darts within the stretch.
    pub fn darts(&self, s: Stretch) -> Vec<Point> {
        self.at.darts.iter().filter(|d| s.has(d.corner)).map(|d| d.tip).collect()
    }

    /// The number of the seam that `p` lies on.
    pub fn at(&self, p: Point) -> Option<usize> {
        let far = |s: &Seam| seam_line(self.line, s).nearest(p).map_or(f64::INFINITY, |n| n.distance);
        (0..self.at.all.len()).min_by(|a, b| {
            let of = |i: &usize| self.seam(*i).map_or(f64::INFINITY, far);
            of(a).total_cmp(&of(b))
        })
    }
}

/// How far the area between a line and its chord lies out of the piece (cm on average; less than 0 for in).
pub fn bulge(run: &Line, outline: &Line) -> f64 {
    let (Some(a), Some(b)) = (run.nodes.first(), run.nodes.last()) else { return 0.0 };
    let area = Line { closed: true, ..run.clone() }.signed_area();
    area * outline.signed_area().signum() / a.p.distance(b.p).max(1e-6)
}

/// How far a line runs off its chord on the side where `towards` lies, on average (cm).
pub fn hollow(run: &Line, towards: Point) -> f64 {
    let (Some(a), Some(b)) = (run.nodes.first(), run.nodes.last()) else { return 0.0 };
    let v = b.p - a.p;
    let sense = v.cross(towards - a.p).signum();
    let whole = long(run);
    let depth = |k: i32| at(run, whole * f64::from(k) / 40.0).map_or(0.0, |p| (sense * v.cross(p - a.p) / v.hypot().max(1e-6)).max(0.0));
    (1..40).map(depth).sum::<f64>() / 40.0
}

/// How far `p` is along `line` from its start, when it lies on it.
pub fn along(line: &Line, p: Point) -> Option<f64> {
    line.nearest(p).filter(|n| n.distance < 0.3).map(|_| crate::lay_on::run::far_along(line, p))
}

/// A dart of a piece turned into another edge.
pub struct Shifted {
    pub piece: Piece,
    cut: Cut,
    side: Side,
    by: Affine,
    old: Line,
    turned: crate::cut::Turned,
}

impl Shifted {
    /// The dart with its tip at `tip` closed and opened at `to` instead. The part at `stays` stays.
    pub fn of(given: &Piece, tip: Point, to: Point, stays: Point, amount: Amount) -> Option<Self> {
        let cut = Cut::plan(given, to, tip, ON_LINE).ok()?;
        let side = if cut.contains(Side::A, stays.lerp(tip, 0.02)) { Side::B } else { Side::A };
        let dart = cut.dart(side)?;
        let angle = cut.angle_for(amount, side).ok()?.min(dart.angle);
        let turned = cut.turn(side, angle);
        let piece =
            Piece { outline: turned.outline.clone(), inner: turned.inner.iter().filter(|i| i.from.is_some()).map(|i| i.line.clone()).collect() };
        let sound = !crate::shape::crosses_itself(&piece.outline);
        sound.then(|| Self { piece, side, by: turned.by, old: given.outline.clone(), turned, cut })
    }

    /// Where a point of the old edge lies now.
    pub fn moved(&self, p: Point) -> Point {
        let far = |side: Side| self.cut.region(side).segments().map(|s| s.nearest(p, 1e-9).distance_sq).fold(f64::INFINITY, f64::min);
        if far(self.side) < far(self.side.other()) { self.by * p } else { p }
    }

    /// Where a place of the new edge was before.
    pub fn back(&self, p: Point) -> Point {
        self.turned.back(&self.old, p)
    }

    /// The two parts of the piece as they were, and how each moved.
    pub fn parts(&self) -> Vec<(Line, Affine)> {
        [Side::A, Side::B].map(|s| (closed(self.cut.region(s)), if s == self.side { self.by } else { Affine::IDENTITY })).to_vec()
    }

    pub fn turned(&self) -> &crate::cut::Turned {
        &self.turned
    }

    pub fn start(&self) -> Point {
        self.cut.start()
    }

    pub fn opening(&self) -> f64 {
        self.start().distance(self.by * self.start())
    }
}

/// A closed path as a line.
fn closed(path: &kurbo::BezPath) -> Line {
    let nodes = path.segments().map(|s| s.to_cubic()).flat_map(|c| [Node::new(c.p0, c.p0, c.p1), Node::new(c.p3, c.p2, c.p3)]);
    Line { nodes: nodes.collect(), closed: true }.without_doubles()
}

/// For each segment of `new` the one of the outline `old` it takes the place of: `runs` pairs the parts of
/// the new edge with those of the old one, each in the same direction.
pub fn origins(new: &Line, old: &Line, runs: &[(&Line, &Line)]) -> Vec<Option<usize>> {
    let runs: Vec<_> = runs.iter().filter(|(a, _)| a.segments() > 0).collect();
    let one = |i: usize| {
        let p = new.segment(i)?.eval(0.5);
        let far = |l: &Line| l.nearest(p).map_or(f64::INFINITY, |n| n.distance);
        let (now, was) = runs.iter().min_by(|a, b| far(a.0).total_cmp(&far(b.0)))?;
        let part = crate::lay_on::run::far_along(now, p) / long(now).max(1e-9);
        Some(old.nearest(at(was, part * long(was))?)?.seg)
    };
    (0..new.segments()).map(one).collect()
}

/// The segments of `old` that those of `new` lie on, each brought to it by one of `back`.
pub fn lying(new: &Line, old: &Line, back: &[&dyn Fn(Point) -> Point]) -> Vec<Option<usize>> {
    let one = |i: usize| {
        let s = new.segment(i)?;
        let on = |back: &&dyn Fn(Point) -> Point| {
            let near = [0.3, 0.5, 0.7].map(|t| old.nearest(back(s.eval(t))));
            near.iter().all(|n| n.as_ref().is_some_and(|n| n.distance < STRAIGHT)).then(|| near[1].as_ref().map(|n| n.seg))?
        };
        back.iter().find_map(on)
    };
    (0..new.segments()).map(one).collect()
}

/// `line` so that it starts at the end nearer to `p`.
pub fn from_end(line: Line, p: Point) -> Line {
    let near = |n: Option<&Node>| n.map_or(f64::INFINITY, |n| n.p.distance(p));
    if near(line.nodes.last()) < near(line.nodes.first()) { backwards(&line) } else { line }
}

pub fn way(line: &Line) -> Vec2 {
    let ends = line.nodes.first().zip(line.nodes.last());
    ends.map_or(Vec2::ZERO, |(a, b)| (b.p - a.p).normalize())
}
