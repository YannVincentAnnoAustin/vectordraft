//! One piece of a leg as an open tube: what is above it, the inner seam down, the hem, and the side seam up. It
//! is read from whole trousers and from a leg that was cut off them. The crease runs straight up from the middle
//! of the hem, the side is on the left (cm, y down).

use kurbo::{Affine, ParamCurve, Point, Vec2};

use crate::book::darts::shared::{Base, Res, kept, on_cloth};
use crate::book::shape::legs::Hung;
use crate::book::shape::torso::inner_on;
use crate::book::{Part, Work};
use crate::lay_on::run::{at, chain, cut, end, long, start};
use crate::shape::{Line, SAME, backwards, crosses_itself};
use crate::trousers::Leg;

const NOT_INNER: &str = "Click the inner leg seam, from the crotch down to the hem";
/// How far the hem of a leg without a drawn knee is below its knee (cm).
const KNEE: f64 = 46.0;

pub struct Tube<'a> {
    pub base: Base<'a>,
    /// The number of its piece.
    pub piece: usize,
    /// From the upper end of the side over the top to that of the inner seam.
    pub top: Line,
    /// Down.
    pub inseam: Line,
    /// From the inner seam to the side.
    pub hem: Line,
    /// Down, too.
    pub side: Line,
    /// Where the crotch is, on whole trousers.
    pub crotch: Option<Point>,
    pub knee: Option<f64>,
    /// From the page.
    pub to: Affine,
}

/// Parts of a piece as they were, and how each of them moved.
pub type Moves = Vec<(Line, Affine)>;

impl<'a> Tube<'a> {
    /// The leg whose inner seam was clicked for the ask `i`.
    pub fn of(w: &Work<'a>, i: usize) -> Res<Self> {
        let (t, given) = w.taken(i).ok_or(NOT_INNER)?;
        let base = Base::new(w, t.piece, &[])?;
        if let Ok(leg) = Leg::read(&given.piece, t.seam) {
            let top = chain(&[&leg.waist.line, &leg.centre.line]);
            let (inseam, hem, side) = (leg.inseam.line.clone(), leg.hem.line.clone(), backwards(&leg.side.line));
            let to = leg.home().inverse();
            return Ok(Self { base, piece: t.piece, top, inseam, hem, side, crotch: Some(leg.crotch()), knee: leg.knee(), to });
        }
        Self::cut_off(w, base, t)
    }

    /// The same from a leg that ends below the crotch.
    fn cut_off(w: &Work<'a>, base: Base<'a>, t: &crate::book::Taken) -> Res<Self> {
        let hung = Hung::of(w, t.piece)?;
        let own = hung.view.leg(hung.seam(t)?).map_err(|_| NOT_INNER)?;
        let legs = hung.view.beside_hem(hung.view.first(&own.hem)?)?;
        let far = |l: &Line| start(l).distance(start(&own.line)) + end(l).distance(end(&own.line));
        let other = legs.into_iter().map(|l| l.line).max_by(|a, b| far(a).total_cmp(&far(b))).ok_or(NOT_INNER)?;
        let (inner, outer) = (end(&own.line), end(&other));
        let middle = inner.midpoint(outer);
        let x = (inner - outer).normalize();
        let mut y = Vec2::new(-x.y, x.x);
        if (start(&own.line) - middle).dot(y) > 0.0 {
            y = -y;
        }
        let o = middle.to_vec2();
        let to = Affine::new([x.x, y.x, x.y, y.y, -o.dot(x), -o.dot(y)]);
        let facing = |l: Line, from: Point| {
            let l = l.turned(to);
            if start(&l).distance(from) < end(&l).distance(from) { l } else { backwards(&l) }
        };
        let (inseam, side) = (own.line.turned(to), other.turned(to));
        let top = facing(hung.view.above(&own)?.line, start(&side));
        let hem = facing(own.hem.line.clone(), end(&inseam));
        let ends = end(&top).distance(start(&inseam)) + start(&top).distance(start(&side)) + end(&hem).distance(end(&side));
        let long = -0.5 * (start(&inseam).y + start(&side).y);
        if long < 6.0 || ends > 1e-6 {
            return Err(NOT_INNER.into());
        }
        let level = |l: &Line| {
            let (p, q) = (start(&l.turned(to)), end(&l.turned(to)));
            let near = |p: Point| [&inseam, &side].iter().any(|l| l.nearest(p).is_some_and(|n| n.distance < 0.3));
            let y = 0.5 * (p.y + q.y);
            ((p.y - q.y).abs() < 0.03 * (p.x - q.x).abs() && near(p) && near(q) && y > -0.95 * long && y < -0.3 * long).then_some(y)
        };
        let knee = base.given.piece.inner.iter().find_map(level).unwrap_or(-KNEE.min(0.85 * long));
        Ok(Self { piece: t.piece, base, top, inseam, hem, side, crotch: None, knee: Some(knee), to })
    }

