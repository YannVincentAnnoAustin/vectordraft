//! Both seams of a sleeve in one piece equally slanted and equally long.

use kurbo::{Point, Vec2};

use super::super::plain::CHANGED;
use super::super::{CAP, swapped};
use super::read::{Res, any, finished, seam_to};
use crate::book::{Ask, Kind, Outcome, Pick, Unit, Work};
use crate::lay_on::run::{end, long, pulled, start};
use crate::shape::{Line, backwards};

pub const KEY: &str = "evenSeams";

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Even Out the Sleeve Seams",
        chapter: CHANGED,
        about: "Both seams under the arm get the same slant and the same length; the hem stays as wide as it is.",
        asks: vec![Ask::one(Pick::Seam, CAP)],
        fields: vec![swapped()],
    }
}

/// How far a seam, down from the underarm, comes in to the hem, and its other direction.
fn inwards(seam: &Line, across: Vec2) -> f64 {
    (end(seam) - start(seam)).dot(across)
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let mut arm = any(w, 0)?.in_one()?;
    let up = w.taken(0).and_then(|(_, g)| g.up).filter(|v| v.hypot() > 1e-6).map_or_else(|| arm.up(), Vec2::normalize);
    let up = if up.dot(arm.up()) < 0.0 { -up } else { up };
    // From the front to the back.
    let across = Vec2::new(-up.y, up.x);
    let across = if across.dot(arm.to_back()) < 0.0 { -across } else { across };
    if up.dot(arm.up()) < 0.7 {
        return Err("The arrow for the grain must run along the sleeve".into());
    }
    let mut out = Outcome::default();
    let front = backwards(&arm.now.front);
    let (a, b) = (inwards(&front, across), inwards(&arm.now.back, -across));
    let half = 0.5 * (a + b);
    out.say("Front seam came in before by", a, Unit::Cm);
    out.say("Back seam came in before by", b, Unit::Cm);
    out.say("Both seams come in by", half, Unit::Cm);
    out.say("Hem before", super::super::laid::sewn(&arm.now.hem), Unit::Cm);
    let length = long(&arm.now.back);
    if (a - b).abs() < 0.05 && (length - long(&front)).abs() < 0.05 {
        out.notes.push("Both seams were even already: only the hem is new, square to them");
    }
    let back = seam_to(&arm.now.back, -across * (half - b), up, length)?;
    let front = seam_to(&front, across * (half - a), up, length)?;
    let (p, q): (Point, Point) = (end(&back), end(&front));
    if super::super::set_in::dart_in(&arm.now.hem).is_some() {
        return Err("A dart lies in the hem: close it or move it first".into());
    }
    let hem = crate::lay_on::run::pulled_at_start(&pulled(&arm.now.hem, q - end(&arm.now.hem)), p - start(&arm.now.hem));
    arm.now.hem = hem;
    arm.now.front = backwards(&front);
    arm.now.back = back;
    arm.new_hem(0.0);
    out.say("Hem", long(&arm.now.hem), Unit::Cm);
    arm.seams_said(&mut out);
    out.changes.push(finished(&mut arm)?);
    Ok(out)
}
