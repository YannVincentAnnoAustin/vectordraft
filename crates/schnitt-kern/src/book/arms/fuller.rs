//! Sleeves that are opened: at the cap for gathers there, at the hem for a wide or a bell-shaped one, or at
//! both. An elbow dart is closed for the width at the cap first.

use kurbo::Point;

use super::laid::sewn;
use super::set_in::{Arm, dart_in};
use super::walk::along;
use crate::book::{Kind, NO_ROOM, Outcome, Unit, Work};
use crate::cut::Amount;
use crate::lay_on::run::{at, long};
use crate::spread::Opening;

const LEFT_OUT: &str = "The elbow dart was left out: its width goes into the hem";
const CLOSED: &str = "The elbow dart was closed: its width goes into the cap";
const PART: &str = "Only a part of the elbow dart was needed for the cap: the rest of it is still at the hem";

/// The kinds made here, with the cuts, the width at cap and hem, how far the cap goes up and the hem down.
const KINDS: [(&str, &str, &str, [f64; 5]); 4] = [
    (
        "clubSleeve",
        "Sleeve with Gathers at the Cap",
        "The sleeve is opened at the cap for gathers and stays narrow at the hem.",
        [1.0, 8.0, 0.0, 4.0, 0.0],
    ),
    ("puffSleeve", "Puff Sleeve", "The sleeve is opened at the cap and at the hem, and gathered at both.", [3.0, 18.0, 18.0, 3.0, 2.5]),
    ("bishopSleeve", "Sleeve Gathered into a Cuff", "The sleeve is opened at the hem; the cap stays as long as it is.", [3.0, 0.0, 18.0, 0.0, 1.5]),
    ("bellSleeve", "Bell Sleeve", "The hem is opened so far that it falls in folds; the cap stays as long as it is.", [4.0, 0.0, 26.0, 0.0, 0.0]),
];

pub fn kinds() -> Vec<Kind> {
    use crate::book::Field as F;
    let one = |(key, label, about, [count, cap, hem, raise, drop]): (_, _, _, [f64; 5])| Kind {
        key,
        label,
        chapter: super::plain::FULLER,
        about,
        asks: super::plain::asks(),
        fields: vec![
            F::cm("cap", "Widen the Cap by", cap, 0.0, 60.0),
            F::cm("hem", "Widen the Hem by", hem, 0.0, 120.0),
            F::count("cuts", "Number of Cuts", count, 1.0, 12.0),
            F::cm("raise", "Raise the Cap by", raise, 0.0, 12.0),
            F::cm("drop", "Lower the Hem in the Middle by", drop, 0.0, 8.0),
        ],
    };
    KINDS.into_iter().map(one).collect()
}

pub fn has(key: &str) -> bool {
    KINDS.iter().any(|k| k.0 == key)
}

pub fn run(w: &Work<'_>, arm: &mut Arm, armholes: Option<f64>) -> Result<Outcome, String> {
    let mut out = Outcome::default();
    let (cap, hem) = (w.get("cap"), w.get("hem"));
    let (raise, drop) = (w.get("raise"), w.get("drop"));
    let before = (arm.cap_length(), sewn(&arm.now.hem));
    let mut open = cap;
    let mut turned = false;
    if let Some(tip) = arm.dart().filter(|_| cap > 0.0) {
        let was = arm.across();
        let wide = arm.turn_dart(tip, arm.top, Amount::Cm(cap))?;
        arm.level(was);
        Arm::fill(&mut arm.now.cap);
        open = (cap - wide).max(0.0);
        turned = true;
        out.notes.push(if arm.dart().is_some() { PART } else { CLOSED });
    }
    if dart_in(&arm.now.hem).is_some() && (hem > 0.0 || drop > 0.0) {
        Arm::fill(&mut arm.now.hem);
        out.notes.push(LEFT_OUT);
    }
    // What the filled darts leave is a new outline.
    if open < 0.01 {
        open = 0.0;
    }
    if open > 0.0 || hem > 0.0 {
        let lines = lines(arm, w.count("cuts").max(1), open, hem).ok_or(NO_ROOM)?;
        arm.open(&lines)?;
    }
    if cap > 0.0 || raise > 0.0 {
        arm.new_cap(raise)?;
    } else {
        arm.smooth_cap(before.0);
    }
    if dart_in(&arm.now.hem).is_none() && (cap > 0.0 || hem > 0.0 || drop > 0.0 || turned) {
        arm.new_hem(drop);
    }
    arm.sound()?;
    let now = (arm.cap_length(), sewn(&arm.now.hem));
    out.say("Cap before", before.0, Unit::Cm);
    out.say("Cap of the sleeve", now.0, Unit::Cm);
    match armholes {
        Some(hole) => out.say("Gathers at the cap", now.0 - hole, Unit::Cm),
        None => out.say("Cap longer by", now.0 - before.0, Unit::Cm),
    }
    out.say("Hem before", before.1, Unit::Cm);
    out.say("Hem", now.1, Unit::Cm);
    arm.seams_said(&mut out);
    let mut change = arm.change();
    if cap > 0.0 {
        change.notches = marks(w, arm);
    }
    out.changes.push(change);
    Ok(out)
}

/// `count` lines from the cap between the notches down to the hem.
fn lines(arm: &Arm, count: usize, cap: f64, hem: f64) -> Option<Vec<Opening>> {
    let edge = &arm.now.cap;
    let (a, b) = (along(edge, arm.notches[0])?, along(edge, arm.notches[1])?);
    let low = long(&arm.now.hem);
    let n = count as f64;
    let line = |k: usize| {
        let t = (k as f64 + 0.5) / n;
        // The hem runs from the back to the front.
        Some(Opening { start: at(edge, a + t * (b - a))?, end: at(&arm.now.hem, (1.0 - t) * low)?, at_start: cap / n, at_end: hem / n })
    };
    (0..count).map(line).collect()
}

/// New notches where the gathers begin and end, and at the top, unless the sleeve has them already.
fn marks(w: &Work<'_>, arm: &Arm) -> Vec<Point> {
    let known = w.taken(0).map_or(0, |(_, g)| g.notches.len());
    if known > 0 { vec![] } else { vec![arm.notches[0], arm.top, arm.notches[1]] }
}
