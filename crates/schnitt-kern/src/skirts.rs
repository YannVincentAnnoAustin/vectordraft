//! Skirts: the block from measures, and what is made of a skirt that is there. Whatever piece the waist was
//! clicked on is read as a [`Half`] in a frame of its own, its centre straight down on the left and the
//! waist at the top, changed there edge by edge, and brought back.

use kurbo::{Affine, Point, Vec2};

use crate::made::curve::{along, chain, closed, part, solved};
use crate::measure::{directions, length};
use crate::shape::{Line, Node, backwards};

mod block;
mod fit;
mod flare;
mod gores;
mod high;
mod kilt;
mod read;
mod tulip;
mod vent;
pub(crate) mod waist;
mod wrap;
mod yoke;

pub use block::{Block, BlockMeasures, block};
pub use fit::{Figure, Hem, fitted, hemmed, lengthened};
pub use flare::{Flared, Opened, Opening, flared, gathered};
pub use gores::{Godets, godet, gores, seams_at};
pub use high::{Top, cut_across, panel_raised, raised};
pub use kilt::{Kilt, KiltMeasures, kilt};
pub use read::{Changed, Moves, Read, read};
pub use tulip::tulip;
pub use vent::{Lining, Vent, back_lining, vented};
pub use wrap::{Edge, draped, whole, wrapped};
pub use yoke::{parted, smoothed_away};

/// Lengths this much apart are the same (cm).
const NEAR: f64 = 1e-6;
/// An edge that is swung out by less than this goes over into its upper part without a corner (radians).
const EASED: f64 = 0.17;

/// Why a skirt can't be made (a sentence for the person at the window).
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SkirtError {
    #[error("Click the waist of a skirt")]
    NoWaist,
    #[error("The centre of the skirt must be a straight seam")]
    NoCentre,
    #[error("A dart at the waist can't be closed")]
    DartStays,
    #[error("The waist is wider than the hip")]
    WaistTooWide,
    #[error("These measures leave no room for the piece")]
    NoRoom,
    #[error("The darts are too small for this")]
    DartsTooSmall,
    #[error("The front skirt has no dart to close")]
    NoDart,
    #[error("The overlap is wider than the front skirt")]
    OverlapTooWide,
    #[error(transparent)]
    Pleats(#[from] crate::pleats::PleatError),
}

/// What an edge of a skirt is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Waist,
    Leg,
    Side,
    Hem,
    Centre,
}

/// Half a skirt, or one of its panels. Its edges follow each other from the centre along the waist, down the
/// side, back along the hem and up the centre.
#[derive(Clone, Debug, PartialEq)]
pub struct Half {
    /// The stretches of the waist between the darts, one more than there are darts.
    pub waist: Vec<Line>,
    /// For each dart its leg down to the tip and the one up again.
    pub legs: Vec<[Line; 2]>,
    pub side: Line,
    pub hem: Line,
    pub centre: Line,
}

impl Half {
    /// Its edges in their order.
    pub fn edges(&self) -> Vec<(Role, &Line)> {
        let mut out = vec![];
        let mut legs = self.legs.iter();
        for part in &self.waist {
            out.push((Role::Waist, part));
            out.extend(legs.next().into_iter().flatten().map(|l| (Role::Leg, l)));
        }
        out.extend([(Role::Side, &self.side), (Role::Hem, &self.hem), (Role::Centre, &self.centre)]);
        out
    }

    pub fn outline(&self) -> Line {
        closed(&self.edges().into_iter().map(|(_, l)| l).filter(|l| length(l) > NEAR).cloned().collect::<Vec<_>>())
    }

    /// The length of the waist with its darts closed.
    pub fn sewn(&self) -> f64 {
        self.waist.iter().map(length).sum()
    }

    /// The waist as one line, straight across the darts.
    pub fn level(&self) -> Line {
        chain_over(&self.waist)
    }

    /// How wide the open darts are together.
    pub fn taken(&self) -> f64 {
        self.legs.iter().map(mouth).fold(0.0, |a, b| a + b)
    }

    pub fn top(&self) -> Point {
        self.waist.first().map_or(Point::ORIGIN, first)
    }

    /// The upper and the lower end of the side seam.
    pub fn sides(&self) -> [Point; 2] {
        [first(&self.side), last(&self.side)]
    }

    /// How wide it is `up` above the hem, measured along the side seam.
    pub fn width(&self, up: f64) -> f64 {
        along(&self.side, length(&self.side) - up).x - self.top().x
    }

