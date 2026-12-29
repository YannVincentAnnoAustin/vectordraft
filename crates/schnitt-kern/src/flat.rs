//! A piece whose darts all end at one point, laid flat with its opening at another place: every dart is
//! closed, and what they took up opens there, all of it at once. This is how a front is drawn on with the
//! waist dart closed and the bust dart open, or the other way round.
//!
//! Places on the edge are told by how far along it they are with the darts closed: that stays the same
//! wherever the piece opens. The outline turns from x to y.

use kurbo::{Affine, Point, Shape, Vec2};

use crate::closed::ClosedError;
use crate::cut::leg;
use crate::lay_on::run::{between, chain, cut, long};
use crate::shape::{Line, Node, SAME};

/// A place this near to the end of a stretch is that end (cm).
const AT: f64 = 1e-6;

/// The edge of a piece between its darts.
#[derive(Clone, Debug)]
pub struct Cone {
    tip: Point,
    /// The edge from dart to dart, without their legs.
    sectors: Vec<Line>,
    /// How the sector after each one turns to close the dart between them, and how wide that dart is.
    closes: Vec<(Affine, f64)>,
    /// How far the first point of the outline is along the first sector.
    before: f64,
    whole: f64,
}

/// The piece with one opening. The parts lie around the tip.
#[derive(Clone, Debug)]
pub struct Flat {
    /// The edge from one side of the opening all around to the other one.
    pub edge: Line,
    pub tip: Point,
    /// How wide it is open at the tip (radians).
    pub angle: f64,
    /// The parts as they were on the piece, and how each of them moved.
    pub parts: Vec<(Line, Affine)>,
    /// Where darts were closed (cm along the edge).
    pub joints: Vec<f64>,
    pub at: f64,
    pub whole: f64,
}

fn closing(back: Vec2, out: Vec2, tip: Point) -> (Affine, f64) {
    let angle = out.cross(back).atan2(out.dot(back));
    (Affine::rotate_about(angle, tip), angle.abs())
}

impl Cone {
    /// The piece `outline` with the darts that end at `tip`.
    pub fn of(outline: &Line, tip: Point) -> Result<Self, ClosedError> {
        let n = outline.nodes.len();
        let visits: Vec<usize> = (0..n).filter(|i| outline.nodes.get(*i).is_some_and(|k| k.p.distance(tip) < SAME)).collect();
        if visits.is_empty() || !outline.closed || outline.signed_area() <= 0.0 {
            return Err(ClosedError::NoDart);
        }
        let ends: Vec<_> = visits.iter().map(|i| (leg(outline, *i, true), leg(outline, *i, false))).collect();
        let closes = ends.iter().map(|(a, b)| closing(a.end - tip, b.end - tip, tip));
        let count = visits.len();
        let (mut sectors, mut before) = (vec![], 0.0);
        // The first sector is the one that runs over the first point.
        for k in 0..count {
            let last = (k + count - 1) % count;
            let (Some(from), Some(to), Some(a), Some(b)) = (visits.get(last), visits.get(k), ends.get(last), ends.get(k)) else { continue };
            let (from, to) = ((from + a.1.points) % n, (to + n - b.0.points) % n);
            let sector = between(outline, from, to);
            if sector.nodes.len() < 2 {
                return Err(ClosedError::NotAlike);
            }
            if k == 0 && from != 0 {
                before = if from <= to { return Err(ClosedError::NotAlike) } else { long(&between(outline, from, 0)) };
            }
            sectors.push(sector);
        }
        let whole = sectors.iter().map(long).sum();
        Ok(Self { tip, sectors, closes: closes.collect(), before, whole })
    }

    /// The length of the edge with the darts closed.
    pub fn whole(&self) -> f64 {
        self.whole
    }

    /// How far along the edge its place nearest to `p` is.
    pub fn place(&self, p: Point) -> f64 {
        let far = |l: &Line| l.nearest(p).map_or(f64::INFINITY, |n| n.distance);
        let mut from = 0.0;
        let mut best = (f64::INFINITY, 0.0);
        for s in &self.sectors {
            if far(s) < best.0 - AT {
                best = (far(s), from + crate::lay_on::run::far_along(s, p));
            }
            from += long(s);
        }
        (best.1 - self.before).rem_euclid(self.whole)
    }

    /// Where the darts are.
    pub fn darts(&self) -> Vec<(f64, f64)> {
        let mut from = -self.before;
        let one = |(s, c): (&Line, &(Affine, f64))| {
            from += long(s);
            (from.rem_euclid(self.whole), c.1)
        };
        self.sectors.iter().zip(&self.closes).map(one).collect()
    }

