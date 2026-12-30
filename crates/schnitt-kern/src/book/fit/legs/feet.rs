//! Trousers for feet that point inward or outward: the legs turn below the crotch, so that the crease ends on the shoe.

use kurbo::{Affine, Point};

use super::{BACK_LEG, FRONT_LEG, TOO_SHORT, TROUSERS};
use crate::book::darts::shared::Res;
use crate::book::trousers::{both, drawn, pair};
use crate::book::{Field, Kind, Look, Outcome, Unit, Work};
use crate::shape::{Line, Node};
use crate::trousers::{Leg, Run, set_hem};

pub const KEY: &str = "feet";

const FEET: &[(&str, &str)] = &[("inward", "Inward"), ("outward", "Outward")];

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Feet Pointing Inward or Outward",
        chapter: TROUSERS,
        about: "Both seams of front and back turn below the crotch, so that the crease ends at the middle of the shoe.",
        asks: vec![FRONT_LEG, BACK_LEG],
        fields: vec![Field::choice("point", "The Feet Point", FEET), Field::cm("hem", "The Hem Moves by", 2.0, 0.1, 6.0)],
    }
}

/// The run from its place `hold` on, which lies at one end or within it, turned so that its hem end moves across by `by`.
fn turned(hold: Point, foot: Point, by: f64) -> Option<Affine> {
    let far = hold.distance(foot);
    (far > 15.0 && by.abs() < 0.3 * far).then(|| Affine::rotate_about(-2.0 * (0.5 * by / far).asin(), hold))
}

/// The leg with its hem `by` farther to the centre, and its new crease, which passes the old one at the height `at`.
fn moved(before: &Leg, by: f64, at: f64) -> Option<(Leg, Line)> {
    let mut leg = before.clone();
    let (below, above) = leg.side.split(&leg.side.at_height(leg.crotch().y)?);
    let side = below.turned(turned(below.end(), below.start(), by)?).then(above);
    let inseam: Run = leg.inseam.turned(turned(leg.inseam.start(), leg.inseam.end(), by)?);
    let middle = side.start().midpoint(inseam.end());
    // Turned along with the seams the hem stays as it is.
    leg.hem = leg.hem.moved(inseam.end() - leg.hem.start());
    set_hem(&mut leg, side, inseam);
    carry_drawn(&mut leg, before, by);
    let through = Point::new(0.0, at);
    let beyond = through + (through - middle);
    let top = crate::split::crossings(&leg.waist.line, &Line::polyline([through, beyond])).into_iter().next()?;
    leg.fit_lines();
    Some((leg, Line::polyline([middle, top])))
}

/// What is drawn on the leg below the crotch goes along with it, the farther down the more. A line from one edge to
/// the other is not moved here: it is fitted to the new edges.
fn carry_drawn(leg: &mut Leg, before: &Leg, by: f64) {
    let (top, foot) = (before.crotch().y, before.hem.start().y);
    let edge = before.outline();
    let on = |n: Option<&Node>| n.and_then(|n| edge.nearest(n.p)).is_some_and(|n| n.distance < 0.05);
    let to = |p: Point| Point::new(p.x + by * ((p.y - top) / (foot - top)).clamp(0.0, 1.0), p.y);
    for i in &mut leg.inner {
        if is_crease(&i.line) || on(i.line.nodes.first()) && on(i.line.nodes.last()) {
            continue;
        }
        for n in &mut i.line.nodes {
            (n.p, n.h_in, n.h_out) = (to(n.p), to(n.h_in), to(n.h_out));
        }
    }
}

/// Is this the old crease?
fn is_crease(l: &Line) -> bool {
    let (Some(a), Some(b)) = (l.nodes.first(), l.nodes.last()) else { return false };
    !l.closed && (a.p.y - b.p.y).abs() > 30.0 && l.nodes.iter().all(|n| n.p.x.abs() < 0.6)
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let (pieces, before) = pair(w).map_err(|e| e.to_string())?;
    let mut now = before.clone();
    // Inward is to the inner seam in front, and behind to the side.
    let by = if w.count("point") == 0 { w.get("hem") } else { -w.get("hem") };
    let (front, first) = moved(&before.front, by, before.front.seat()).ok_or(TOO_SHORT)?;
    let (back, second) = moved(&before.back, -by, before.back.crotch().y).ok_or(TOO_SHORT)?;
    (now.front, now.back) = (front, back);
    let mut lines = vec![];
    for (leg, crease) in [(&mut now.front, first), (&mut now.back, second)] {
        let old = leg.inner.iter_mut().find(|i| is_crease(&i.line));
        let new = match old {
            Some(i) => {
                i.line = crease;
                vec![]
            }
            None => drawn(leg, [crease], "Bügelfalte", Look::Fold),
        };
        lines.push(new);
    }
    let was = [before.front.side.length(), before.front.inseam.length()];
    let mut out = both(w, pieces, &before, now);
    out.say("Side seam before", was[0], Unit::Cm);
    out.say("Inner seam before", was[1], Unit::Cm);
    out.notes.push("Even out the seams where they turn at the height of the crotch");
    for (c, l) in out.changes.iter_mut().zip(lines) {
        c.lines = l;
    }
    Ok(out)
}
