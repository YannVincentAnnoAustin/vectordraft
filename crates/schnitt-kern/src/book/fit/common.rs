//! What the functions of this group ask for and tell alike.

use kurbo::Vec2;

use super::form::{FRONT, Form, NECK};
use crate::book::arms::walk::{CURVE, Edge};
use crate::book::clicks::seam_of;
use crate::book::darts::shared::Res;
use crate::book::{Ask, Outcome, Pick, Unit, Work};
use crate::bridge::stretched;
use crate::lay_on::run::{end, long, start};
use crate::shape::{Line, backwards};

pub const FRONT_HOLE: Ask = Ask::one(Pick::Seam, "Armhole of the front");
pub const BACK_HOLE: Ask = Ask::one(Pick::Seam, "Armhole of the back");
pub const PANEL: Ask = Ask::maybe(Pick::Seam, "Armhole of the side panel");
pub const CAPS: Ask = Ask { what: Pick::Seam, label: "Cap of the sleeve, of both parts if there are two", least: 0, most: 2 };

/// The pieces have to be different ones.
pub fn apart(all: &[&Form<'_>]) -> Res<()> {
    let double = all.iter().enumerate().any(|(i, a)| all.iter().skip(i + 1).any(|b| a.number() == b.number()));
    if double { Err("Click each piece only once".into()) } else { Ok(()) }
}

/// Has the back no shoulder of its own, as one below a yoke?
pub fn below_yoke(b: &Form<'_>) -> bool {
    let neck = b.finish(NECK) - b.begin(NECK);
    neck.y.abs() > 2.0 * neck.x.abs() && b.long(FRONT) < 5.0
}

pub fn with_shoulder(b: &Form<'_>) -> Res<()> {
    if below_yoke(b) { Err("This back has no shoulder: click the armhole of the yoke instead".into()) } else { Ok(()) }
}

/// How long the armholes of these pieces are together, their darts closed.
pub fn holes(all: &[&Form<'_>]) -> f64 {
    all.iter().map(|f| crate::book::shape::torso::bare(&f.line(), &f.run(f.hole()))).sum()
}

/// The clicked seams of the ask `i`, each with what goes on from it with bends of up to `most` degrees, darts closed (cm).
pub fn sewn(w: &Work<'_>, i: usize, most: f64) -> Vec<f64> {
    let one = |t: &crate::book::Taken| {
        let given = w.input.pieces.get(t.piece)?;
        let e = Edge::of(&given.piece.outline);
        let s = seam_of(t, given)?;
        let place = crate::measure::place_on(&given.piece.outline, &s, 0.5 * s.length);
        Some(e.long(e.whole(e.at(place)?, most)))
    };
    w.all(i).iter().filter_map(one).collect()
}

/// What became of the armhole, and whether the sleeve clicked for the ask `i` still fits.
pub fn tell_holes(w: &Work<'_>, i: Option<usize>, out: &mut Outcome, before: f64, after: f64) {
    out.say("Armholes together before", before, Unit::Cm);
    out.say("Armholes together after", after, Unit::Cm);
    let caps: f64 = i.map_or(0.0, |i| sewn(w, i, CURVE).iter().sum());
    if caps > 0.0 {
        out.say("Cap of the sleeve", caps, Unit::Cm);
        out.say("Ease of the cap before", caps - before, Unit::Cm);
        out.say("Ease of the cap", caps - after, Unit::Cm);
        if caps < after {
            out.notes.push("The cap is shorter than the armholes now: change the sleeve too");
        }
    }
    let by = after - before;
    if by.abs() > 0.05 {
        out.notes.push(if by > 0.0 { "The armhole is longer now: fit the sleeve to it" } else { "The armhole is shorter now: fit the sleeve to it" });
    }
}

/// How long the side seam of a front or back is with its darts closed.
pub fn side(f: &Form<'_>) -> f64 {
    crate::book::shape::torso::bare(&f.line(), &f.run(super::form::SIDEWAY))
}

/// Two seams that are sewn together, once they changed.
pub fn tell_pair(out: &mut Outcome, labels: [&'static str; 2], cm: [f64; 2]) {
    out.say(labels[0], cm[0], Unit::Cm);
    out.say(labels[1], cm[1], Unit::Cm);
}

/// `line` as long as `want`, by its upper end.
pub fn to_length(line: &Line, want: f64) -> Res<Line> {
    let falls = end(line).y > start(line).y;
    let made = if falls { backwards(&stretched(&backwards(line), want)) } else { stretched(line, want) };
    if (long(&made) - want).abs() < 1e-5 { Ok(made) } else { Err(crate::book::NO_ROOM.into()) }
}

pub fn down(cm: f64) -> Vec2 {
    Vec2::new(0.0, cm)
}

