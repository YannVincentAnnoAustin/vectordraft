//! Less or more ease in the cap of a finished sleeve: a wedge from the top to the hem is laid over or opened.

use kurbo::Point;

use super::super::plain::CHANGED;
use super::super::set_in::Arm;
use super::super::{BACK, CAP, FRONT, found, swapped};
use super::read::{Res, any, finished};
use crate::book::{Ask, Field, Kind, Outcome, Pick, Unit, Work};
use crate::lay_on::run::{at, end, hit, long, solve, start};
use crate::spread::Opening;

pub const KEY: &str = "capEase";
const UNDER: &str = "Curve of the under sleeve";

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Change the Ease of a Finished Sleeve",
        chapter: CHANGED,
        about: "The sleeve is laid over or opened in a wedge from the cap to the hem, so only the cap changes in length.",
        asks: vec![Ask::one(Pick::Seam, CAP), Ask::maybe(Pick::Seam, UNDER), Ask::maybe(Pick::Seam, FRONT), Ask::maybe(Pick::Seam, BACK)],
        fields: vec![
            Field::choice("cap", "Cap of the Sleeve", &[("shorter", "Shorter"), ("longer", "Longer"), ("share", "With This Much Ease")]),
            Field::cm("shorter", "Cap Shorter by", 1.0, 0.1, 6.0).with("cap", 0),
            Field::cm("longer", "Cap Longer by", 1.0, 0.1, 6.0).with("cap", 1),
            Field::number("share", "Ease, Part of the Armhole", Unit::Percent, 8.0, 0.0, 15.0).with("cap", 2),
            swapped(),
        ],
    }
}

/// Laid over by the angle `turn`, or opened when it is less than 0, along the line from `from` on the cap to `to` at the hem, and the cap smoothed there.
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
    let around = match &holes {
        [Some(f), Some(b)] => Some(f.armhole + b.armhole),
        _ => None,
    };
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
    let shorter = match w.count("cap") {
        0 => w.get("shorter"),
        1 => -w.get("longer"),
        _ => before - around.ok_or("Click both armholes too: the ease is a part of them")? * (1.0 + 0.01 * w.get("share")),
    };
    if shorter.abs() < 0.01 {
        return Err("The cap has this much ease already".into());
    }
    let near = shorter / upper.top.distance(low);
    let off = |turn: f64| made(turn).ok().map(|m| before - caps(&m) - shorter);
    let turn = solve(off, near, 0.2 * near.abs(), [(3.0 * near).min(0.05 * near), (3.0 * near).max(0.05 * near)])
        .ok_or("The cap cannot be changed this much: change the armhole or the width of the sleeve instead")?;
    let done = made(turn)?;
    let mut out = Outcome::default();
    let (cap, whole) = if under.is_some() { ("Cap of both parts", "Cap of both parts before") } else { ("Cap of the sleeve", "Cap before") };
    out.say(whole, before, Unit::Cm);
    out.say(cap, caps(&done), Unit::Cm);
    out.say(
        if turn > 0.0 { "Laid over at the cap" } else { "Opened at the cap" },
        2.0 * upper.top.distance(low) * (0.5 * turn).sin().abs(),
        Unit::Cm,
    );
    if let Some(around) = around {
        out.say("Both armholes", around, Unit::Cm);
        out.say("Ease of the cap before", before - around, Unit::Cm);
        out.say("Ease of the cap", caps(&done) - around, Unit::Cm);
        out.say("Ease, part of the armhole", 100.0 * (caps(&done) / around - 1.0), Unit::Percent);
        if caps(&done) < around {
            out.notes.push("The cap is shorter than the armholes now: leave it longer");
        }
    } else {
        out.notes.push("Click both armholes too, to see how much ease is left");
    }
    out.say("Hem", super::super::laid::sewn(&done.0.now.hem), Unit::Cm);
    done.0.seams_said(&mut out);
    out.notes.push("The top of the cap moved a little: check the notches on the cap");
    let (one, two) = done;
    for mut arm in std::iter::once(one).chain(two) {
        out.changes.push(finished(&mut arm)?);
    }
    Ok(out)
}
