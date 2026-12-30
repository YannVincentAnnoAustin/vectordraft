//! A sleeve in two parts turned at the elbow side for arms that hang farther back or in front.

use kurbo::{Affine, Point};

use super::super::common::to_length;
use super::super::form::{BACK_SEAM, CURVED, FRONT_SEAM, Form, LOWER, shifted};
use super::POSTURE;
use crate::book::darts::shared::{Res, middle};
use crate::book::shape::torso::level as height;
use crate::book::{Ask, Field, Kind, NO_ROOM, Outcome, Pick, Unit, Work};
use crate::flat::divided;
use crate::lay_on::run::{at, end, long, start};
use crate::shape::Line;

pub const KEY: &str = "turnSleeve";

const WAYS: &[(&str, &str)] = &[("backward", "Backward, for an Upright Posture"), ("forward", "Forward, for a Stooped Posture")];
/// The cut to the front of the cap rises between these angles (degrees).
const RISES: (f64, f64) = (10.0, 35.0);
/// How far the parts can differ in width at the elbow side (cm).
const NOT_LAID: &str = "The two parts of the sleeve don't lie on each other: check which way is up on both, and that you clicked the right ones";

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Turn the Sleeve for the Posture",
        chapter: POSTURE,
        about: "The lower part of a sleeve with two seams turns forward or backward below its cap, in the upper and the under sleeve alike.",
        asks: vec![Ask::one(Pick::Seam, "Cap of the upper sleeve"), Ask::one(Pick::Seam, "Curve of the under sleeve")],
        fields: vec![Field::choice("way", "Turn", WAYS), Field::cm("hem", "The Hem Moves by", 1.5, 0.1, 4.0)],
    }
}

/// Where the line that rises from `from` to the front meets the cap most nearly square.
fn on_cap(cap: &Line, from: Point) -> Option<Point> {
    let whole = long(cap);
    let mut best: Option<(f64, Point)> = None;
    for k in 0..=200 {
        let cm = whole * 0.5 * f64::from(k) / 200.0;
        let (Some(p), Some(q)) = (at(cap, cm), at(cap, cm + 0.05)) else { continue };
        let way = (p - from).normalize();
        let rise = (-way.y).atan2(-way.x).to_degrees();
        let off = way.dot((q - p).normalize()).abs();
        if (RISES.0..=RISES.1).contains(&rise) && best.is_none_or(|(o, _)| off < o) {
            best = Some((off, p));
        }
    }
    best.map(|b| b.1)
}

/// The two regions along `cut`, the upper one first.
fn parted(region: Line, cut: &Line) -> Res<[Line; 2]> {
    let mut parts = divided(region, cut);
    parts.sort_by(|a, b| middle(a).y.total_cmp(&middle(b).y));
    <[Line; 2]>::try_from(parts).map_err(|_| NOT_LAID.into())
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let mut over = Form::half(w, 0, false)?;
    let mut under = Form::half(w, 1, true)?;
    super::super::common::apart(&[&over, &under])?;
    // Both lie on each other at the back corner of the hem.
    let lay = over.finish(BACK_SEAM) - under.finish(BACK_SEAM);
    let below = under.line().turned(Affine::translate(lay));
    let curve = under.run(CURVED).turned(Affine::translate(lay));
    let seam = under.run(BACK_SEAM).turned(Affine::translate(lay));
    let base = over.begin(CURVED).y.max(start(&seam).y + 0.5);
    let from = height(&seam, base).ok_or(NOT_LAID)?;
    let front = on_cap(&over.run(CURVED), from).ok_or(NOT_LAID)?;
    // A little beyond both ends the line still cuts.
    let way = (front - from).normalize();
    let hits = crate::split::crossings(&curve, &Line::polyline([from, front]));
    let turns = hits.into_iter().filter(|p| p.distance(front) > 1.0 && p.distance(from) > 1.0).min_by(|a, b| a.x.total_cmp(&b.x)).ok_or(NOT_LAID)?;
    let far = |s: &Line| height(s, turns.y).ok_or(NOT_LAID);
    let (at_over, at_under) = (far(&over.run(BACK_SEAM))?, far(&seam)?);

    let hem = over.begin(LOWER).midpoint(over.finish(LOWER));
    let sign = if w.count("way") == 0 { -1.0 } else { 1.0 };
    let reach = turns.distance(hem);
    if reach < 15.0 {
        return Err("The sleeve is too short for that".into());
    }
    let turn = Affine::rotate_about(sign * 2.0 * (0.5 * w.get("hem") / reach).asin(), turns);
    let was = [over.long(BACK_SEAM), under.long(BACK_SEAM), over.long(FRONT_SEAM), under.long(FRONT_SEAM), over.long(CURVED), under.long(CURVED)];

    let cut = Line::polyline([front + way, turns, Point::new(at_over.x + 5.0, turns.y)]);
    let [upper, lower] = parted(over.line(), &cut)?;
    over.slice(vec![(upper, Affine::IDENTITY), (lower, turn)], &[])?;
    let on_curve = turns;
    let cut = Line::polyline([on_curve, Point::new(at_under.x + 5.0, turns.y)]);
    let [upper, lower] = parted(below, &cut)?;
    let home = Affine::translate(-lay);
    let turn_under = home * turn * home.inverse();
    under.slice(vec![(upper.turned(home), Affine::IDENTITY), (lower.turned(home), turn_under)], &[])?;

    // Both parts opened a little differently at the elbow seam: it stays as unlike as it was.
    let seam = to_length(&under.run(BACK_SEAM), was[1] + over.long(BACK_SEAM) - was[0])?;
    under.put(CURVED, shifted(&under.run(CURVED), start(&seam) - under.finish(CURVED), true));
    under.put(BACK_SEAM, seam);
    if end(&under.run(CURVED)).y > start(&under.run(CURVED)).y + 1.0 {
        return Err(NO_ROOM.into());
    }

    let mut out = Outcome::default();
    out.say("Elbow seam of the upper sleeve before", was[0], Unit::Cm);
    out.say("Elbow seam of the upper sleeve", over.long(BACK_SEAM), Unit::Cm);
    out.say("Elbow seam of the under sleeve", under.long(BACK_SEAM), Unit::Cm);
    out.say("Front seam of the upper sleeve", over.long(FRONT_SEAM), Unit::Cm);
    out.say("Front seam of the under sleeve", under.long(FRONT_SEAM), Unit::Cm);
    out.say("Cap before, both parts", was[4] + was[5], Unit::Cm);
    out.say("Cap, both parts", over.long(CURVED) + under.long(CURVED), Unit::Cm);
    out.notes.push("Move the notch at the front of the cap if the armhole has changed too");
    out.changes = vec![over.change(), under.change()];
    Ok(out)
}
