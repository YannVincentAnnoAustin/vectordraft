//! The armhole drawn anew: deeper, farther out, with the shoulder longer, shorter or lower, and the whole piece
//! narrower. With a side piece the armhole of the back and of the side piece is one line.

use kurbo::{Affine, Point, Shape, Vec2};

use super::body::{broken, broken_side, side_length};
use crate::book::darts::shared::Res;
use crate::book::shape::star::notch;
use crate::book::shape::torso::{Role, Torso, trimmed};
use crate::book::{Change, Inner, NO_ROOM};
use crate::bridge::stretched;
use crate::closed::open_darts;
use crate::lay_on::run::{
    arrives, at, chain, curve, cut, end, far_along, leaves, long, part, pulled, pulled_at_start, right, solve, start, straight,
};
use crate::shape::{Line, SAME, backwards};
use crate::split::crossings;

/// What is to be done to a front or a back.
#[derive(Clone, Copy, Debug, Default)]
pub struct How {
    /// It is cut through the shoulder and overlaps by this.
    pub narrower: f64,
    pub longer: f64,
    pub lower: f64,
    /// The armhole gets deeper at the side seam.
    pub deeper: f64,
    /// It lies this much farther out at its notch; none to let it follow its ends.
    pub out: Option<f64>,
    /// How far up from the side that notch is; none for the notch of the piece.
    pub notch: Option<f64>,
    /// The side keeps its width under the arm instead of being cut off.
    pub wide: bool,
}

/// A front or back with its new edges, on its common drawing.
pub struct New<'a> {
    pub t: Torso<'a>,
    how: How,
    /// It overlaps along this upright line.
    at: f64,
    pub shoulder: Line,
    pub hole: Line,
    /// It before anything but the cut changed it.
    was: Line,
    pub side: Line,
    hem: Line,
    centre: Option<Line>,
    pub before: [f64; 3],
}

const NO_CUT: &str = "Between the dart and the armhole there is no room to make the piece narrower";
const SHORT: &str = "The side seam is too short for an armhole this deep";
const NARROW: &str = "The shoulder is too short for that";

/// `line` with all that lies beyond `x` moved in by `by`.
fn shifted(line: &Line, x: f64, by: f64) -> Line {
    let mut line = line.clone();
    for n in line.nodes.iter_mut().filter(|n| by > 0.0 && n.p.x > x) {
        *n = n.turned(Affine::translate((-by, 0.0)));
    }
    line
}

/// Where the piece can be cut from the shoulder to the hem beside its darts and its armhole.
fn cut_at(t: &Torso<'_>) -> Res<f64> {
    let far = |l: &Line| l.to_path().bounding_box();
    let hole = far(&t.run(Role::Armhole)).x0 - 0.2;
    let own = t.run(Role::Shoulder);
    let mut from = start(&own).x + 0.5;
    let side = [t.darts(Role::Armhole), t.darts(Role::Side)].concat();
    let slit = broken(t).map(|b| far(&b.parts[1]).x0);
    let tips = open_darts(&t.line).into_iter().filter(|d| side.iter().all(|s| s.tip.distance(d.tip) > 0.01));
    for x in tips.flat_map(|d| [d.tip.x, d.ends[0].x, d.ends[1].x]).chain(slit).filter(|x| *x < hole - 1.0) {
        from = from.max(x + 0.2);
    }
    for l in &t.base.given.piece.inner {
        let b = far(&l.turned(t.to));
        // A dart that is drawn: high and narrow.
        if b.height() > 3.0 * b.width() && b.width() > 0.2 && b.height() > 8.0 && b.x1 < hole {
            from = from.max(b.x1 + 0.2);
        }
    }
    if from + 0.3 < hole { Ok(0.5 * (from + hole)) } else { Err(NO_CUT.into()) }
}

impl<'a> New<'a> {
    pub fn of(t: Torso<'a>, how: How) -> Res<Self> {
        let x = if how.narrower > 0.0 { cut_at(&t)? } else { 0.0 };
        let run = |r: Role| shifted(&t.run(r), x, how.narrower);
        let before = [t.bare(Role::Shoulder), long(&t.run(Role::Armhole)), side_length(&t)];
        let mut new = Self {
            shoulder: run(Role::Shoulder),
            hole: run(Role::Armhole),
            was: run(Role::Armhole),
            side: run(Role::Side),
            hem: run(Role::Hem),
            centre: None,
            at: x,
            how,
            before,
            t,
        };
        if !new.t.darts(Role::Armhole).is_empty() {
            return Err("The armhole has a dart: turn it to another place first".into());
        }
        new.lengthen(new.bare() + how.longer)?;
        Ok(new)
    }

