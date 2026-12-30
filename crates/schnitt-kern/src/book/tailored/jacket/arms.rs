//! What becomes of the armhole: a jacket loses its sleeves, or its shoulder pads.

use super::body::{half, panel};
use super::hole::{How, New};
use crate::book::darts::shared::Res;
use crate::book::shape::torso::{Role, Torso};
use crate::book::{Ask, Field, Kind, Outcome, Pick, Unit, Work};
use crate::lay_on::run::long;
use crate::shape::SAME;

pub fn sleeveless() -> Kind {
    Kind {
        key: "sleeveless",
        label: "Jacket Without Sleeves",
        chapter: "Jackets",
        about: "Makes a sleeveless jacket or a waistcoat of a jacket: slimmer with a deeper armhole, or with wider shoulders.",
        asks: vec![
            Ask::one(Pick::Seam, "Armhole of the front"),
            Ask::one(Pick::Seam, "Armhole of the back"),
            Ask::maybe(Pick::Seam, "Armhole of the side piece"),
        ],
        fields: vec![
            Field::choice("form", "Form", &[("slim", "Closer to the Body"), ("wide", "Wider Shoulders")]),
            Field::cm("slim", "Front and Back Slimmer by Each", 1.5, 0.0, 5.0).starting("form", &[1.5, 0.0]),
            Field::cm("slimPanel", "Side Piece Slimmer by", 0.5, 0.0, 5.0).starting("form", &[0.5, 0.0]),
            Field::cm("deeper", "Armhole Deeper by", 2.0, 0.0, 12.0).starting("form", &[2.0, 5.0]),
            Field::cm("longer", "Shoulder Longer by", 0.0, -6.0, 10.0).starting("form", &[0.0, 4.0]),
            Field::cm("outFront", "Armhole of the Front Out by", 0.0, -4.0, 6.0).starting("form", &[0.0, 1.3]),
            Field::cm("outBack", "Armhole of the Back Out by", 0.0, -4.0, 6.0).starting("form", &[0.0, 2.0]),
        ],
    }
}

pub fn no_pad() -> Kind {
    Kind {
        key: "noPad",
        label: "Shoulder Without Pads",
        chapter: "Jackets",
        about: "Takes the height for the pads off the shoulder and draws the armhole anew.",
        asks: vec![Ask::one(Pick::Seam, "Shoulder of the front"), Ask::one(Pick::Seam, "Shoulder of the back")],
        fields: vec![
            Field::choice("padForm", "Form", &[("plain", "Plain"), ("dropped", "Wide and Dropped")]),
            Field::cm("lower", "End of the Shoulder Lower by", 0.7, 0.0, 4.0).starting("padForm", &[0.7, 0.5]),
            Field::cm("reach", "Shoulder Longer by", -0.5, -4.0, 8.0).starting("padForm", &[-0.5, 3.0]),
        ],
    }
}

fn two<'a>(w: &Work<'a>, role: Role) -> Res<[Torso<'a>; 2]> {
    let both = [half(w, 0, role)?, half(w, 1, role)?];
    let [a, b] = &both;
    if a.base.index == b.base.index { Err("Click two pieces, the front and the back".into()) } else { Ok(both) }
}

pub fn run_no_pad(w: &Work<'_>) -> Res<Outcome> {
    let [front, back] = two(w, Role::Shoulder)?;
    let mut out = Outcome::default();
    for (t, names) in [(front, ["Shoulder of the front", "Armhole of the front"]), (back, ["Shoulder of the back", "Armhole of the back"])] {
        let mut new = New::of(t, How { lower: w.get("lower"), longer: w.get("reach"), ..How::default() })?;
        new.hollow()?;
        out.changes.push(new.change());
        out.say(names[0], new.bare(), Unit::Cm);
        out.say(names[1], long(&new.hole), Unit::Cm);
    }
    out.notes.push("The armhole has another length now: change the cap of the sleeve too");
    Ok(out)
}

pub fn run_sleeveless(w: &Work<'_>) -> Res<Outcome> {
    let [front, back] = two(w, Role::Armhole)?;
    let slim = w.get("slim");
    let how = |out: &str| How {
        narrower: slim,
        longer: w.get("longer"),
        deeper: w.get("deeper"),
        out: (w.get("longer") != 0.0 || w.get(out) != 0.0).then(|| w.get(out)),
        wide: w.count("form") == 1,
        ..How::default()
    };
    let third = if w.all(2).is_empty() { None } else { Some(panel(w, 2)?) };
    let indices: Vec<usize> = [&front, &back].into_iter().chain(&third).map(|t| t.base.index).collect();
    if third.is_some() && indices.get(2).is_some_and(|i| indices.iter().take(2).any(|k| k == i)) {
        return Err("Click the armhole of a side piece that lies between the front and the back".into());
    }
    let mut out = Outcome::default();
    let mut front = New::of(front, how("outFront"))?;
    let mut back = New::of(back, how("outBack"))?;
    front.hollow()?;
    out.say("Shoulder of the front", front.bare(), Unit::Cm);
    out.say("Shoulder of the back", back.bare(), Unit::Cm);
    let mut hole = 0.0;
    if let Some(panel) = &third {
        let differ = front.before[2] - long(&panel.run(Role::Side));
        let side = back.hollow_with(panel, w.get("slimPanel"))?;
        front.even_side(long(&side.front) + differ);
        hole += long(&back.hole) + long(&side.hole);
        out.say("Seam of the front to the side piece", front.side_length(), Unit::Cm);
        out.say("Seam of the side piece to the front", long(&side.front), Unit::Cm);
        out.say("Seam of the back to the side piece", back.side_length(), Unit::Cm);
        out.say("Seam of the side piece to the back", long(&side.seam), Unit::Cm);
        out.changes = vec![front.change(), back.change(), side.change(panel)];
    } else {
        // What was as long before is so again.
        back.hollow()?;
        let differ = back.before[2] - front.before[2];
        let want = front.side_length() + differ;
        if (back.side_length() - want).abs() > SAME {
            back.even_side(want);
        }
        hole += long(&back.hole);
        out.say("Side seam of the front", front.side_length(), Unit::Cm);
        out.say("Side seam of the back", back.side_length(), Unit::Cm);
        out.changes = vec![front.change(), back.change()];
        if front.before[2] > 0.0 && differ.abs() > 3.0 {
            out.notes.push("The side seams have different lengths: click the side piece too if the jacket has one");
        }
    }
    hole += long(&front.hole);
    out.say("Armhole all around", hole, Unit::Cm);
    out.notes.push("The armhole is finished with a facing or the lining");
    if slim > 0.0 {
        out.notes.push("Waist and hem get slimmer by the same: check them on the body");
    }
    Ok(out)
}
