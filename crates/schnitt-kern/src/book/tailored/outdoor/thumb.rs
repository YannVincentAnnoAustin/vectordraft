//! A double cuff whose seam is left open for the thumb.

use kurbo::{Point, Vec2};

use super::CHAPTER;
use crate::book::arms::fitting::read::{Res, drawn, finished, hanging, on, whole};
use crate::book::details::draw::{fold, rect};
use crate::book::{Ask, Field, Kind, Look, Outcome, Part, Pick, Unit, Work};
use crate::lay_on::run::{end, long};
use crate::shape::Line;

pub const KEY: &str = "thumbCuff";

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Cuff with a Thumb Hole",
        chapter: CHAPTER,
        about: "A double cuff as long as the hem of the sleeve; its seam stays open for the thumb.",
        asks: vec![Ask::one(Pick::Seam, "Hem of the sleeve")],
        fields: vec![
            Field::cm("cuffHigh", "Height of the Cuff", 12.0, 5.0, 25.0),
            Field::tick("asHem", "As Long as the Hem", true),
            Field::cm("cuffLong", "Length of the Cuff", 22.0, 10.0, 60.0).with("asHem", 0),
            Field::cm("holeUp", "Thumb Hole above the Lower Edge by", 2.0, 0.5, 15.0),
            Field::cm("holeLong", "Length of the Thumb Hole", 5.0, 2.0, 12.0),
            Field::cm("seamAt", "Seam of the Cuff beside the Sleeve Seam by", 4.0, 0.0, 15.0),
            Field::tick("swapped", "Front and Back of the Sleeve Swapped", false),
        ],
    }
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let mut out = Outcome::default();
    let mut arm = whole(w, 0, &mut out)?;
    let hem = arm.now.hem.clone();
    let (wide, high) = (long(&hem), w.get("cuffHigh"));
    let cuff = if w.on("asHem") { wide } else { w.get("cuffLong") };
    if cuff > wide + 1e-6 {
        return Err("The cuff is longer than the hem of the sleeve".into());
    }
    let (up, hole, at) = (w.get("holeUp"), w.get("holeLong"), w.get("seamAt"));
    if up + hole > high - 0.5 {
        return Err("The thumb hole does not fit into the height of the cuff".into());
    }
    if at > 0.5 * wide {
        return Err("The seam of the cuff lies too far from the sleeve seam".into());
    }
    // The hem runs from the back to the front.
    let there = on(&hem, wide - at)?;
    let mut change = finished(&mut arm)?;
    change.notches.push(there);
    out.changes.push(change);
    let mut part = Part::new("Bündchen mit Daumenloch", rect(cuff, 2.0 * high));
    part.lines.push(fold(Point::new(0.0, high), Point::new(cuff, high)));
    for x in [0.0, cuff] {
        for side in [-1.0, 1.0] {
            let ends = [up, up + hole].map(|y| Point::new(x, high + side * y));
            part.lines.push(drawn(Line::polyline(ends), "Daumenloch", Look::Cut));
            part.notches.extend(ends);
        }
    }
    // The place of the sleeve seam on the edge that is sewn on.
    part.notches.extend([0.0, 2.0 * high].map(|y| Point::new(at * cuff / wide, y)).into_iter().filter(|p| p.x > 0.1));
    let down = -arm.up();
    let across = -arm.to_back();
    let put = crate::book::details::draw::frame(end(&hem) + down * 4.0 - across * cuff, across, down);
    out.parts.push(hanging(part, Vec2::new(0.0, 1.0), 2).turned(put));
    out.say("Hem of the sleeve", wide, Unit::Cm);
    out.say("Length of the cuff", cuff, Unit::Cm);
    if wide - cuff > 0.05 {
        out.say("Stretch the cuff or ease the hem by", wide - cuff, Unit::Cm);
    }
    out.say("Thumb hole", hole, Unit::Cm);
    out.notes.push("Shorten the sleeve if the cuff is to cover the hand only halfway");
    Ok(out)
}