    /// The end of the shoulder beyond its darts, and what lies before that.
    fn tail(&self) -> [Line; 2] {
        let on = |p: Point| self.shoulder.nearest(p).is_some_and(|n| n.distance < 0.01);
        let ends = self.t.darts(Role::Shoulder).into_iter().flat_map(|d| d.ends);
        let last = ends.filter(|p| on(*p)).map(|p| far_along(&self.shoulder, p)).fold(0.0, f64::max);
        cut(&self.shoulder, last).unwrap_or_else(|| [Line::default(), self.shoulder.clone()])
    }

    /// The shoulder without its darts.
    pub fn bare(&self) -> f64 {
        let whole = |l: &Line| -> f64 {
            let darts = self.t.darts(Role::Shoulder);
            let legs = darts.iter().map(|d| d.ends.iter().map(|e| e.distance(d.tip)).sum::<f64>());
            long(l) - legs.sum::<f64>()
        };
        whole(&self.shoulder)
    }

    /// The shoulder `want` long without its darts, and its end as much lower as it should be.
    pub fn lengthen(&mut self, want: f64) -> Res<()> {
        let by = want - self.bare();
        let lower = self.how.lower;
        self.how.lower = 0.0;
        if by.abs() < 1e-9 && lower.abs() < 1e-9 {
            return Ok(());
        }
        let [head, tail] = self.tail();
        let (own, way) = (long(&tail), arrives(&tail));
        if own + by < 1.0 || want < 1.0 {
            return Err(NARROW.into());
        }
        let made = |s: f64| pulled(&tail, way * s + Vec2::new(0.0, lower));
        let s = solve(|s| Some(long(&made(s)) - own - by), by, 0.3, [by - 6.0, by + 6.0]).ok_or(NARROW)?;
        let new = made(s);
        let moved = end(&new) - end(&tail);
        self.shoulder = if long(&head) > SAME { chain(&[&head, &new]) } else { new };
        self.hole = pulled_at_start(&self.hole, moved);
        Ok(())
    }

    /// The new armhole down to a side seam that begins lower; that of a back that has a side piece goes on over that.
    pub fn hollow(&mut self) -> Res<()> {
        let old = start(&self.side);
        self.side = lowered(&self.side, &self.how, old)?;
        let to = start(&self.side);
        self.hole = self.drawn(&self.hole, to, self.how.out, self.notch(long(&self.hole)))?;
        Ok(())
    }

    /// How far down the armhole its notch is: the old one, and one that is `new` long.
    fn notch(&self, new: f64) -> [f64; 2] {
        let whole = long(&self.was);
        let up = self.how.notch.unwrap_or_else(|| notch(&self.t)).clamp(1.0, 0.7 * whole);
        [whole - up, (new - up).max(0.3 * new)]
    }

    /// `hole`, which has its new upper end, with its lower end at `to` and out at the place `new` along it, which
    /// was `k` along the old one.
    fn drawn(&self, hole: &Line, to: Point, out: Option<f64>, [k, new]: [f64; 2]) -> Res<Line> {
        let old = at(&self.was, k).ok_or(NO_ROOM)?;
        let [upper, lower] = cut(hole, new).ok_or(NO_ROOM)?;
        let out = out.map_or(Vec2::ZERO, |by| Vec2::new(old.x + by - end(&upper).x, 0.0));
        let moved = self.how.longer.abs() + (end(&self.shoulder) - start(&upper)).hypot() + out.x.abs();
        let into = arrives(hole);
        let mut line = chain(&[&pulled(&upper, out), &pulled(&lower.turned(Affine::translate(out)), to - end(&lower) - out)]);
        let before = line.nodes.iter().rev().nth(1).map_or(to, |n| n.p);
        if let Some(n) = line.nodes.last_mut().filter(|n| n.h_in != n.p) {
            n.h_in = n.p - into * n.h_in.distance(n.p).min((0.8 * (n.p - before).dot(into)).max(0.5));
        }
        even(&mut line, upper.nodes.len().saturating_sub(1));
        if moved > SAME || self.how.longer != 0.0 {
            square(&mut line, arrives(&self.shoulder));
        }
        Ok(line)
    }

