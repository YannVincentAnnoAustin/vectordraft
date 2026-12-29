//! The set-in sleeve for a shoulder raised by a pad: opened at the cap in front and behind, and with a higher cap.

use super::plain::{CHANGED, asks};
use super::set_in::Arm;
use super::walk::along;
use crate::book::{Field, Inner, Kind, NO_ROOM, Outcome, Unit, Work};
use crate::cut::divide_at;
use crate::lay_on::run::{at, long, solve};
use crate::shape::{Line, inside};
use crate::split::meetings;
use crate::spread::Opening;

pub const KEY: &str = "padSleeve";

/// The front gets a third of what the shoulder is raised by, and the back the rest.
const FRONT: f64 = 1.0 / 3.0;

const FIT: &[(&str, &str)] = &[("pad", "As the Pad Asks"), ("ease", "As the Armholes Ask")];

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Sleeve for Shoulder Pads",
        chapter: CHANGED,
        about: "The cap gets higher and is opened in front and behind, to fit a shoulder that was raised for a pad.",
        asks: asks(),
        fields: vec![
            Field::cm("pad", "The Pad Raises Front and Back Together by", 2.25, 0.0, 8.0),
            Field::number("high", "Raise the Cap, Part of the Pad's Height", Unit::Percent, 50.0, 0.0, 100.0),
            Field::choice("fit", "Width of the Cap", FIT),
            Field::cm("front", "Front Armhole Opened by", 0.0, 0.0, 4.0).with("fit", 0),
            Field::cm("back", "Back Armhole Opened by", 0.0, 0.0, 4.0).with("fit", 0),
            Field::cm("less", "Less for the Ease, in Front and Behind", 0.5, 0.0, 2.0).with("fit", 0),
            Field::cm("ease", "Ease of the Cap", 3.0, 0.0, 8.0).with("fit", 1),
        ],
    }
}

pub fn run(w: &Work<'_>, arm: &mut Arm, armholes: Option<f64>) -> Result<Outcome, String> {
    let before = arm.cap_length();
    let pad = w.get("pad");
    let raise = 0.01 * w.get("high") * pad;
    let was = arm.clone();
    let made = |open: [f64; 2]| {
        let mut arm = was.clone();
        opened(&mut arm, open)?;
        if raise > 0.0 || open.iter().any(|o| *o > 0.0) {
            arm.new_cap(raise)?;
        }
        Ok::<Arm, String>(arm)
    };
    let mut out = Outcome::default();
    let open = if w.count("fit") == 1 {
        let hole = armholes.ok_or("Click both armholes too: the cap is made to fit them")?;
        let aim = hole + w.get("ease");
        let shared = |all: f64| [all * FRONT, all * (1.0 - FRONT)];
        let off = |all: f64| made(shared(all)).ok().map(|a| a.cap_length() - aim);
        if off(0.0).is_some_and(|o| o >= 0.0) {
            out.notes.push("The cap is long enough without opening it: raise it less for less ease");
            [0.0; 2]
        } else {
            shared(solve(off, 0.0, 0.5, [0.0, 12.0]).ok_or("The cap is far too short for these armholes: give it less ease")?)
        }
    } else {
        let less = w.get("less");
        [(w.get("front") + FRONT * pad - less).max(0.0), (w.get("back") + (1.0 - FRONT) * pad - less).max(0.0)]
    };
    *arm = made(open)?;
    within(arm);
    out.say("Cap before", before, Unit::Cm);
    out.say("Opened in front", open[0], Unit::Cm);
    out.say("Opened behind", open[1], Unit::Cm);
    out.say("Cap raised by", raise, Unit::Cm);
    match armholes {
        Some(hole) => out.say("Ease of the cap before", before - hole, Unit::Cm),
        None => out.notes.push("Click both armholes too, to see whether the cap fits them"),
    }
    out.notes.push("Raise the shoulders of front and back first, with Raise and Widen the Shoulder");
    Ok(out)
}

/// Lines that reach out over the new cap end at it.
fn within(arm: &mut Arm) {
    let outline = arm.now.outline();
    let area = outline.to_path();
    let trimmed = |i: Inner| {
        let parts = divide_at(&i.line, &meetings(&i.line, &outline));
        let divided = i.divided || parts.len() > 1;
        let on = |l: &Line| at(l, 0.5 * long(l)).is_some_and(|p| inside(&area, p) || outline.nearest(p).is_some_and(|n| n.distance < 0.02));
        parts.into_iter().filter(on).map(|line| Inner { line, from: i.from, divided }).collect::<Vec<_>>()
    };
    arm.inner = std::mem::take(&mut arm.inner).into_iter().flat_map(trimmed).collect();
}

/// Opened at the cap in front and behind and not at the hem. Behind it runs to the elbow dart when there is one at the hem,
/// which gets smaller.
fn opened(arm: &mut Arm, open: [f64; 2]) -> Result<(), String> {
    let hem = &arm.now.hem;
    let (whole, middle) = (long(hem), along(hem, arm.middle).ok_or(NO_ROOM)?);
    let dart = super::set_in::dart_in(hem).and_then(|i| hem.nodes.get(i)).map(|n| n.p);
    // The hem runs from the back to the front.
    let ends = [at(hem, 0.5 * (middle + whole)), dart.or_else(|| at(hem, 0.5 * middle))];
    let cap = &arm.now.cap;
    let top = along(cap, arm.top).ok_or(NO_ROOM)?;
    let mut lines = vec![];
    for ((notch, end), cm) in arm.notches.into_iter().zip(ends).zip(open) {
        let from = along(cap, notch).ok_or(NO_ROOM)?;
        let start = at(cap, 0.5 * (from + top)).ok_or(NO_ROOM)?;
        if cm > 1e-6 {
            lines.push(Opening { start, end: end.ok_or(NO_ROOM)?, at_start: cm, at_end: 0.0 });
        }
    }
    if lines.is_empty() { Ok(()) } else { arm.open(&lines) }
}
