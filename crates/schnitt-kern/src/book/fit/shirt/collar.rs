//! A shirt collar that does not sit: the neck of front and back changes, collar and stand follow at the centre back.

use kurbo::{Affine, Point, Vec2};

use super::super::common::{BACK_HOLE, FRONT_HOLE, apart, down, tell_pair, with_shoulder};
use super::super::form::{FRONT, Form, NECK, SHOULDER, shifted};
use super::SHIRTS;
use crate::book::arms::walk::Edge;
use crate::book::clicks::seam_of;
use crate::book::darts::shared::{Base, Res};
use crate::book::shape::torso::{moved_on, restored};
use crate::book::{Ask, Change, Field, Kind, NO_ROOM, Outcome, Pick, Taken, Unit, Work};
use crate::bridge::stretched;
use crate::lay_on::run::{arrives, between, chain, close, cut, end, leaves, long, right, start, straight};

pub const KEY: &str = "shirtCollarFit";

const FAULTS: &[(&str, &str)] = &[
    ("folds", "Folds below the Collar at the Back"),
    ("stands", "Collar Stands Off the Neck"),
    ("shallow", "Neck too High in Front, Cloth Piles Up below the Collar"),
];
/// So much of the length that was pinned comes off, the rest is kept for later.
const PINNED: f64 = 0.8;

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Shirt Collar Doesn't Sit",
        chapter: SHIRTS,
        about: "The neck gets lower, closer or deeper in front, and collar and stand get as much longer or shorter at the centre back.",
        asks: vec![
            FRONT_HOLE,
            BACK_HOLE,
            Ask { what: Pick::Seam, label: "Centre back edge of every collar part and of the stand", least: 0, most: 4 },
        ],
        fields: vec![
            Field::choice("fault", "What Doesn't Sit", FAULTS),
            Field::cm("lower", "Neck of the Back Lower by", 0.5, 0.1, 2.0).with("fault", 0),
            Field::cm("closer", "Neck Closer by", 0.5, 0.1, 2.0).with("fault", 1),
            Field::cm("pinned", "Length Pinned Off in Front", 1.25, 0.1, 4.0).with("fault", 2),
        ],
    }
}

/// The neck point moved by `by` and the shoulder, up to its dart if it has one, led there and `longer` by so much; the
/// other end of the neck moved by `other`, and the centre with it.
fn neck_moved(f: &mut Form<'_>, by: Vec2, longer: f64, other: Vec2) -> Res<()> {
    let (old, rest) = f.shoulder_part(false)?;
    let new = stretched(&shifted(&old, by, false), long(&old) + longer);
    f.put(SHOULDER, rest.map_or_else(|| new.clone(), |r| chain(&[&new, &r])));
    f.put(NECK, shifted(&shifted(&f.run(NECK), other, false), by, true));
    f.put(FRONT, shifted(&f.run(FRONT), other, true));
    Ok(())
}

/// The neck point goes on by `cm` along the shoulder, the other end of the neck by `other`.
fn neck_closer(f: &mut Form<'_>, cm: f64, other: Vec2) -> Res<()> {
    neck_moved(f, -leaves(&f.run(SHOULDER)) * cm, cm, other)
}

/// The neck and the centre straight down, the shoulder as long as before.
fn lowered(f: &mut Form<'_>, cm: f64) -> Res<()> {
    let (shoulder, _) = f.shoulder_part(false)?;
    let (p, q) = (start(&shoulder), end(&shoulder));
    let far = p.distance(q);
    let high = p.y + cm - q.y;
    if far <= high.abs() + 1.0 {
        return Err(NO_ROOM.into());
    }
    let to = Point::new(q.x - (far * far - high * high).sqrt(), p.y + cm);
    neck_moved(f, to - p, 0.0, down(cm))
}

