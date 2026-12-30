//! Two pleats across the sleeve that meet in its middle like a V.

use kurbo::{Affine, Point, Vec2};

use super::CHAPTER;
use crate::book::arms::fitting::read::{FOLD, INNER_FOLD, LAID, Res, any, arrow, drawn, finished, mirror, on, piece_of};
use crate::book::arms::set_in::{Arm, Runs};
use crate::book::arms::walk::along;
use crate::book::arms::{CAP, swapped};
use crate::book::{Ask, Field, Kind, Look, NO_ROOM, Outcome, Pick, Unit, Work};
use crate::lay_on::run::{arrives, at, chain, close, curve, end, far_along, leaves, long, solve, start, straight};
use crate::shape::{Line, backwards, inside};

pub const KEY: &str = "vFolds";

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "V-Shaped Pleats across the Sleeve",
        chapter: CHAPTER,
        about: "A pleat runs from the front and one from the back of the cap down to the middle, where both run out.",
        asks: vec![Ask::one(Pick::Seam, CAP)],
        fields: vec![
            Field::cm("vee", "Pleats Meet below the Top by", 19.0, 4.0, 60.0),
            Field::cm("veeFront", "Pleat above the Front Notch", 4.0, 0.0, 15.0),
            Field::cm("veeBack", "Pleat above the Back Notch", 4.0, 0.0, 15.0),
            Field::cm("content", "Cloth in a Pleat", 6.0, 0.5, 14.0),
            swapped(),
        ],
    }
}

/// A pleat from the cap to the middle: `cap` runs from the underarm to it, and `rest` on to the top.
struct Pleat {
    from: Point,
    /// How the cloth below it moves away.
    by: Vec2,
    edge: Line,
    inner: Point,
}

impl Pleat {
    fn of(rest: &Line, to: Point, content: f64, down: Vec2) -> Res<Self> {
        let from = start(rest);
        let v = (to - from).normalize();
        let square = Vec2::new(-v.y, v.x);
        let square = if square.dot(down) < 0.0 { -square } else { square };
        // Folded, the hidden layer ends at the cap like the cloth it lies under.
        let high = |cm: f64| at(rest, cm).map(|p| -(p - from).dot(square) - 0.5 * content);
        let far = solve(high, 0.5 * content, 0.2, [0.0, long(rest)]).ok_or("The pleats are too deep for this cap: put less cloth in them")?;
        let layer = piece_of(rest, 0.0, far)?.turned(mirror(from, to));
        let inner = end(&layer);
        let back = layer.turned(mirror(inner, inner + v));
        Ok(Self { from, by: square * content, edge: chain(&[&layer, &backwards(&back)]), inner })
    }
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let mut arm = any(w, 0)?;
    if arm.is_part() {
        return Err("Use a sleeve in one piece for this".into());
    }
    let mut out = Outcome::default();
    if Arm::fill(&mut arm.now.hem) {
        out.notes.push(crate::book::arms::fitting::DARTED);
    }
    let Runs { cap, back, hem, front } = arm.now.clone();
    let (whole, wide) = (long(&cap), long(&hem));
    let down = -arm.up();
    let top = along(&cap, arm.top).ok_or(NO_ROOM)?;
    let axis = (arm.middle - arm.top).normalize();
    let meet = arm.top + axis * w.get("vee");
    let area = arm.now.outline().to_path();
    if w.get("vee") > arm.top.distance(arm.middle) - 1.0 || !inside(&area, meet) {
        return Err("The pleats meet below the hem of this sleeve: let them meet higher".into());
    }
    let ends = [along(&cap, arm.notches[0]).ok_or(NO_ROOM)? + w.get("veeFront"), along(&cap, arm.notches[1]).ok_or(NO_ROOM)? - w.get("veeBack")];
    if ends[0] > top - 1.0 || ends[1] < top + 1.0 {
        return Err("The pleats begin too near to the top of the cap".into());
    }
    let content = w.get("content");
    let mut pleats = vec![];
    for cm in ends {
        let from = on(&cap, cm)?;
        if (meet - from).dot(down) < 1.0 {
            return Err("The pleats must run down to the middle: let them meet lower".into());
        }
        pleats.push(Pleat::of(&piece_of(&cap, cm, top)?, meet, content, down)?);
    }
    let [f, b] = pleats.as_slice() else { return Err(NO_ROOM.into()) };
    let middle = far_along(&hem, arm.middle);
    let halves = [piece_of(&hem, 0.0, middle)?, piece_of(&hem, middle, wide)?];
    let caps = [piece_of(&cap, 0.0, ends[0])?, piece_of(&cap, ends[0], ends[1])?, piece_of(&cap, ends[1], whole)?];
    let line = straight(meet, arm.middle);
    let moves = [Affine::translate(f.by), Affine::translate(b.by)];
    let regions = vec![
        (close(&[&caps[1], &straight(b.from, meet), &straight(meet, f.from)]), Affine::IDENTITY),
        (close(&[&caps[0], &straight(f.from, meet), &line, &halves[1], &front]), moves[0]),
        (close(&[&caps[2], &back, &halves[0], &backwards(&line), &straight(meet, b.from)]), moves[1]),
    ];
    // Both halves went down and out: the hem runs on through its old middle.
    let (p, q) = (start(&hem) + b.by, end(&hem) + f.by);
    let level = (q - p).normalize();
    let new = chain(&[&curve(p, leaves(&hem), arm.middle, level), &curve(arm.middle, level, q, arrives(&hem))]);
    let new_cap = chain(&[&caps[0].turned(moves[0]), &backwards(&f.edge), &caps[1], &b.edge, &caps[2].turned(moves[1])]);
    arm.parted(regions, Runs { cap: new_cap, back: back.turned(moves[1]), hem: new, front: front.turned(moves[0]) });
    out.say("Cap of the sleeve", whole, Unit::Cm);
    out.say("Cap when the pleats are laid", long(&arm.now.cap) - long(&f.edge) - long(&b.edge), Unit::Cm);
    out.say("Hem before", wide, Unit::Cm);
    out.say("Hem", long(&arm.now.hem), Unit::Cm);
    arm.seams_said(&mut out);
    let mut change = finished(&mut arm)?;
    for p in &pleats {
        // They fade out before they meet.
        let to = |from: Point, share: f64| straight(from, from + (meet - p.from) * share);
        change.lines.push(drawn(to(p.from, 0.85), FOLD, Look::Fold));
        change.lines.push(drawn(to(p.inner, 0.8), INNER_FOLD, Look::Fold));
        change.lines.push(drawn(to(p.from + p.by, 0.85), LAID, Look::Help));
        let on = p.from.lerp(meet, 0.4);
        change.lines.push(arrow(on, on + p.by));
        change.notches.extend([p.from, p.from + p.by]);
    }
    out.changes.push(change);
    out.notes.push("Lay both pleats down before you set the sleeve in, and gather the hem into the cuff");
    Ok(out)
}
