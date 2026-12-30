//! The cap for armholes that got longer: wider by a wedge at the top, and higher.

use super::super::plain::CHANGED;
use super::super::walk::along;
use super::super::{BACK, CAP, FRONT, found, swapped};
use super::read::{Res, any, finished, lifted};
use crate::book::{Ask, Field, Kind, NO_ROOM, Outcome, Pick, Unit, Work};
use crate::lay_on::run::at;
use crate::spread::Opening;

pub const KEY: &str = "longerCap";

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Sleeve for Longer Armholes",
        chapter: CHANGED,
        about: "The cap is opened and raised by as much as the armholes got longer; the hem stays.",
        asks: vec![Ask::one(Pick::Seam, CAP), Ask::maybe(Pick::Seam, FRONT), Ask::maybe(Pick::Seam, BACK)],
        fields: vec![
            Field::cm("longer", "Armholes Longer Together by", 4.0, 0.3, 12.0),
            Field::choice("side", "Longer", &[("both", "In Front and Behind"), ("front", "Only in Front")]),
            Field::number("height", "Part of It That Goes into the Height", Unit::Percent, 33.3, 0.0, 60.0).with("side", 0),
            swapped(),
        ],
    }
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let mut arm = any(w, 0)?;
    let hole = |i: usize| w.taken(i).map(|(t, g)| found::body(t, g, i - 1, None, 0)).transpose();
    let holes = [hole(1)?, hole(2)?];
    let longer = w.get("longer");
    let front = w.count("side") == 1;
    let raise = if front { 0.0 } else { 0.01 * w.get("height") * longer };
    let before = arm.cap_length();
    let behind = before - along(&arm.now.cap, arm.top).ok_or(NO_ROOM)?;
    arm.open(&[Opening { start: arm.top, end: arm.middle, at_start: longer - raise, at_end: 0.0 }])?;
    lifted(&mut arm, raise)?;
    let mut out = Outcome::default();
    let cap = arm.cap_length();
    out.say("Cap before", before, Unit::Cm);
    out.say("Cap of the sleeve", cap, Unit::Cm);
    out.say("Opened at the cap", longer - raise, Unit::Cm);
    out.say("Cap raised by", raise, Unit::Cm);
    if let [Some(f), Some(b)] = &holes {
        out.say("Both armholes", f.armhole + b.armhole, Unit::Cm);
        out.say("Ease of the cap", cap - f.armhole - b.armhole, Unit::Cm);
    } else {
        out.notes.push("Click both armholes too, to see whether the cap fits them");
    }
    arm.seams_said(&mut out);
    out.notes.push("The new notch on the cap meets the shoulder seam");
    let top = if front { at(&arm.now.cap, cap - behind).ok_or(NO_ROOM)? } else { arm.top };
    let mut change = finished(&mut arm)?;
    change.notches.push(top);
    out.changes.push(change);
    Ok(out)
}