    /// The side seam (0) or the inner one (1), down.
    pub fn seam(&self, i: usize) -> &Line {
        if i == 0 { &self.side } else { &self.inseam }
    }

    /// Where a seam is at the height `y`: how far down along it (cm), and the place.
    pub fn level(&self, i: usize, y: f64) -> Option<(f64, Point)> {
        let seam = self.seam(i);
        let p = crate::book::shape::torso::level(seam, y).filter(|p| seam.nearest(*p).is_some_and(|n| n.distance < 1e-3))?;
        Some((crate::lay_on::run::far_along(seam, p), p))
    }

    /// A line of the common drawing on the page.
    pub fn page(&self, line: &Line) -> Line {
        line.turned(self.to.inverse())
    }

    /// Down along the crease, on the page.
    pub fn down(&self) -> Vec2 {
        self.to.inverse() * Point::new(0.0, 1.0) - self.to.inverse() * Point::ZERO
    }

    /// The new part `name`. `moves` are the parts of the leg on it, as they were, and `fresh` its edges that were none.
    pub fn part(&self, name: &str, outline: &Line, moves: &Moves, fresh: &[&Line]) -> Res<Part> {
        if crosses_itself(outline) {
            return Err(crate::book::NO_ROOM.into());
        }
        let home = self.to.inverse();
        let line = self.page(outline);
        let moves: Moves = moves.iter().map(|(l, m)| (l.turned(home), home * *m * self.to)).collect();
        let ways: Vec<Affine> = moves.iter().map(|m| m.1.inverse()).collect();
        let back = |p: Point| ways.iter().map(|m| *m * p).collect::<Vec<_>>();
        let own = self.base.inner(&self.base.given.piece.outline);
        let on_it = inner_on(own, &moves);
        let lines = on_it.iter().flat_map(|i| on_cloth(&i.line, &line)).map(kept).collect();
        let mut part = self.base.part(name, line, lines, &back);
        let old = &self.base.given.piece.outline;
        let fresh: Vec<Line> = fresh.iter().map(|l| self.page(l)).collect();
        if let Some((_, from)) = &mut part.from {
            for (i, f) in from.iter_mut().enumerate().filter(|(_, f)| f.is_none()) {
                // An edge that was only bent takes the place of the one that it was.
                let Some(p) = part.outline.segment(i).map(|s| s.eval(0.5)) else { continue };
                if fresh.iter().all(|l| l.nearest(p).is_none_or(|n| n.distance > 1e-3)) {
                    let near = back(p).into_iter().filter_map(|q| old.nearest(q)).min_by(|a, b| a.distance.total_cmp(&b.distance));
                    *f = near.filter(|n| n.distance < 4.0).map(|n| n.seg);
                }
            }
        }
        (part.count, part.grain) = (2, Some((crate::book::clicks::within(&part.outline), self.down())));
        Ok(part)
    }
}

/// The straight line from `a` to `b`, bowed so that its middle lies `up` higher.
pub fn arched(a: Point, b: Point, up: f64) -> Line {
    if up.abs() < SAME {
        return Line::polyline([a, b]);
    }
    let s = kurbo::CubicBez::new(a, a, b, b);
    let c = crate::shape::bowed(&s, 0.5, a.midpoint(b) - Vec2::new(0.0, up));
    Line { nodes: vec![crate::shape::Node::new(c.p0, c.p0, c.p1), crate::shape::Node::new(c.p3, c.p2, c.p3)], closed: false }
}

/// An open line in two at the place `cm` along it.
pub fn halved(line: &Line, cm: f64) -> Res<[Line; 2]> {
    if cm < 0.05 || cm > long(line) - 0.05 {
        return Err(crate::book::NO_ROOM.into());
    }
    cut(line, cm).ok_or_else(|| crate::book::NO_ROOM.into())
}

/// The middle of an open line.
pub fn half_way(line: &Line) -> Point {
    at(line, 0.5 * long(line)).unwrap_or_default()
}
