//! A cap with a square edge at the top, like a box, with a tab on either side.

use kurbo::{Point, Vec2};

use super::CHAPTER;
use crate::book::arms::fitting::read::{Res, any, finished, on, piece_of};
use crate::book::arms::walk::along;
use crate::book::arms::{CAP, swapped};
use crate::book::{Ask, Field, Kind, NO_ROOM, Outcome, Pick, Unit, Work};
use crate::lay_on::run::{arrives, chain, leaves, long, solve, straight};
use crate::shape::{Line, Node, backwards};
use crate::spread::Opening;

pub const KEY: &str = "boxCap";

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Square Cap",
        chapter: CHAPTER,
        about: "The cap gets an edge like a box: a tab in front and one behind stand up and are sewn to the lower cap.",
        asks: vec![Ask::one(Pick::Seam, CAP)],
        fields: vec![
            Field::cm("tabFront", "Front Tab Begins above the Notch by", 8.0, 0.0, 20.0),
            Field::cm("tabBack", "Back Tab Begins above the Notch or the Seam by", 5.0, 0.0, 20.0),
            Field::cm("box", "Width of the Box", 3.0, 1.0, 8.0),
            Field::cm("openTop", "Open the Middle at the Top by", 3.0, 0.0, 10.0),
            swapped(),
        ],
    }
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let mut arm = any(w, 0)?;
    let cap = arm.now.cap.clone();
    let whole = long(&cap);
    let top = along(&cap, arm.top).ok_or(NO_ROOM)?;
    let front = along(&cap, arm.notches[0]).ok_or(NO_ROOM)? + w.get("tabFront");
    // Of a sleeve in two parts, the back tab is measured from the seam.
    let back = if arm.is_part() { whole } else { along(&cap, arm.notches[1]).ok_or(NO_ROOM)? } - w.get("tabBack");
    let highs = [top - front, back - top];
    if highs.iter().any(|h| *h < 2.0) {
        return Err("The tabs begin too near to the top of the cap: begin them lower".into());
    }
    let mut out = Outcome::default();
    let lowered = (arm.top - arm.middle).dot(arm.up()) - w.get("box");
    if w.get("openTop") > 0.0 {
        arm.open(&[Opening { start: arm.top, end: arm.middle, at_start: w.get("openTop"), at_end: 0.0 }])?;
    }
    let (up, across) = (arm.up(), arm.to_back());
    let opened = arm.now.cap.clone();
    let first = piece_of(&opened, 0.0, front)?;
    let last = piece_of(&opened, long(&opened) - (whole - back), long(&opened))?;
    let (a, b) = (on(&first, front)?, on(&last, 0.0)?);
    let (deep, sum) = (w.get("box"), highs[0] + highs[1]);
    let (c, d) = (a + across * deep, b - across * deep);
    if (d - c).dot(across) < 4.0 {
        return Err("The box is too wide for this cap: make it narrower or begin the tabs lower".into());
    }
    let (out_of, into) = (arrives(&first), leaves(&last));
    let middle = c.midpoint(d);
    let made = |high: f64| -> Line {
        let peak = middle + up * high;
        let half = |from: Point, way: Vec2, side: Vec2| {
            let v = peak - from;
            let nodes = vec![Node::new(from, from, from + way * (0.45 * v.hypot())), Node::new(peak, peak - side * (0.55 * v.dot(side)), peak)];
            Line { nodes, closed: false }
        };
        chain(&[&half(c, out_of, across), &backwards(&half(d, -into, -across))])
    };
    let near = (arm.top - middle).dot(up);
    let high =
        solve(|h| Some(long(&made(h)) - sum), near, 0.25, [1.0, 60.0]).ok_or("The lower cap cannot be made as long as the tabs: begin them lower")?;
    let inner = made(high);
    let tab = |from, to, h: f64| [straight(from, from + up * h), straight(from + up * h, to + up * h), straight(to + up * h, to)];
    let (f, g) = (tab(a, c, highs[0]), tab(d, b, highs[1]));
    let mut parts = vec![&first];
    parts.extend(&f);
    parts.push(&inner);
    parts.extend(&g);
    parts.push(&last);
    let new = chain(&parts);
    let seam = on(&inner, highs[0])?;
    arm.now.cap = new;
    out.say("Cap before", whole, Unit::Cm);
    out.say("Outer edge, up to the shoulder and down again", front + sum + whole - back, Unit::Cm);
    out.say("Inner edge of the front tab", highs[0], Unit::Cm);
    out.say("Inner edge of the back tab", highs[1], Unit::Cm);
    out.say("Lower cap", long(&inner), Unit::Cm);
    out.say("Lower cap raised by", (middle + up * high - arm.middle).dot(up) - lowered, Unit::Cm);
    arm.seams_said(&mut out);
    let mut change = finished(&mut arm)?;
    change.notches = vec![seam, a, b, c, d];
    out.changes.push(change);
    out.notes.push("Sew the short edges of both tabs together at the shoulder, then the inner edges to the lower cap; that seam meets the notch");
    out.notes.push("Stiffen the tabs, so that the box stands");
    Ok(out)
}
