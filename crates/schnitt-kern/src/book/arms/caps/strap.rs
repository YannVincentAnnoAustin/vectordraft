//! A short puff sleeve with a seam along the upper arm, and a strap that covers it and the shoulder seam.

use kurbo::{Point, Vec2};

use super::CHAPTER;
use crate::book::arms::fitting::read::{Res, at_seams, finished, piece_of, whole};
use crate::book::arms::plain::{Seam, divided};
use crate::book::arms::top::Top;
use crate::book::arms::walk::{CURVE, Edge};
use crate::book::arms::{CAP, swapped};
use crate::book::details::draw::{button, fold, hole, rect};
use crate::book::{Ask, Field, Kind, NO_ROOM, Outcome, Part, Pick, Unit, Work};
use crate::lay_on::run::{at, cut, end, far_along, hit, long, start, straight};
use crate::shape::{Line, Node};

pub const KEY: &str = "strapPuff";

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Puff Sleeve with a Strap on the Seam",
        chapter: CHAPTER,
        about: "A short puff sleeve in two halves; a strap covers their seam and goes on over the shoulder seam to the neck.",
        asks: vec![Ask::one(Pick::Seam, CAP), Ask::maybe(Pick::Seam, "Shoulder seam of the front")],
        fields: vec![
            Field::cm("below", "Hem Below the Underarm", 8.0, 2.0, 30.0),
            Field::cm("widen", "Widen Each Half by", 4.0, 0.0, 15.0),
            Field::cm("aside", "Gathers on Each Side of the Seam over", 5.0, 2.0, 12.0),
            Field::cm("raise", "Raise the Cap by", 2.0, 0.0, 8.0),
            Field::cm("slit", "Slit at the Hem", 4.0, 0.0, 12.0),
            Field::cm("strapWide", "Width of the Strap", 3.0, 1.5, 8.0),
            Field::cm("onShoulder", "Length of the Strap on the Shoulder, without a Click", 12.0, 0.0, 25.0),
            Field::cm("cuffLong", "Length of the Cuff", 30.0, 15.0, 60.0),
            Field::cm("cuffHigh", "Height of the Cuff", 5.0, 2.0, 12.0),
            swapped(),
        ],
    }
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let mut out = Outcome::default();
    let mut arm = whole(w, 0, &mut out)?;
    out.notes.clear();
    // Cut off below the underarm, square to both seams.
    let below = w.get("below");
    let [back, front] = [long(&arm.now.back), long(&arm.now.front)];
    let [_, up] = at_seams(&arm, front - below).map_err(|_| "The sleeve is shorter than that already: move the hem up")?;
    if below > back - 0.5 {
        return Err("The sleeve is shorter than that already: move the hem up".into());
    }
    arm.now.back = piece_of(&arm.now.back, 0.0, below)?;
    arm.now.front = piece_of(&arm.now.front, up, front)?;
    arm.now.hem = straight(end(&arm.now.back), start(&arm.now.front));
    arm.new_hem(0.0);
    let down = (arm.middle - arm.top).normalize();
    let low = |arm: &crate::book::arms::set_in::Arm| hit(&arm.now.hem, arm.top, down).and_then(|cm| at(&arm.now.hem, cm)).ok_or(NO_ROOM);
    arm.middle = low(&arm)?;
    let widen = w.get("widen");
    let top = Top::of(&arm, 2, 2.0 * w.get("aside"), [2.0 * widen; 2])?;
    let middle = far_along(&arm.now.cap, arm.top);
    let first = far_along(&arm.now.cap, arm.notches[0]) + top.rest[0];
    let gathered = [middle - first, top.rest[1] - (middle - first)];
    if widen > 0.0 {
        arm.open(&top.cuts)?;
    }
    let centre = arm.top;
    top.drawn(&mut arm, w.get("raise"), Some(centre))?;
    arm.new_hem(0.0);
    arm.middle = low(&arm)?;
    finished(&mut arm)?;
    let [from, to, _] = top.on(&arm).ok_or(NO_ROOM)?;
    let gathers = [at(&arm.now.cap, from), at(&arm.now.cap, to)];
    let seam = straight(arm.top, arm.middle);
    let [hem_back, hem_front] = cut(&arm.now.hem, far_along(&arm.now.hem, arm.middle)).ok_or(NO_ROOM)?;
    let hems = long(&arm.now.hem);
    let [cap_front, cap_back] = cut(&arm.now.cap, far_along(&arm.now.cap, arm.top)).ok_or(NO_ROOM)?;
    let slit = w.get("slit");
    if slit > long(&seam) - 3.0 {
        return Err("The slit is too long for this sleeve: make it shorter".into());
    }
    let two = Seam { front: seam.clone(), back: seam.clone(), hem_front, hem_back };
    let made = divided(&arm, &two, &cap_front, &cap_back, ["Ärmel vorne", "Ärmel hinten"])?;
    out.says = made.says;
    for ((mut part, gather), (label, much)) in
        made.parts.into_iter().zip(gathers).zip([("Gather the front cap to", gathered[0]), ("Gather the back cap to", gathered[1])])
    {
        part.notches.extend(gather);
        part.notches.extend(at(&seam, long(&seam) - slit).filter(|_| slit > 0.0));
        out.say(label, much, Unit::Cm);
        out.parts.push(part);
    }
    let shoulder = w.taken(1).map(|(t, g)| {
        // On both sides of a dart in the shoulder.
        let e = Edge::of(&g.piece.outline);
        e.long(e.whole(t.seam, CURVE))
    });
    if shoulder.is_none() {
        out.notes.push("Click the shoulder seam of the front too, and the strap reaches just to the neck");
    }
    let shoulder = shoulder.unwrap_or(w.get("onShoulder"));
    let on_arm = long(&seam) - slit;
    out.parts.push(strap(w.get("strapWide"), on_arm, shoulder)?);
    out.parts.push(cuff(w.get("cuffLong"), w.get("cuffHigh")));
    out.say("Strap on the sleeve", on_arm, Unit::Cm);
    out.say("Strap on the shoulder", shoulder, Unit::Cm);
    out.say("Hem of both halves", hems, Unit::Cm);
    out.say("Gather the hem to", w.get("cuffLong"), Unit::Cm);
    if hems < w.get("cuffLong") {
        out.notes.push("The cuff is longer than the hem: make it shorter or the sleeve wider");
    }
    out.notes.push("Gather each half of the cap from its notch to the seam; below the lowest notch the seam stays open as a slit");
    out.notes.push("The strap is stitched on over the seam and the shoulder seam after the sleeve is set in");
    Ok(out)
}

