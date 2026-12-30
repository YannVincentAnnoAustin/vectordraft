//! How much longer or shorter front and back have to be for a posture, from two measures taken on the body.

use super::super::common::{BACK_HOLE, FRONT_HOLE, apart, with_shoulder};
use super::super::form::{Form, HOLE, NECK, SHOULDER, SIDEWAY};
use super::POSTURE;
use crate::book::darts::shared::Res;
use crate::book::{Field, Kind, Outcome, Unit, Work};

pub const KEY: &str = "balance";

/// The front takes this part of an upright posture, the back the rest.
const FRONT_TAKES: f64 = 0.6;
const ALIKE: f64 = 0.1;

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Check the Balance of Front and Back",
        chapter: POSTURE,
        about: "Compares the length of front and back with two measures of the body and says for which posture to change them, and by how much.",
        asks: vec![FRONT_HOLE, BACK_HOLE],
        fields: vec![
            Field::cm("backLength", "Measured from the Neck Bone Down to the Waist", 45.0, 25.0, 70.0),
            Field::cm("frontLength", "Measured from the Neck Bone over the Shoulder to the Front Waist", 55.0, 30.0, 90.0),
            Field::cm("lost", "Not Counted at the Shoulder", 1.25, 0.0, 4.0),
        ],
    }
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let (front, back) = (Form::body(w, 0)?, Form::body(w, 1)?);
    apart(&[&front, &back])?;
    with_shoulder(&back)?;
    let waist = |f: &Form<'_>| f.waist(SIDEWAY, f.finish(HOLE).y);
    let behind = waist(&back) - back.begin(NECK).y;
    let before = back.long(NECK) + waist(&front) - front.begin(SHOULDER).y - w.get("lost");
    if behind < 15.0 || before < 15.0 {
        return Err("Front and back have to reach down to the waist".into());
    }
    // As much as the back of the pattern is longer than the body, the front may be too.
    let want = w.get("frontLength") + behind - w.get("backLength");
    let more = want - before;
    let mut out = Outcome::default();
    out.say("Back of the pattern down to the waist", behind, Unit::Cm);
    out.say("Front of the pattern down to the waist", before, Unit::Cm);
    out.say("As long as the front should be", want, Unit::Cm);
    out.say("Difference in balance", more, Unit::Cm);
    if more.abs() <= ALIKE {
        out.notes.push("Front and back fit this body: nothing to change");
    } else if more > 0.0 {
        out.say("Make the front longer by", FRONT_TAKES * more, Unit::Cm);
        out.say("Make the back shorter by", (1.0 - FRONT_TAKES) * more, Unit::Cm);
        out.notes.push("This is an upright posture: change it with Posture: Upright, Stooped, Hollow Back");
    } else {
        out.say("Make the front shorter by", -0.5 * more, Unit::Cm);
        out.say("Make the back longer by", -0.5 * more, Unit::Cm);
        out.notes.push("This is a stooped posture: change it with Posture: Upright, Stooped, Hollow Back");
    }
    Ok(out)
}