    /// Close all darts and open the piece `at` this place of its edge. The part with the place `hold` stays.
    pub fn open(&self, at: f64, hold: f64) -> Option<Flat> {
        let count = self.sectors.len();
        let start = (at + self.before).rem_euclid(self.whole);
        let (mut s, mut left) = (0, start);
        while s + 1 < count && left > long(self.sectors.get(s)?) - AT {
            left -= long(self.sectors.get(s)?);
            s += 1;
        }
        let first = self.sectors.get(s)?;
        let [a, b] = cut(first, left.clamp(0.0, long(first)))?;
        let mut order = vec![(b, Affine::IDENTITY)];
        let mut by = Affine::IDENTITY;
        for k in 1..=count {
            by *= self.closes.get((s + k - 1) % count)?.0;
            let line = if k == count { a.clone() } else { self.sectors.get((s + k) % count)?.clone() };
            order.push((line, by));
        }
        // A place between two parts opens there: the empty one falls away.
        order.retain(|(l, _)| long(l) > AT);
        let held = (hold - at).rem_euclid(self.whole);
        let mut far = 0.0;
        let mut joints = vec![];
        let mut home = None;
        for (l, by) in &order {
            far += long(l);
            if home.is_none() && held < far + AT {
                home = Some(by.inverse());
            }
            joints.push(far);
        }
        joints.pop();
        let home = home?;
        let region = |l: &Line| {
            let mut nodes = l.nodes.clone();
            nodes.push(Node::corner(self.tip));
            Line { nodes, closed: true }
        };
        let parts = order.iter().map(|(l, by)| (region(l), home * *by)).collect();
        let lines: Vec<Line> = order.iter().map(|(l, by)| l.turned(home * *by)).collect();
        let edge = chain(&lines.iter().collect::<Vec<_>>());
        let angle = self.closes.iter().map(|c| c.1).sum();
        Some(Flat { whole: long(&edge), edge, tip: self.tip, angle, parts, joints, at })
    }
}

impl Flat {
    /// How far along [`Self::edge`] the place `at` is; the opening itself is its start, or its end with `last`.
    pub fn along(&self, at: f64, last: bool) -> f64 {
        let cm = (at - self.at).rem_euclid(self.whole);
        let near = cm < 1e-5 || cm > self.whole - 1e-5;
        if !near {
            cm
        } else if last {
            self.whole
        } else {
            0.0
        }
    }

    /// The edge from one place on to another. None over the opening.
    pub fn arc(&self, from: f64, to: f64) -> Option<Line> {
        crate::lay_on::run::part(&self.edge, self.along(from, false), self.along(to, true))
            .filter(|_| self.along(from, false) <= self.along(to, true))
    }

    pub fn at(&self, place: f64) -> Option<Point> {
        crate::lay_on::run::at(&self.edge, self.along(place, false))
    }

    /// The parts of `region`, which moves by `by`, as they were on the piece and how each of them moves in all.
    pub fn refined(&self, region: &Line, by: Affine) -> Vec<(Line, Affine)> {
        let mut all = vec![region.clone()];
        for cm in &self.joints {
            let Some(on) = crate::lay_on::run::at(&self.edge, *cm) else { continue };
            let way = (on - self.tip).normalize();
            let ray = Line::polyline([self.tip - way * 0.5, on + way * 0.5]);
            all = all.into_iter().flat_map(|l| divided(l, &ray)).collect();
        }
        let of = |l: Line| {
            let p = crate::shape::roomy(&l, l.to_path().bounding_box().center());
            let on = |(part, m): &&(Line, Affine)| crate::shape::inside(&part.turned(*m).to_path(), p);
            let m = self
                .parts
                .iter()
                .find(on)
                .or_else(|| self.parts.iter().min_by(|a, b| near(a, p).total_cmp(&near(b, p))))
                .map_or(Affine::IDENTITY, |x| x.1);
            (l.turned(m.inverse()), by * m)
        };
        all.into_iter().map(of).collect()
    }
}

pub(crate) fn near((part, m): &(Line, Affine), p: Point) -> f64 {
    part.turned(*m).nearest(p).map_or(f64::INFINITY, |n| n.distance)
}

/// Both sides of `region` when `ray` runs over it, else the region. A ray that ends just on a corner may be
/// told to miss it, so it is tried beside the corner as well.
pub(crate) fn divided(region: Line, ray: &Line) -> Vec<Line> {
    let from = ray.nodes.first().map_or(Point::ZERO, |n| n.p);
    let whole = crate::shape::Piece { outline: region, inner: vec![] };
    let halves = [0.0, 2e-4, -2e-4].into_iter().find_map(|turn| {
        let line = crate::split::trimmed(&whole.outline, &ray.turned(Affine::rotate_about(turn, from)), 1e-3)?;
        crate::split::split(&whole, &line, 1e-3).ok()
    });
    halves.map_or_else(|| vec![whole.outline], |h| h.map(|h| h.piece.outline).into())
}
