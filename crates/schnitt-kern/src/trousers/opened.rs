//! A leg opened at the crease for a very wide hem: a dart at the waist closes for it, the leg swings out below the
//! seat, and side and inner seam are widened besides.

use kurbo::{Affine, ParamCurve, Point, Vec2};

use super::legs::Pair;
use super::run::{Run, pt, unit};
use super::waist::{Dart, Waist};
use super::{Inner, Leg, TrouserError, even_hems, hem, lengths};
use crate::shape::{Line, Node, inside};

/// How the legs are widened (cm), front and back alike.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wider {
    /// Each piece is opened at the crease by so much at the hem.
    pub crease: f64,
    /// Side and inner seam swing out by so much more.
    pub seams: f64,
    /// The upper part lies over the leg by so much at the centre.
    pub over: f64,
}

impl Pair {
    /// Open both pieces at the crease. The waist stays as long as with its darts closed, and what the seams of the back
    /// are longer than those of the front stays, too.
    pub fn opened_at_crease(mut self, how: Wider) -> Result<Self, TrouserError> {
        let before = [lengths(&self.front), lengths(&self.back)];
        for leg in [&mut self.front, &mut self.back] {
            open(leg, how)?;
        }
        even_hems(&self.front, &mut self.back, before)?;
        for leg in [&mut self.front, &mut self.back] {
            hem::square(leg);
            leg.fit_lines();
            cut_off(leg);
            if crate::shape::crosses_itself(&leg.outline()) {
                return Err(TrouserError::NoRoom);
            }
        }
        Ok(self)
    }
}

/// The turn about `z` that brings a place `far` below it `out` farther to the left (less than 0: to the right).
fn swung(z: Point, far: f64, out: f64) -> Result<Affine, TrouserError> {
    let s = out / far;
    if far < 1.0 || s.abs() > 0.9 { Err(TrouserError::NoRoom) } else { Ok(Affine::rotate_about(s.asin(), z)) }
}

/// Lines that ended on one of the old edges end at the new one in its place. The first edge is the waist.
fn led_on(leg: &mut Leg, edges: &[(Run, Run)]) {
    let to = |p: Point| {
        let on = edges.iter().enumerate().find(|(_, (old, _))| old.line.nearest(p).is_some_and(|n| n.distance < 0.02));
        on.and_then(|(k, (_, new))| new.at_height(p.y).filter(|_| k > 0).or_else(|| new.line.nearest(p))).map(|n| n.p)
    };
    for i in leg.inner.iter_mut().filter(|i| !i.line.closed) {
        let last = i.line.nodes.len().saturating_sub(1);
        for (_, n) in i.line.nodes.iter_mut().enumerate().filter(|(k, _)| *k == 0 || *k == last) {
            if let Some(q) = to(n.p).filter(|q| q.distance(n.p) < 12.0) {
                *n = crate::split::moved(*n, q);
            }
        }
    }
}

/// Lines that reach out over the new edge end at it.
fn cut_off(leg: &mut Leg) {
    let outline = leg.outline();
    let area = outline.to_path();
    let on = |l: &Line| {
        let looks = l.iter_segments().map(|s| s.eval(0.5));
        looks.into_iter().all(|p| inside(&area, p) || outline.nearest(p).is_some_and(|n| n.distance < 0.02))
    };
    let kept = |i: Inner| {
        let parts = crate::cut::divide_at(&i.line, &crate::split::meetings(&i.line, &outline));
        let divided = i.divided || parts.len() > 1;
        parts.into_iter().filter(on).map(|line| Inner { line, from: i.from, divided }).collect::<Vec<_>>()
    };
    leg.inner = std::mem::take(&mut leg.inner).into_iter().flat_map(kept).collect();
}

fn area(run: Run, more: &[Point]) -> Line {
    let mut nodes = run.line.nodes;
    nodes.extend(more.iter().map(|p| Node::corner(*p)));
    Line { nodes, closed: true }
}