    /// The armhole of the back and of the side piece `panel`, which is `slimmer` at its other seam, as one line.
    pub fn hollow_with(&mut self, panel: &Torso<'a>, slimmer: f64) -> Res<Side> {
        let in_by = Affine::translate((-slimmer, 0.0));
        // The seam to the front with the lower end of the armhole.
        let front = panel.run(Role::Side).turned(in_by);
        let front = lowered(&front, &How { wide: false, ..self.how }, start(&front))?;
        let hole = pulled(&panel.run(Role::Armhole), Vec2::new(-slimmer, 0.0));
        let seam = backwards(&panel.run(Role::Centre));
        // Laid to the back at the upper ends of their seam.
        let way = |l: &Line| at(l, (0.4 * long(l)).min(12.0)).map(|p| p - start(l)).ok_or(NO_ROOM);
        let (u, v) = (way(&seam)?, way(&self.side)?);
        let lay =
            Affine::translate(start(&self.side).to_vec2()) * Affine::rotate(u.cross(v).atan2(u.dot(v))) * Affine::translate(-start(&seam).to_vec2());
        let both = chain(&[&self.hole, &hole.turned(lay)]);
        let ks = self.notch(long(&self.hole));
        let line = self.drawn(&both, lay * start(&front), None, ks)?;
        // The seam ends on it, a little higher or lower than before.
        let was = start(&self.side);
        let longer = led(&self.side);
        let near = crossings(&line, &longer).into_iter().min_by(|a, b| a.distance(was).total_cmp(&b.distance(was)));
        let far = near.map_or(LED, |p| far_along(&longer, p));
        let j = at(&longer, far).ok_or(NO_ROOM)?;
        let [own, rest] = cut(&line, far_along(&line, j)).ok_or(NO_ROOM)?;
        // The old corner between the two may be left just beside the new one.
        let (own, rest) = (backwards(&without_bits(&backwards(&own))), without_bits(&rest));
        self.hole = self.drawn(&own, j, self.how.out, [0.5 * long(&self.was), 0.5 * long(&own)])?;
        self.side = cut(&longer, far).ok_or(SHORT)?[1].clone();
        let seam = cut(&led(&seam), far).ok_or(SHORT)?[1].clone();
        let rest = rest.turned(lay.inverse());
        let hole = pulled_at_start(&rest, start(&seam) - start(&rest));
        let hem = pulled_at_start(&panel.run(Role::Hem), Vec2::new(-slimmer, 0.0));
        Ok(Side { hole, front, hem, seam })
    }

    /// The side seam as long as `want`, by its upper end.
    pub fn even_side(&mut self, want: f64) {
        let by = want - self.side_length();
        let first = crate::measure::seams(&self.side).first().map_or(0.0, |s| s.length);
        let Some([upper, rest]) = cut(&self.side, first) else { return };
        let new = backwards(&stretched(&backwards(&upper), long(&upper) + by));
        self.hole = pulled(&self.hole, start(&new) - start(&upper));
        self.side = if long(&rest) > SAME { chain(&[&new, &rest]) } else { new };
    }

    pub fn side_length(&self) -> f64 {
        let was = long(&self.t.run(Role::Side));
        broken_side(&self.side).map_or_else(|| long(&self.side) - (was - self.before[2]), |b| b.length())
    }

    /// What becomes of the piece.
    pub fn change(&self) -> Change {
        let roles = [(Role::Shoulder, &self.shoulder), (Role::Armhole, &self.hole), (Role::Side, &self.side), (Role::Hem, &self.hem)];
        let new: Vec<_> = roles.into_iter().chain(self.centre.as_ref().map(|c| (Role::Centre, c))).map(|(r, l)| (r, l.clone())).collect();
        let new = self.t.with(&new);
        let by = self.how.narrower;
        if by <= 0.0 {
            return self.t.change(&new);
        }
        let b = self.t.line.to_path().bounding_box().inflate(5.0, 5.0);
        let area = |x0: f64, x1: f64| Line::polygon([(x0, b.y0), (x1, b.y0), (x1, b.y1), (x0, b.y1)]);
        let parts = [(area(b.x0, self.at), Affine::IDENTITY), (area(self.at, b.x1), Affine::translate((-by, 0.0)))];
        let mut change = self.t.moved(&new, &parts);
        // A line that runs over the cut stays one line and gets shorter.
        let back = self.t.to.inverse();
        let base = &self.t.base;
        let inner =
            base.inner(&base.piece.outline).into_iter().map(|l| Inner { line: shifted(&l.line.turned(self.t.to), self.at, by).turned(back), ..l });
        change.inner = change.outline.as_ref().map(|o| trimmed(inner.collect(), o));
        change
    }
}

/// `line` without very short segments at its start; it begins at the same place.
fn without_bits(line: &Line) -> Line {
    let mut rest = line.clone();
    while rest.nodes.len() > 2 && crate::measure::segment_length(&rest, 0) < 2.0 {
        rest.nodes.remove(0);
    }
    if let Some(n) = rest.nodes.first_mut() {
        n.h_in = n.p;
    }
    pulled_at_start(&rest, start(line) - start(&rest))
}