    #[must_use]
    pub fn turned(&self, by: Affine) -> Self {
        Self {
            waist: self.waist.iter().map(|l| l.turned(by)).collect(),
            legs: self.legs.iter().map(|[a, b]| [a.turned(by), b.turned(by)]).collect(),
            side: self.side.turned(by),
            hem: self.hem.turned(by),
            centre: self.centre.turned(by),
        }
    }

    /// Without the darts that are closed: the waist runs on over them.
    #[must_use]
    pub fn settled(mut self) -> Self {
        let mut waist: Vec<Line> = vec![];
        let mut legs = vec![];
        let mut open = self.legs.into_iter();
        let mut join = false;
        for part in self.waist {
            match waist.last_mut().filter(|_| join) {
                Some(before) => *before = run_on(before, &part),
                None => waist.push(part),
            }
            let Some(l) = open.next() else { break };
            join = mouth(&l) < 1e-3;
            if !join {
                legs.push(l);
            }
        }
        (self.waist, self.legs) = (waist, legs);
        self
    }

    /// The side seam swung out by `out` at the hem, from `up` above it on, with the hem that goes with it.
    pub fn with_side_out(&self, up: f64, out: f64) -> Result<Self, SkirtError> {
        if out.abs() < NEAR {
            return Ok(self.clone());
        }
        let (side, arc) = swung(&self.side, up, out)?;
        Ok(Self { side, hem: chain(&[backwards(&arc), self.hem.clone()]), ..self.clone() })
    }

    /// The same at the centre, which is a seam then.
    pub fn with_centre_out(&self, up: f64, out: f64) -> Result<Self, SkirtError> {
        if out.abs() < NEAR {
            return Ok(self.clone());
        }
        let (centre, arc) = swung(&backwards(&self.centre), up, -out)?;
        Ok(Self { centre: backwards(&centre), hem: chain(&[self.hem.clone(), arc]), ..self.clone() })
    }
}

fn mouth([a, b]: &[Line; 2]) -> f64 {
    first(a).distance(last(b))
}

/// The start and the end of an open line.
pub(crate) fn first(line: &Line) -> Point {
    line.nodes.first().map_or(Point::ORIGIN, |n| n.p)
}

pub(crate) fn last(line: &Line) -> Point {
    line.nodes.last().map_or(Point::ORIGIN, |n| n.p)
}

/// The direction a line leaves its start in, and the one it arrives in at its end.
pub(crate) fn leaves(line: &Line) -> Vec2 {
    directions(line, 0).1.unwrap_or(Vec2::new(1.0, 0.0))
}

pub(crate) fn arrives(line: &Line) -> Vec2 {
    directions(line, line.nodes.len().saturating_sub(1)).0.unwrap_or(Vec2::new(1.0, 0.0))
}

/// Square to `v`: to the right of what points up the page.
fn right(v: Vec2) -> Vec2 {
    Vec2::new(-v.y, v.x)
}

/// Lines that follow each other, joined by a straight stretch where they don't meet.
fn chain_over(lines: &[Line]) -> Line {
    let mut nodes: Vec<Node> = vec![];
    for l in lines {
        if nodes.last().is_some_and(|n| n.p.distance(first(l)) < 1e-3) {
            nodes = chain(&[Line { nodes, closed: false }, l.clone()]).nodes;
        } else {
            nodes.extend_from_slice(&l.nodes);
        }
    }
    Line { nodes, closed: false }
}

/// The curve from `a`, which it leaves along `out`, to `b`, where it arrives along `into`: an arc where the
/// two directions allow it.
pub(crate) fn bow(a: Point, out: Vec2, b: Point, into: Vec2) -> Line {
    let (out, into) = (out.normalize(), into.normalize());
    let turn = out.cross(into).atan2(out.dot(into)).abs();
    let chord = b - a;
    let k = if turn < 1e-3 { 1.0 / 3.0 } else { 2.0 / 3.0 * (0.25 * turn).tan() / (0.5 * turn).sin() };
    if out.cross(chord).abs() < 1e-9 && into.cross(chord).abs() < 1e-9 {
        return Line::polyline([a, b]);
    }
    let h = k * chord.hypot();
    Line { nodes: vec![Node::new(a, a, a + out * h), Node::new(b, b - into * h, b)], closed: false }
}

