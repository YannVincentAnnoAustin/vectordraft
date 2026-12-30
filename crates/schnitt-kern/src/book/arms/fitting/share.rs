//! Notches on cap and armholes that share out the ease of the cap.

use kurbo::Point;

use super::super::laid::bodies;
use super::super::plain::CHANGED;
use super::super::walk::{CURVE, Edge, along};
use super::super::{BACK, CAP, FRONT, found::BodyAt, notches, swapped};
use super::read::{Res, any, on};
use crate::book::{Ask, Change, Field, Kind, NO_ROOM, Outcome, Pick, Unit, Work};
use crate::lay_on::run::{at, far_along};

pub const KEY: &str = "easeNotches";

pub fn kind() -> Kind {
    let mut fields = vec![
        Field::cm("lowFront", "Ease in the Lower Half of the Way Up, Front", 0.3, 0.0, 1.5),
        Field::cm("lowBack", "Ease in the Lower Half of the Way Up, Back", 0.5, 0.0, 1.5),
        Field::cm("shift", "Ease Moved from under the Arm to the Front", 0.3, 0.0, 1.0),
    ];
    fields.extend(notches(true));
    fields.push(swapped());
    Kind {
        key: KEY,
        label: "Notches That Share Out the Ease",
        chapter: CHANGED,
        about: "Notches on the cap and on both armholes show how much ease goes where; under the front armhole the sleeve is set in smoothly.",
        asks: vec![Ask::one(Pick::Seam, FRONT), Ask::one(Pick::Seam, BACK), Ask::one(Pick::Seam, CAP)],
        fields,
    }
}

/// Halfway along the armhole from the notch up to the shoulder, on the piece as it was given.
fn halfway(b: &BodyAt) -> Res<Point> {
    let e = Edge::of(&b.piece.outline);
    let hole = e.run(e.whole(e.at(b.notch).ok_or(NO_ROOM)?, CURVE));
    let (a, z) = (along(&hole, b.notch).ok_or(NO_ROOM)?, along(&hole, b.shoulder).ok_or(NO_ROOM)?);
    Ok(b.back(at(&hole, 0.5 * (a + z)).ok_or(NO_ROOM)?))
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let [f, b] = bodies(w, 0)?;
    let arm = any(w, 2)?;
    if arm.is_part() {
        return Err("Use a sleeve in one piece for this".into());
    }
    if arm.number() == f.number || arm.number() == b.number {
        return Err("The sleeve must be a piece of its own".into());
    }
    let cap = arm.cap_length();
    let (high_f, high_b) = (f.armhole - f.low, b.armhole - b.low);
    let eased = high_f + b.low + high_b;
    let ease = cap - f.armhole - b.armhole;
    if ease < 0.3 {
        return Err("The cap is not longer than the armholes: there is no ease to share out".into());
    }
    let part = ease / eased;
    let shift = w.get("shift");
    let (more_f, more_b, more_low) = (high_f * part + shift, high_b * part, b.low * part - shift);
    let (low_f, low_b) = (w.get("lowFront"), w.get("lowBack"));
    if more_low < 0.0 || more_f < low_f || more_b < low_b {
        return Err("There is less ease than that: make the values smaller".into());
    }
    // From the underarm at the front over the top to the one at the back.
    let notch_f = f.low;
    let half_f = notch_f + 0.5 * high_f + low_f;
    let top = notch_f + high_f + more_f;
    let notch_b = cap - b.low - more_low;
    let half_b = notch_b - 0.5 * high_b - low_b;
    let mut out = Outcome::default();
    out.say("Both armholes", f.armhole + b.armhole, Unit::Cm);
    out.say("Cap of the sleeve", cap, Unit::Cm);
    out.say("Ease of the cap", ease, Unit::Cm);
    out.say("Ease, part of the armhole", 100.0 * part, Unit::Percent);
    out.say("Ease from the front notch to the shoulder", more_f, Unit::Cm);
    out.say("Ease from the shoulder to the back notch", more_b, Unit::Cm);
    out.say("Ease from the back notch to the side seam", more_low, Unit::Cm);
    out.say("Shoulder notch beside the top of the cap by", (top - far_along(&arm.now.cap, arm.top)).abs(), Unit::Cm);
    let mut add = |piece: usize, places: Vec<Point>| -> Res<()> {
        let given = w.input.pieces.get(piece).ok_or(NO_ROOM)?;
        let new = |p: &Point| given.notches.iter().all(|n| n.distance(*p) > 0.1);
        out.changes.push(Change { piece, notches: places.into_iter().filter(new).collect(), ..Change::default() });
        Ok(())
    };
    add(f.number, vec![f.back(f.notch), halfway(&f)?])?;
    add(b.number, vec![b.back(b.notch), halfway(&b)?])?;
    let on_cap = [notch_f, half_f, top, half_b, notch_b].into_iter().map(|cm| on(&arm.now.cap, cm)).collect::<Res<Vec<_>>>()?;
    add(arm.number(), on_cap)?;
    if 100.0 * part > 10.5 {
        out.notes.push("This is more ease than most cloth takes: 7 to 10 percent are usual");
    }
    out.notes.push("Delete older notches on the cap that lie elsewhere");
    Ok(out)
}