/// A seam can begin higher by this much at most.
const LED: f64 = 4.0;

/// `side` led on straight beyond its upper end.
fn led(side: &Line) -> Line {
    let a = start(side);
    chain(&[&straight(a - leaves(side) * LED, a), side])
}

/// The new edges of the side piece on its own drawing.
pub struct Side {
    pub hole: Line,
    pub front: Line,
    hem: Line,
    /// The seam to the back, from its upper end down.
    pub seam: Line,
}

impl Side {
    pub fn change(&self, panel: &Torso<'_>) -> Change {
        let dot = |p: Point| Line { nodes: vec![crate::shape::Node::corner(p)], closed: false };
        let top = dot(start(&self.hole));
        let roles = [(Role::Neck, top.clone()), (Role::Shoulder, top), (Role::Armhole, self.hole.clone()), (Role::Side, self.front.clone())];
        let more = [(Role::Hem, self.hem.clone()), (Role::Centre, backwards(&self.seam))];
        panel.change(&panel.with(&roles.into_iter().chain(more).collect::<Vec<_>>()))
    }
}

/// `side` with its upper end lower; its width there was at `old`.
fn lowered(side: &Line, how: &How, old: Point) -> Res<Line> {
    if how.deeper.abs() < SAME {
        return Ok(side.clone());
    }
    // Not beyond a slit in it.
    let first = part(side, 0.0, long(side)).ok_or(NO_ROOM)?;
    let slit = crate::measure::seams(&first).first().map_or(0.0, |s| s.length);
    if how.deeper > slit.min(long(side)) - 4.0 {
        return Err(SHORT.into());
    }
    let rest = if how.deeper > 0.0 { cut(side, how.deeper).ok_or(SHORT)?[1].clone() } else { pulled_at_start(side, leaves(side) * how.deeper) };
    if !how.wide {
        return Ok(rest);
    }
    let free = (0.5 * (slit - how.deeper)).min(18.0);
    let [upper, lower] = cut(&rest, free).ok_or(SHORT)?;
    let a = Point::new(old.x, start(&rest).y);
    let (b, into) = (end(&upper), leaves(&lower));
    let chord = (b - a).normalize();
    if crate::book::details::edge::Edge::is_straight(&upper) {
        return Ok(chain(&[&curve(a, chord * (2.0 * chord.dot(into)) - into, b, into), &lower]));
    }
    let mut line = chain(&[&pulled_at_start(&upper, a - start(&upper)), &lower]);
    even(&mut line, upper.nodes.len().saturating_sub(1));
    Ok(line)
}

/// Let the line run through point `i` without a corner.
fn even(line: &mut Line, i: usize) {
    if let Some(n) = line.nodes.get_mut(i)
        && n.h_in != n.p
        && n.h_out != n.p
    {
        let (a, b) = (n.p - n.h_in, n.h_out - n.p);
        let way = (a.normalize() + b.normalize()).normalize();
        if way.is_finite() {
            (n.h_in, n.h_out, n.smooth) = (n.p - way * a.hypot(), n.p + way * b.hypot(), true);
        }
    }
}

/// Let the line leave the end of a shoulder that arrives along `into` squarely.
fn square(line: &mut Line, into: Vec2) {
    if let Some(n) = line.nodes.first_mut().filter(|n| n.h_out != n.p) {
        n.h_out = n.p + right(into) * n.h_out.distance(n.p);
    }
}

impl New<'_> {
    /// The piece `by` longer at its centre, with a hem square to that.
    pub fn longer(&mut self, by: f64) -> Res<()> {
        if by <= 0.0 {
            return Ok(());
        }
        let up = self.t.run(Role::Centre);
        let way = leaves(&up);
        let foot = start(&up) - way * by;
        let out = right(way);
        // The hem runs from the centre to where the side, led on, meets it.
        let ray = straight(foot - out, foot + out * 200.0);
        let on = chain(&[&self.side, &straight(end(&self.side), end(&self.side) + arrives(&self.side) * (by + 15.0))]);
        let p = crossings(&on, &ray).into_iter().next().ok_or(NO_ROOM)?;
        self.side = cut(&on, far_along(&on, p)).ok_or(NO_ROOM)?[0].clone();
        self.hem = straight(end(&self.side), foot);
        self.centre = Some(chain(&[&straight(foot, start(&up)), &up]));
        Ok(())
    }
}