/// The piece with the edge `t`, its centre back, `cm` farther out: both edges beside it get exactly so much longer.
fn at_centre(w: &Work<'_>, t: &Taken, cm: f64) -> Res<(Change, [f64; 2])> {
    const NOT_CENTRE: &str = "Click the short straight edge of the collar and of the stand that lies at the centre back";
    let given = w.input.pieces.get(t.piece).ok_or(NO_ROOM)?;
    let base = Base::new(w, t.piece, &[])?;
    let old = &given.piece.outline;
    let e = Edge::of(old);
    let seam = seam_of(t, given).ok_or(NO_ROOM)?;
    let edge = between(old, seam.from, seam.to);
    let rest = between(old, seam.to, seam.from);
    let clockwise = old.signed_area() > 0.0;
    let out = right(end(&edge) - start(&edge)) * if clockwise { -1.0 } else { 1.0 };
    let i = e.at.all.iter().position(|s| s.from == seam.from).ok_or(NO_ROOM)?;
    let sides = [e.whole((i + 1) % e.at.all.len(), 0.0), e.whole((i + e.at.all.len() - 1) % e.at.all.len(), 0.0)];
    let (a, b) = (-leaves(&rest), arrives(&rest));
    let shortest = sides.iter().map(|s| e.long(*s)).fold(f64::INFINITY, f64::min);
    if a.dot(out) < 0.8 || b.dot(out) < 0.8 || long(&edge) - start(&edge).distance(end(&edge)) > 0.2 || e.at.all.len() < 4 {
        return Err(NOT_CENTRE.into());
    }
    if cm < 0.0 && -cm > 0.4 * shortest {
        return Err(NO_ROOM.into());
    }
    let made = if cm >= 0.0 {
        chain(&[&straight(start(&rest) + a * cm, start(&rest)), &rest, &straight(end(&rest), end(&rest) + b * cm)])
    } else {
        let [_, on] = cut(&rest, -cm).ok_or(NO_ROOM)?;
        let [on, _] = cut(&on, long(&on) + cm).ok_or(NO_ROOM)?;
        on
    };
    let new = if cm.abs() < 1e-6 { old.clone() } else { close(&[&made, &straight(end(&made), start(&made))]) };
    let by = Affine::translate(out * cm);
    // What lies at the centre goes along with it.
    let middle = edge.turned(Affine::translate(out * -0.6));
    let near = close(&[&edge.turned(Affine::translate(out * 0.3)), &crate::shape::backwards(&middle)]);
    let mut change = moved_on(&base, restored(new.without_doubles(), old), &[(base.piece.outline.clone(), Affine::IDENTITY)]);
    change.moved.push((near.turned(by), by));
    Ok((change, [long(&rest), long(&rest) + 2.0 * cm]))
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let (mut front, mut back) = (Form::body(w, 0)?, Form::body(w, 1)?);
    apart(&[&front, &back])?;
    with_shoulder(&back)?;
    let half = |f: &Form<'_>, b: &Form<'_>| f.long(NECK) + b.long(NECK);
    let was = half(&front, &back);
    match w.count("fault") {
        0 => lowered(&mut back, w.get("lower"))?,
        1 => {
            let cm = w.get("closer");
            neck_closer(&mut front, cm, Vec2::ZERO)?;
            neck_closer(&mut back, cm, down(-cm))?;
        }
        _ => {
            let by = down(PINNED * w.get("pinned"));
            if front.long(FRONT) < by.y + 5.0 {
                return Err(NO_ROOM.into());
            }
            front.put(NECK, shifted(&front.run(NECK), by, false));
            front.put(FRONT, shifted(&front.run(FRONT), by, true));
        }
    }
    let now = half(&front, &back);
    if now < 0.6 * was {
        return Err(NO_ROOM.into());
    }
    let mut out = Outcome::default();
    out.say("Half the neck before", was, Unit::Cm);
    out.say("Half the neck now", now, Unit::Cm);
    let changed = if now < was { "Collar and stand shorter at the centre back by" } else { "Collar and stand longer at the centre back by" };
    out.say(changed, (now - was).abs(), Unit::Cm);
    tell_pair(&mut out, ["Shoulder of the front", "Shoulder of the back"], [front.bare(SHOULDER), back.bare(SHOULDER)]);
    out.changes = vec![front.change(), back.change()];
    for t in w.all(2) {
        if out.changes.iter().any(|c| c.piece == t.piece) {
            return Err("Click each piece only once".into());
        }
        out.changes.push(at_centre(w, t, now - was)?.0);
    }
    if w.all(2).is_empty() && (now - was).abs() > 0.02 {
        out.notes.push("Change collar and stand at the centre back by the same amount, or click them too");
    }
    Ok(out)
}
