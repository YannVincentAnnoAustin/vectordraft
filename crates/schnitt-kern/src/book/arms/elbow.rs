//! What becomes of the dart from the hem to the elbow: a dart in the back seam, or width in the hem.

use kurbo::Point;

use super::fitting::read::{Res, on, swung};
use super::set_in::{Arm, dart_in};
use crate::book::{Field, NO_ROOM, Outcome, Unit, Work};
use crate::cut::Amount;
use crate::lay_on::run::{at, end, far_along, hit, long, start, straight};
use crate::shape::{Line, backwards};

const TO: &[(&str, &str)] =
    &[("seam", "Into the Back Seam"), ("straight", "Into the Hem, with Straight Seams"), ("wide", "Into the Hem, and Each Seam Out by Half of It")];

pub fn fields() -> Vec<Field> {
    vec![
        Field::choice("to", "The Dart Goes", TO),
        Field::cm("up", "Dart Above the Elbow", 0.0, -8.0, 8.0).with("to", 0),
        Field::cm("inward", "Seams In at the Elbow by", 0.5, 0.0, 1.5).with("to", 1),
    ]
}

pub fn run(w: &Work<'_>, arm: &mut Arm) -> Res<Outcome> {
    let i = dart_in(&arm.now.hem).ok_or("There is no elbow dart at the hem of this sleeve")?;
    let tip = arm.now.hem.nodes.get(i).map(|n| n.p).ok_or(NO_ROOM)?;
    let mut out = Outcome::default();
    let was = super::laid::sewn(&arm.now.hem);
    let leg = |k: usize| arm.now.hem.nodes.get(k).map(|n| n.p).ok_or(NO_ROOM);
    let wide = leg(i - 1)?.distance(leg(i + 1)?);
    match w.count("to") {
        0 => {
            let edge = &arm.now.back;
            let level = far_along(edge, tip);
            let to = at(edge, level - w.get("up")).ok_or(NO_ROOM)?;
            let wide = arm.turn_dart(tip, to, Amount::Percent(100.0))?;
            arm.new_hem(0.0);
            out.say("Dart in the seam", wide, Unit::Cm);
        }
        1 => {
            Arm::fill(&mut arm.now.hem);
            straightened(arm, tip, w.get("inward"))?;
            told(&mut out, was, wide);
        }
        _ => {
            Arm::fill(&mut arm.now.hem);
            swung(arm, 0.5 * wide)?;
            arm.new_hem(0.0);
            told(&mut out, was, wide);
        }
    }
    out.say("Hem", long(&arm.now.hem), Unit::Cm);
    Ok(out)
}

fn told(out: &mut Outcome, was: f64, wide: f64) {
    out.say("Hem before", was, Unit::Cm);
    out.say("Width of the dart", wide, Unit::Cm);
    out.notes.push("The dart is not sewn any more: the sleeve hangs looser below the elbow");
}

/// Both seams straight from the underarm to the hem, through a point `inward` of where they were at the elbow, and
/// equally long.
fn straightened(arm: &mut Arm, tip: Point, inward: f64) -> Res<()> {
    let across = arm.to_back();
    let front = backwards(&arm.now.front);
    let length = long(&front);
    let made = |seam: &Line, out: kurbo::Vec2| -> Res<Line> {
        // As high as the elbow, seen from the middle of the sleeve.
        let elbow = on(seam, hit(seam, tip, out).ok_or(NO_ROOM)?)? - out * inward;
        let a = start(seam);
        Ok(straight(a, a + (elbow - a).normalize() * length))
    };
    let (f, b) = (made(&front, -across)?, made(&arm.now.back, across)?);
    arm.now.hem = straight(end(&b), end(&f));
    arm.now.back = b;
    arm.now.front = backwards(&f);
    arm.new_hem(0.0);
    Ok(())
}