/// `run` with its end, or its start, moved by `by`. That fades out to its other end.
fn pulled(run: &Run, by: Vec2, at_end: bool) -> Run {
    let (still, end) = if at_end { (run.start(), run.end()) } else { (run.end(), run.start()) };
    let high = end.y - still.y;
    run.bent_by(|p| {
        let s = ((p.y - still.y) / high).clamp(0.0, 1.0);
        by * (s * s)
    })
}

/// The line runs through its point at `p` without a bend.
pub(crate) fn evened(run: &mut Run, p: Point) {
    let nodes = &run.line.nodes;
    let Some(i) = (1..nodes.len().saturating_sub(1)).find(|i| nodes.get(*i).is_some_and(|n| n.p.distance(p) < 1e-6)) else { return };
    let (Some(a), Some(b)) = (run.line.segment(i - 1), run.line.segment(i)) else { return };
    let into = |from: [Point; 3], to: Point| from.into_iter().map(|q| to - q).find(|v| v.hypot() > 1e-6).map_or(Vec2::ZERO, unit);
    let way = unit(into([a.p2, a.p1, a.p0], a.p3) - into([b.p1, b.p2, b.p3], b.p0));
    let long = |h: Point, far: Point| if h == p || h.distance(p) < 1e-9 { far.distance(p) / 3.0 } else { h.distance(p) };
    let (one, two) = (long(a.p2, a.p0), long(b.p1, b.p3));
    if let Some(n) = run.line.nodes.get_mut(i) {
        *n = Node { h_in: n.p - one * way, h_out: n.p + two * way, smooth: true, ..*n };
    }
}

/// The waist in two, without the dart next to the crease, and that dart. Without one it is divided at the crease.
fn halves(leg: &mut Leg) -> Result<([Run; 2], Option<Dart>), TrouserError> {
    let mut w = leg.parts_of_waist();
    let legs = leg.dart_legs();
    let near = |d: &Dart| d.a.midpoint(d.b).x.abs();
    let k = (0..w.darts.len()).min_by(|a, b| w.darts.get(*a).map_or(0.0, near).total_cmp(&w.darts.get(*b).map_or(0.0, near)));
    let Some(k) = k.filter(|k| w.seams.len() > k + 1) else {
        let up = kurbo::Line::new((0.0, -500.0), (0.0, 0.0));
        let top = leg.waist.line.iter_segments().flat_map(|s| crate::meet::hits(&s, up)).next();
        let top = top.and_then(|h| leg.waist.line.nearest(up.p0.lerp(up.p1, h.on_line))).ok_or(TrouserError::NoRoom)?;
        let (a, b) = leg.waist.split(&top);
        return Ok(([a, b], None));
    };
    let right = Waist { seams: w.seams.split_off(k + 1), darts: w.darts.split_off(k + 1) };
    let dart = w.darts.pop();
    Ok(([w.edge(legs), right.edge(legs)], dart))
}