/// From the neck down to the slit, with one corner of the lower end round.
fn strap(wide: f64, arm: f64, shoulder: f64) -> Res<Part> {
    let whole = arm + shoulder;
    if whole < 2.0 * wide {
        return Err("The strap would be shorter than it is wide: make it narrower".into());
    }
    let (a, k) = (Point::new(0.0, whole - wide), 0.55 * wide);
    let tip = Point::new(wide, whole);
    let nodes = vec![
        Node::corner(Point::ORIGIN),
        Node::new(a, a, a + Vec2::new(0.0, k)),
        Node::new(tip, tip - Vec2::new(k, 0.0), tip),
        Node::corner(Point::new(wide, 0.0)),
    ];
    let mut part = Part::new("Riegel", Line { nodes, closed: true });
    for y in [2.0, 6.0].into_iter().filter(|y| y + 1.0 < whole - wide) {
        part.lines.extend(button(Point::new(0.5 * wide, y), Vec2::new(1.0, 0.0)));
    }
    if shoulder > 0.0 {
        part.notches = vec![Point::new(0.0, shoulder), Point::new(wide, shoulder)];
    }
    part.count = 4;
    part.grain = Some((Point::new(0.5 * wide, 0.5 * whole), Vec2::new(0.0, 1.0)));
    Ok(part)
}

/// Folded along its middle, with 3 cm to lap over.
fn cuff(long: f64, high: f64) -> Part {
    const LAP: f64 = 3.0;
    let mut part = Part::new("Manschette", rect(long + LAP, 2.0 * high));
    part.lines.push(fold(Point::new(0.0, high), Point::new(long + LAP, high)));
    let half = 0.5 * high;
    part.lines.extend(button(Point::new(0.5 * LAP, half), Vec2::new(1.0, 0.0)));
    part.lines.push(hole(Point::new(long + 0.5 * LAP, half), Vec2::new(1.0, 0.0), 1.8));
    part.notches = vec![Point::new(long, 0.0)];
    part.count = 2;
    part.grain = Some((Point::new(0.5 * long, high), Vec2::new(1.0, 0.0)));
    part
}