/// A smooth line from `start` through `places`, each with the direction it is passed in, to `end`.
pub(crate) fn through(places: &[(Point, Vec2)]) -> Line {
    let parts: Vec<Line> = places.windows(2).filter_map(|w| Some(bow(w.first()?.0, w.first()?.1, w.last()?.0, w.last()?.1))).collect();
    let mut line = chain(&parts);
    let n = line.nodes.len();
    line.nodes.iter_mut().enumerate().filter(|(i, k)| *i > 0 && i + 1 < n && k.h_in != k.p && k.h_out != k.p).for_each(|(_, k)| k.smooth = true);
    line
}

/// `line`, which runs down to the hem, with its part from `up` above its end on turned so that the end moves
/// by `out` on an arc, to the right of the page when it runs down. And that arc, from the old end to the new.
/// The line stays as long as it was.
fn swung(line: &Line, up: f64, out: f64) -> Result<(Line, Line), SkirtError> {
    let long = length(line);
    if !(up > 0.5 && up < long - 0.5) {
        return Err(SkirtError::NoRoom);
    }
    let (upper, lower) = (part(line, 0.0, long - up), part(line, long - up, long));
    let (z, end) = (last(&upper), last(line));
    let r = z.distance(end);
    let angle = -out / r;
    if r < 0.1 || angle.abs() > 1.4 {
        return Err(SkirtError::NoRoom);
    }
    let from = (end - z).atan2();
    let arc = crate::made::curve::arc(z, r, from, from + angle);
    let turned = lower.turned(Affine::rotate_about(angle, z));
    let upper = if angle.abs() < EASED { eased(&upper, leaves(&turned)) } else { upper };
    Ok((chain(&[upper, turned]), arc))
}

/// `a` and then `b`, which goes on where `a` ends, without a corner between them. Both stay as long.
fn run_on(a: &Line, b: &Line) -> Line {
    let (one, two) = (arrives(a), leaves(b));
    let turn = one.cross(two).atan2(one.dot(two)).abs();
    if !(1e-4..0.6).contains(&turn) {
        return chain(&[a.clone(), b.clone()]);
    }
    let way = (one + two).normalize();
    let (before, after) = (eased(a, way), backwards(&eased(&backwards(b), -way)));
    let at = before.nodes.len().saturating_sub(1);
    let mut line = chain(&[before, after]);
    let smooth = !crate::measure::bends(&line, at);
    line.nodes.iter_mut().skip(at).take(1).for_each(|n| n.smooth = smooth && n.h_in != n.p && n.h_out != n.p);
    line
}

/// `line` arriving in the direction `into`, as long as before. As it was when it can't.
fn eased(line: &Line, into: Vec2) -> Line {
    let long = length(line);
    let n = line.nodes.len();
    let (Some(end), Some(before)) = (line.nodes.last().copied(), n.checked_sub(2).and_then(|i| line.nodes.get(i))) else { return line.clone() };
    let (at, chord) = (end.p, end.p.distance(before.p));
    if end.h_in == end.p {
        return line.clone();
    }
    let old = at.distance(end.h_in);
    // The handle at the end changes its length for it, or else the one at the start does as well.
    let with = |h: f64| {
        let mut l = line.clone();
        l.nodes.iter_mut().skip(n - 1).for_each(|k| k.h_in = at - into * h);
        l
    };
    let from = (before.h_out - before.p, if before.h_out == before.p { into } else { Vec2::ZERO });
    let both = |h: f64| {
        let mut l = with(0.35 * chord);
        l.nodes.iter_mut().skip(n - 2).take(1).for_each(|k| k.h_out = k.p + if from.1 == Vec2::ZERO { from.0.normalize() } else { from.1 } * h);
        l
    };
    let near = |f: &dyn Fn(f64) -> Line, start: f64| {
        let miss = |h: f64| length(&f(h)) - long;
        let steps = (1..=60).flat_map(|k| [f64::from(k), -f64::from(k)]).map(|k| start + k * chord / 100.0);
        let mut spans = steps.filter(|h| *h > 0.05 * chord && *h < 0.8 * chord).map(|h| (start.min(h), start.max(h)));
        let (low, high) = spans.find(|(a, b)| miss(*a) * miss(*b) <= 0.0)?;
        let sign = if miss(high) >= miss(low) { 1.0 } else { -1.0 };
        solved(low, high, |h| sign * miss(h)).map(f)
    };
    near(&with, old).or_else(|| near(&both, before.p.distance(before.h_out).max(0.1 * chord))).unwrap_or_else(|| line.clone())
}