fn open(leg: &mut Leg, how: Wider) -> Result<(), TrouserError> {
    let waist = leg.waist_width();
    let tip = leg.crotch();
    let y = 0.5 * (leg.seat() + tip.y);
    let (s, c) = (leg.side.at_height(y).ok_or(TrouserError::NoRoom)?, leg.centre.at_height(y).ok_or(TrouserError::NoRoom)?);
    let ((side_low, side_up), (centre_up, centre_low)) = (leg.side.split(&s), leg.centre.split(&c));
    let ([left, right], dart) = halves(leg)?;
    if dart.is_some_and(|d| d.tip.y > y - 0.5) {
        return Err(TrouserError::NoRoom);
    }
    // The leg swings out about the place where the crease meets the line across.
    let (mid, low) = (pt(0.0, y), leg.hem_height());
    let (one, two) = (swung(mid, low - y, 0.5 * how.crease)?, swung(mid, low - y, -0.5 * how.crease)?);
    let (at_side, at_centre) = (one * s.p, two * c.p + Vec2::new(0.0, how.over));
    // Both upper parts turn about the tip of the dart until it is closed.
    let (tip_up, angle) = dart.map_or((mid, 0.0), |d| {
        let (a, b) = (d.a - d.tip, d.b - d.tip);
        (d.tip, a.cross(b).atan2(a.dot(b)))
    });
    let shut = [0.5, -0.5].map(|k| Affine::rotate_about(k * angle, tip_up));
    let (p, q) = (shut[0] * s.p, shut[1] * c.p);
    let (v, w) = (q - p, at_centre - at_side);
    let lay = Affine::translate(at_side.midpoint(at_centre).to_vec2())
        * Affine::rotate(v.cross(w).atan2(v.dot(w)))
        * Affine::translate(-p.midpoint(q).to_vec2());
    let [over_side, over_centre] = shut.map(|m| lay * m);
    let foot = pt(tip_up.x, y);
    // The seams swing out farther, the side about its place on the line across and the inner seam about the crotch.
    let hold = one * s.p;
    let out_side = swung(hold, (one * side_low.start()).distance(hold), how.seams)? * one;
    let hold_in = two * tip;
    let out_inner = swung(hold_in, (two * leg.inseam.end()).distance(hold_in), -how.seams)? * two;
    // The crease and what lies on it stay in the middle of what opens.
    leg.moved.push((Line::polygon([pt(-3.0, y), pt(3.0, y), pt(3.0, low), pt(-3.0, low)]), Affine::IDENTITY));
    let on_crease = |i: &Inner| !i.line.closed && i.line.nodes.iter().all(|n| n.p.x.abs() < 0.6) && i.line.nodes.iter().any(|n| n.p.y > y);
    let (crease, rest) = std::mem::take(&mut leg.inner).into_iter().partition(on_crease);
    leg.inner = rest;
    leg.carry(&[
        (area(side_up.clone().then(left.clone()), &[tip_up, foot]), over_side),
        (area(right.clone().then(centre_up.clone()), &[foot, tip_up]), over_centre),
        (area(side_low.clone(), &[mid, pt(0.0, low)]), one),
        (area(centre_low.clone().then(leg.inseam.clone()), &[pt(0.0, low), mid]), two),
    ]);
    // The waist meets where the dart was.
    let (left, right) = (left.turned(over_side), right.turned(over_centre));
    let join = left.end();
    let mut top = left.then(right.moved(join - right.start()));
    let sewn = top.clone();
    if dart.is_some() {
        evened(&mut top, join);
    }
    let (up, down) = (side_up.turned(over_side), centre_up.turned(over_centre));
    let new_up = pulled(&up, at_side - up.start(), false);
    let mut new_down = pulled(&down, at_centre - down.end(), true);
    // Evening out made the waist a little shorter or longer: its end at the centre makes that good.
    for _ in 0..12 {
        leg.waist = top.clone();
        let missing = waist - leg.waist_width();
        if missing.abs() < 1e-9 {
            break;
        }
        let end = top.end() + missing * top.into_end();
        new_down = pulled(&new_down, end - new_down.start(), false);
        if let Some(n) = top.line.nodes.last_mut() {
            *n = crate::split::moved(*n, end);
        }
    }
    leg.waist = top;
    leg.side = side_low.turned(out_side).then(new_up.clone());
    evened(&mut leg.side, hold);
    let curve = centre_low.turned(two);
    leg.centre = new_down.clone().then(pulled(&curve, Vec2::new(0.0, how.over), false));
    evened(&mut leg.centre, at_centre);
    let inseam = leg.inseam.turned(two);
    leg.inseam = leg.inseam.turned(out_inner);
    leg.hem = Run::straight([leg.inseam.end(), leg.side.start()], leg.hem.first());
    let edges = [
        (sewn, leg.waist.clone()),
        (up, new_up),
        (down, new_down),
        (side_low.turned(one), leg.side.clone()),
        (curve, leg.centre.clone()),
        (inseam, leg.inseam.clone()),
    ];
    led_on(leg, &edges);
    leg.inner.extend::<Vec<Inner>>(crease);
    Ok(())
}
