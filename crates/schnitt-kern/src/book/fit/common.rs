//! What the functions of this group ask for and tell alike.

use kurbo::Vec2;

use super::form::{FRONT, Form, NECK, curve, over};
use crate::book::arms::walk::Edge;
use crate::book::clicks::seam_of;
use crate::book::darts::shared::Res;
use crate::book::{Ask, Outcome, Pick, Unit, Work};
use crate::bridge::stretched;
use crate::lay_on::run::{at, end, far_along, long, start};
use crate::measure::is_corner;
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
    all.iter().map(|f| f.bare(f.hole())).sum()
}

/// The caps clicked for the ask `i`, each with all that belongs to it, darts closed (cm).
fn caps(w: &Work<'_>, i: usize) -> f64 {
    let one = |t: &crate::book::Taken| {
        let given = w.input.pieces.get(t.piece)?;
        let e = Edge::of(&given.piece.outline);
        let s = seam_of(t, given)?;
        let place = crate::measure::place_on(&given.piece.outline, &s, 0.5 * s.length);
        let up = given.up.map_or(Vec2::new(0.0, -1.0), Vec2::normalize);
        let down = if over(t, given) { up } else { -up };
        Some(e.long(curve(&e, e.at(place)?, down)))
    };
    w.all(i).iter().filter_map(one).sum()
}

/// What became of the armhole, and whether the sleeve clicked for the ask `i` still fits.
pub fn tell_holes(w: &Work<'_>, i: Option<usize>, out: &mut Outcome, before: f64, after: f64) {
    out.say("Armholes together before", before, Unit::Cm);
    out.say("Armholes together after", after, Unit::Cm);
    let caps: f64 = i.map_or(0.0, |i| caps(w, i));
    if caps > 0.0 {
        out.say("Cap of the sleeve", caps, Unit::Cm);
        out.say("Ease of the cap before", caps - before, Unit::Cm);
        out.say("Ease of the cap", caps - after, Unit::Cm);
        if caps < after {
            out.notes.push("The cap is shorter than the armholes now: change the sleeve too");
        }
    }
    let by = after - before;
    if by.abs() > 0.1 {
        // Without a cap clicked it may be a waistcoat.
        out.notes.push(match (caps > 0.0, by > 0.0) {
            (true, true) => "The armhole is longer now: fit the sleeve to it",
            (true, false) => "The armhole is shorter now: fit the sleeve to it",
            (false, true) => "The armhole is longer now: fit the sleeve to it, if there is one",
            (false, false) => "The armhole is shorter now: fit the sleeve to it, if there is one",
        });
    }
}

/// How long the side seam of a front or back is with its darts closed, and without the edges of a cut for the pocket, which
/// runs in from the seam and back to almost the same place.
pub fn side(f: &Form<'_>) -> f64 {
    let run = f.run(super::form::SIDEWAY);
    let last = run.nodes.len().saturating_sub(1);
    let corners: Vec<f64> = (1..last).filter(|i| is_corner(&run, *i)).filter_map(|i| run.nodes.get(i)).map(|n| far_along(&run, n.p)).collect();
    let cut = corners.windows(3).filter_map(|c| {
        let [a, tip, b] = c else { return None };
        let mouth = at(&run, *a)?.distance(at(&run, *b)?);
        (mouth < 0.35 * (tip - a).min(b - tip)).then_some(b - a)
    });
    let cut: f64 = cut.sum();
    if cut > 0.0 { long(&run) - cut } else { f.bare(super::form::SIDEWAY) }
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
