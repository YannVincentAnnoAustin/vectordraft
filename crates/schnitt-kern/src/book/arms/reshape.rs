//! The armhole lowered, the shoulder raised or changed in width, and the sleeve that is set in made to fit.

use super::laid::{bodies, noted, sleeve};
use super::set_in::Arm;
use super::walk::origins;
use super::{BACK, CAP, FRONT, notches, swapped};
use crate::book::{Ask, Change, Field, Kind, Outcome, Pick, Unit, Work};
use crate::lay_on::{Reshape, reshape};
use crate::shape::Line;

pub const KEY: &str = "armhole";
pub const CHAPTER: &str = "Armhole and Shoulder";

pub fn kind() -> Kind {
    let mut fields = vec![
        Field::cm("deepen", "Lower the Armhole by", 3.0, 0.0, 9.0),
        Field::number("widen", "Widen the Side, Part of the Lowering", Unit::Percent, 33.0, 25.0, 50.0),
        Field::number("share", "Lower the Sleeve, Part of the Lowering", Unit::Percent, 50.0, 50.0, 67.0),
        Field::cm("hem", "Widen the Side at the Hem by", 0.0, -3.0, 4.0),
        Field::cm("raise", "Raise the Shoulder by", 0.0, 0.0, 2.0),
        Field::cm("shoulder", "Make the Shoulder Longer by", 0.0, -4.0, 4.0),
        Field::cm("open", "Open the Sleeve at the Cap by", 0.0, 0.0, 6.0),
    ];
    fields.extend(notches(true));
    fields.push(swapped());
    Kind {
        key: KEY,
        label: "Lower or Widen the Armhole",
        chapter: CHAPTER,
        about: "Armhole and shoulder of front and back change together, and the sleeve is made to fit.",
        asks: vec![Ask::one(Pick::Seam, FRONT), Ask::one(Pick::Seam, BACK), Ask::maybe(Pick::Seam, CAP)],
        fields,
    }
}

pub fn run(w: &Work<'_>) -> Result<Outcome, String> {
    let at = bodies(w, 0)?;
    if at.iter().any(|b| !b.shifts.is_empty()) {
        return Err("A dart lies in the armhole, the shoulder or the neck: move it to the waist or to the side first".into());
    }
    let mut arm = if w.all(2).is_empty() { None } else { Some(Arm::of(&sleeve(w, 2, Some(&at))?)?) };
    let before = arm.as_ref().map(Arm::cap_length);
    // Opened first, so that the new underarm is drawn on the wider sleeve.
    let open = w.get("open");
    if let Some(a) = arm.as_mut().filter(|_| open > 0.0) {
        a.loosen(open)?;
    }
    let share = |key| 0.01 * w.get(key);
    let r = Reshape {
        deepen: w.get("deepen"),
        widen: share("widen"),
        share: share("share"),
        raise: w.get("raise"),
        shoulder: w.get("shoulder"),
        hem: w.get("hem"),
    };
    let same = Reshape { deepen: 0.0, raise: 0.0, shoulder: 0.0, hem: 0.0, ..r };
    let marks = arm.as_ref().map(Arm::whole);
    let of = |r: &Reshape| reshape([&at[0].body(), &at[1].body()], marks.as_ref(), r).map_err(|e| e.to_string());
    let ((old, _), (new, sleeve)) = (of(&same)?, of(&r)?);
    let mut out = Outcome::default();
    for ((b, old), new) in at.iter().zip(&old).zip(&new) {
        let outline = new.outline();
        let pairs: Vec<(&Line, &Line)> = new.0.iter().zip(&old.0).collect();
        let segments = origins(&outline, &b.was, &pairs);
        out.changes.push(Change { piece: b.number, outline: Some(outline), segments, ..Change::default() });
    }
    let holes = [new[0].long(1, 2), new[1].long(1, 2)];
    let was = at[0].armhole + at[1].armhole;
    out.say("Both armholes before", was, Unit::Cm);
    out.say("Armhole, front", holes[0], Unit::Cm);
    out.say("Armhole, back", holes[1], Unit::Cm);
    if let (Some(arm), Some(before), Some(e)) = (&mut arm, before, sleeve) {
        arm.take(&e);
        let cap = arm.cap_length();
        out.say("Cap of the sleeve", cap, Unit::Cm);
        out.say("Ease of the cap before", before - was, Unit::Cm);
        out.say("Ease of the cap", cap - holes[0] - holes[1], Unit::Cm);
        arm.seams_said(&mut out);
        out.changes.push(arm.change());
    }
    out.say("Side seam, front", new[0].long(3, 3), Unit::Cm);
    out.say("Side seam, back", new[1].long(3, 3), Unit::Cm);
    noted(w, &at, &mut out);
    Ok(out)
}
