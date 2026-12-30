//! A sleeve that leaves the shoulder bare: the top of the cap falls away.

use super::CHAPTER;
use crate::book::arms::fitting::read::{Res, any, bowed, finished, hanging, on, piece_of};
use crate::book::arms::walk::along;
use crate::book::arms::{BACK, CAP, FRONT, found, swapped};
use crate::book::{Ask, Change, Field, Kind, NO_ROOM, Outcome, Part, Pick, Unit, Work};
use crate::lay_on::run::{at, chain, close, hit, long};
use crate::shape::backwards;

pub const KEY: &str = "openShoulder";

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Sleeve That Leaves the Shoulder Bare",
        chapter: CHAPTER,
        about: "The top of the cap is cut off in a flat curve, and the edge gets a facing.",
        asks: vec![Ask::one(Pick::Seam, CAP), Ask::maybe(Pick::Seam, FRONT), Ask::maybe(Pick::Seam, BACK)],
        fields: vec![
            Field::number("bare", "Cut off from the Top, Part of the Way to the Notch", Unit::Percent, 50.0, 10.0, 90.0),
            Field::cm("sag", "Edge Hangs Down in the Middle by", 2.0, 0.0, 10.0),
            Field::cm("facing", "Width of the Facing", 3.0, 1.0, 10.0),
            swapped(),
        ],
    }
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let mut arm = any(w, 0)?;
    let cap = arm.now.cap.clone();
    let whole = long(&cap);
    let top = along(&cap, arm.top).ok_or(NO_ROOM)?;
    let share = 0.01 * w.get("bare");
    let notches = [along(&cap, arm.notches[0]).ok_or(NO_ROOM)?, along(&cap, arm.notches[1]).ok_or(NO_ROOM)?];
    let ends = notches.map(|n| top + share * (n - top));
    let up = arm.up();
    let points = [on(&cap, ends[0])?, on(&cap, ends[1])?];
    let sag = w.get("sag");
    let edge = bowed(points[0], points[1], -up * sag);
    let (first, last) = (piece_of(&cap, 0.0, ends[0])?, piece_of(&cap, ends[1], whole)?);
    let across = arm.to_back();
    // The facing ends on the cap as far below the edge as it is wide.
    let deep = w.get("facing");
    let low = |i: usize, line: &crate::shape::Line| hit(line, points[i] - up * deep, if i == 0 { -across } else { across });
    const DEEP: &str = "The facing is too wide for this sleeve: make it narrower";
    let (a, b) = (low(0, &first).ok_or(DEEP)?, low(1, &last).ok_or(DEEP)?);
    let (p, q) = (on(&first, a)?, on(&last, b)?);
    // In the middle it is as wide as at its ends.
    let half = at(&edge, 0.5 * long(&edge)).ok_or(NO_ROOM)?;
    let lower = bowed(p, q, up * ((half - p.midpoint(q)).dot(up) - deep));
    let sides = [piece_of(&first, a, ends[0])?, piece_of(&last, 0.0, b)?];
    let outline = close(&[&sides[0], &edge, &sides[1], &backwards(&lower)]);
    if crate::shape::crosses_itself(&outline) {
        return Err(DEEP.into());
    }
    let mut out = Outcome::default();
    let mut facing = Part::new("Beleg Ärmelausschnitt", outline);
    let pairs = [(&sides[0], &first), (&sides[1], &last)];
    facing.from = Some((arm.number(), crate::book::arms::fitting::read::kept(&facing.outline, &arm.piece().outline, &pairs)));
    facing.notches = at(&edge, 0.5 * long(&edge)).into_iter().collect();
    out.parts.push(hanging(facing, -up, 2));
    arm.now.cap = chain(&[&first, &edge, &last]);
    out.say("Cap before", whole, Unit::Cm);
    out.say("Bare edge", long(&edge), Unit::Cm);
    out.say("Cap from the front notch to the edge", notches[0].max(ends[0]) - notches[0], Unit::Cm);
    out.say("Cap from the back notch to the edge", notches[1] - ends[1], Unit::Cm);
    let mut change = finished(&mut arm)?;
    change.notches = points.to_vec();
    out.changes.push(change);
    for (i, label) in [(0, "Armhole from the front notch to the mark"), (1, "Armhole from the back notch to the mark")] {
        let Some((t, given)) = w.taken(i + 1) else { continue };
        if t.piece == arm.number() {
            return Err("The sleeve must be a piece of its own".into());
        }
        let b = found::body(t, given, i, None, 0)?;
        let hole = given.piece.outline.clone();
        let e = crate::book::arms::walk::Edge::of(&hole);
        let whole = e.whole(t.seam, crate::book::arms::walk::CURVE);
        // One in the shoulder or the neck is not in the way of the mark.
        if !e.darts(whole).is_empty() {
            return Err("A dart lies in the armhole: move it to the waist or to the side first".into());
        }
        let run = crate::book::arms::walk::from_end(e.run(whole), b.back(b.underarm));
        let mark = b.armhole + share * (b.low - b.armhole);
        out.say(label, mark - b.low, Unit::Cm);
        out.changes.push(Change { piece: t.piece, notches: vec![on(&run, mark)?], ..Change::default() });
    }
    if w.taken(1).is_none() || w.taken(2).is_none() {
        out.notes.push("Click both armholes too: they get a mark where the sleeve ends");
    }
    out.notes.push("Between the two marks the armhole is an open edge: give it a facing of its own");
    Ok(out)
}
