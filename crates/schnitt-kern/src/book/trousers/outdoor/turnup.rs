//! A high turn-up that is open at the side, its facing in one with the leg and its corners mitred.

use kurbo::Point;

use super::super::{BACK, FRONT, pair};
use super::CHAPTER;
use crate::book::darts::shared::Res;
use crate::book::details::draw::{drill, fold};
use crate::book::{Change, Drawn, Field, Kind, Look, Outcome, Unit, Work};
use crate::shape::{Line, crosses_itself};
use crate::trousers::{Leg, Run};

pub const KEY: &str = "openTurnUp";

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "High Turn-Up, Open at the Side",
        chapter: CHAPTER,
        about: "The hem is turned up high and stays open at the side seam; its facings are cut in one with it and meet in a mitre.",
        asks: vec![FRONT, BACK],
        fields: vec![
            Field::cm("up", "Height of the Turn-Up", 12.0, 3.0, 20.0),
            Field::cm("open", "Slit Higher than the Turn-Up by", 2.0, 0.0, 10.0),
            Field::cm("facing", "Width of the Facing", 3.0, 1.0, 6.0),
            Field::cm("legHem", "Leg at the Hem", 38.0, 16.0, 90.0),
            Field::tick("keepLong", "Keep the Leg as Long as It Is", false),
            Field::tick("hooks", "Hooks That Hold It", true),
        ],
    }
}

/// The leg with the slit and its facings below the hem, the side on the left.
fn faced(leg: &mut Leg, slit: f64, wide: f64) -> Res<()> {
    let y = leg.hem_height();
    let (a, b) = (leg.hem.end().x, leg.hem.start().x);
    if b - a < 2.0 * wide + 1.0 {
        return Err("The facing is too wide for this leg".into());
    }
    let at = leg.side.at_height(y - slit).ok_or("The slit is longer than the leg")?;
    let above = leg.side.split(&at).1;
    let p = Point::new;
    let corners = [p(a + wide, y + wide), p(a - wide, y - wide), p(a - wide, y - slit), at.p];
    leg.side = Run::straight(corners, None).then(above);
    leg.inseam = leg.inseam.clone().then(Run::straight([p(b, y), p(b, y + wide)], leg.inseam.last()));
    leg.hem = Run::straight([p(b, y + wide), p(a + wide, y + wide)], leg.hem.first());
    Ok(())
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let (up, wide) = (w.get("up"), w.get("facing"));
    let slit = up + w.get("open");
    let (pieces, before) = pair(w).map_err(|e| e.to_string())?;
    let mut now = before.clone();
    let length = |e: crate::trousers::TrouserError| e.to_string();
    if w.on("keepLong") {
        now = now.shortened(-up, None, 0.0).map_err(length)?;
    }
    let knee = now.knee_width();
    let square = 2.0 * up;
    for leg in [&now.front, &now.back] {
        let room = leg.knee().unwrap_or(leg.crotch().y + 4.0);
        if leg.hem_height() - square < room + 1.0 {
            return Err("The leg is too short for a turn-up this high".into());
        }
    }
    now = now.with_widths(knee, w.get("legHem"), square).map_err(length)?;
    let hem = now.hem_width();
    let mut out = Outcome::default();
    let mut lengths = vec![];
    for (leg, (piece, was)) in [&mut now.front, &mut now.back].into_iter().zip(pieces.into_iter().zip([&before.front, &before.back])) {
        let y = leg.hem_height();
        let (a, b) = (leg.hem.end().x, leg.hem.start().x);
        let below = |r: &Run| r.at_height(y - slit).map(|p| r.split(&p).1.length());
        lengths.push([below(&leg.side).unwrap_or(0.0), leg.inseam.length()]);
        faced(leg, slit, wide)?;
        let mut change = put(w, piece, was, leg)?;
        let home = leg.home();
        let to = |p: Point| home * p;
        let p = Point::new;
        let mut lines = vec![
            fold(to(p(a, y - up)), to(p(b, y - up))),
            fold(to(p(a, y)), to(p(b, y))),
            fold(to(p(a, y - slit)), to(p(a, y))),
            Drawn { line: Line::polyline([to(p(a, y - 2.0 * up)), to(p(b, y - 2.0 * up))]), name: "Saum umgeschlagen", look: Look::Help },
        ];
        if w.on("hooks") {
            lines.extend(drill(to(p(a + 0.6, y - 1.5)), 0.6, "Haken"));
            lines.extend(drill(to(p(a + 0.6, y - 2.0 * up + 1.5)), 0.6, "Schlinge"));
        }
        change.lines = lines;
        change.notches.extend([to(p(b, y - up)), to(p(b, y))]);
        out.changes.push(change);
    }
    if let [f, b] = lengths.as_slice() {
        out.say("Side seam above the slit, front", f[0], Unit::Cm);
        out.say("Side seam above the slit, back", b[0], Unit::Cm);
        out.say("Inner seam, front", f[1], Unit::Cm);
        out.say("Inner seam, back", b[1], Unit::Cm);
    }
    out.say("Leg at the hem before", before.hem_width(), Unit::Cm);
    out.say("Leg at the hem", hem, Unit::Cm);
    out.say("Finished leg shorter by", if w.on("keepLong") { 0.0 } else { up }, Unit::Cm);
    out.notes.push("Clip the inner seam at the fold: below it the allowances lie on the right side and vanish under the turn-up");
    Ok(out)
}

fn put(w: &Work<'_>, piece: usize, was: &Leg, leg: &mut Leg) -> Res<Change> {
    if crosses_itself(&leg.outline()) {
        return Err(crate::book::NO_ROOM.into());
    }
    Ok(super::super::change(w, piece, was, leg.clone()))
}
