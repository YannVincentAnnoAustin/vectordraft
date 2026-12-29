//! Less ease in the cap of a finished sleeve: a wedge from the top to the hem is laid over.

use kurbo::Point;

use super::super::plain::CHANGED;
use super::super::set_in::Arm;
use super::super::{BACK, CAP, FRONT, found, swapped};
use super::read::{Res, any};
use crate::book::{Ask, Field, Kind, NO_ROOM, Outcome, Pick, Unit, Work};
use crate::lay_on::run::{at, end, hit, long, solve, start};
use crate::spread::Opening;

pub const KEY: &str = "lessEase";
const UNDER: &str = "Curve of the under sleeve";

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Take Ease out of a Finished Sleeve",
        chapter: CHANGED,
        about: "The sleeve is laid over in a wedge from the cap to the hem, so the cap gets shorter and the hem stays.",
        asks: vec![Ask::one(Pick::Seam, CAP), Ask::maybe(Pick::Seam, UNDER), Ask::maybe(Pick::Seam, FRONT), Ask::maybe(Pick::Seam, BACK)],
        fields: vec![Field::cm("shorter", "Cap Shorter by", 1.0, 0.1, 6.0), swapped()],
    }
}

/// Laid over by the angle `turn` along the line from `from` on the cap to `to` at the hem, and the cap smoothed there.
fn laid_over(arm: &Arm, from: Point, to: Point, turn: f64) -> Res<Arm> {
    let mut made = arm.clone();
    let wide = 2.0 * from.distance(to) * (0.5 * turn).sin();
    made.open(&[Opening { start: from, end: to, at_start: -wide, at_end: 0.0 }])?;
    let length = made.cap_length();
    made.smooth_cap(length);
    Ok(made)
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let upper = any(w, 0)?;
    let under = w.taken(1).map(|(t, g)| Arm::under(t.piece, g, t.seam)).transpose()?;
    if under.as_ref().is_some_and(|u| u.number() == upper.number()) {
        return Err("The under sleeve must be a piece of its own".into());
    }
    let hole = |i: usize| w.taken(i).map(|(t, g)| found::body(t, g, i - 2, None, 0)).transpose();
    let holes = [hole(2)?, hole(3)?];
    let shorter = w.get("shorter");
    // With one seam the wedge ends in the middle of the hem, with two at its back corner.
    let low = if under.is_some() { end(&upper.now.back) } else { upper.middle };
    let across = under.as_ref().map(|u| {
        // The same line on the under sleeve: as far from the back seam as on the upper one.
        let corner = end(&u.now.back);
        let angle = |arm: &Arm| (start(&arm.now.back) - end(&arm.now.back)).atan2();
        let sense = |arm: &Arm| (start(&arm.now.back) - end(&arm.now.back)).cross(start(&arm.now.cap) - end(&arm.now.back)).signum();
        let part = {
            let (a, b) = (start(&upper.now.back) - low, upper.top - low);
            a.cross(b).atan2(a.dot(b)).abs()
        };
        let way = kurbo::Vec2::from_angle(angle(u) + sense(u) * part);
        let whole = long(&u.now.cap);
        let on = hit(&u.now.cap, corner, way).filter(|cm| *cm > 0.5 && *cm < whole - 0.5).unwrap_or(0.5 * whole);
        at(&u.now.cap, on).map(|p| (p, corner))
    });
    let made = |turn: f64| -> Res<(Arm, Option<Arm>)> {
        let one = laid_over(&upper, upper.top, low, turn)?;
        let two = match (&under, across.flatten()) {
            (Some(u), Some((from, to))) => Some(laid_over(u, from, to, turn)?),
            _ => None,
        };
        Ok((one, two))
    };
    let caps = |(a, b): &(Arm, Option<Arm>)| a.cap_length() + b.as_ref().map_or(0.0, Arm::cap_length);
    let before = upper.cap_length() + under.as_ref().map_or(0.0, Arm::cap_length);
    let near = shorter / upper.top.distance(low);
    let off = |turn: f64| made(turn).ok().map(|m| before - caps(&m) - shorter);
    let turn = solve(off, near, 0.2 * near, [0.05 * near, 3.0 * near]).ok_or("The cap cannot be this much shorter")?;
    let done = made(turn)?;
    let mut out = Outcome::default();
    let (cap, whole) = if under.is_some() { ("Cap of both parts", "Cap of both parts before") } else { ("Cap of the sleeve", "Cap before") };
    out.say(whole, before, Unit::Cm);
    out.say(cap, caps(&done), Unit::Cm);
    out.say("Laid over at the cap", 2.0 * upper.top.distance(low) * (0.5 * turn).sin(), Unit::Cm);
    if let [Some(f), Some(b)] = &holes {
        let around = f.armhole + b.armhole;
        out.say("Both armholes", around, Unit::Cm);
        out.say("Ease of the cap before", before - around, Unit::Cm);
        out.say("Ease of the cap", caps(&done) - around, Unit::Cm);
        out.say("Ease, part of the armhole", 100.0 * (caps(&done) / around - 1.0), Unit::Percent);
        if caps(&done) < around {
            out.notes.push("The cap is shorter than the armholes now: take out less");
        }
    } else {
        out.notes.push("Click both armholes too, to see how much ease is left");
    }
    out.say("Hem", super::super::laid::sewn(&done.0.now.hem), Unit::Cm);
    done.0.seams_said(&mut out);
    out.notes.push("The top of the cap moved a little: check the notches on the cap");
    let (one, two) = done;
    for arm in std::iter::once(one).chain(two) {
        arm.sound().map_err(|_| NO_ROOM.to_owned())?;
        out.changes.push(arm.change());
    }
    Ok(out)
}

