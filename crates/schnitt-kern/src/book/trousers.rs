//! Trousers, from [`crate::trousers`]: blocks from measures, the shape of the legs, the waist, whole garments
//! and the fit. Mostly the inner leg seam is all that has to be clicked; the other seams follow from it.

use super::{Ask, Change, Drawn, Field, Group, Inner, Kind, Look, NO_ROOM, Outcome, Part, Pick, Unit, Work};
use crate::shape::Line;
use crate::trousers::legs::Pair;
use crate::trousers::{Leg, TrouserError};

mod blocks;
mod details;
mod fit;
mod legs;
mod more;
mod outdoor;
mod overalls;
mod tube;
mod waist;
mod whole;

const FRONT: Ask = Ask::one(Pick::Seam, "Inner leg seam of the front");
const BACK: Ask = Ask::one(Pick::Seam, "Inner leg seam of the back");

pub(super) fn group() -> Group {
    let all = [
        blocks::kinds(),
        legs::kinds(),
        waist::kinds(),
        whole::kinds(),
        fit::kinds(),
        more::kinds(),
        details::kinds(),
        overalls::kinds(),
        outdoor::kinds(),
    ];
    Group { key: "trousers", label: "Trousers", kinds: all.into_iter().flatten().collect(), run }
}

fn run(w: &Work<'_>) -> Result<Outcome, String> {
    if let Some(made) = [details::run, overalls::run, outdoor::run].into_iter().find_map(|f| f(w)) {
        return made;
    }
    let made = [blocks::run, legs::run, waist::run, whole::run, fit::run, more::run].into_iter().find_map(|f| f(w));
    made.ok_or(NO_ROOM)?.map_err(|e| e.to_string())
}

type Made = Option<Result<Outcome, TrouserError>>;

fn kind(chapter: &'static str, key: &'static str, label: &'static str, about: &'static str, asks: Vec<Ask>, fields: Vec<Field>) -> Kind {
    Kind { key, label, chapter, about, asks, fields }
}

const fn percent(key: &'static str, label: &'static str, start: f64) -> Field {
    Field::number(key, label, Unit::Percent, start, 0.0, 100.0)
}

/// The leg whose inner seam was clicked for the ask `i`, and the number of its piece.
pub(in crate::book) fn leg(w: &Work<'_>, i: usize) -> Result<(usize, Leg), TrouserError> {
    let (t, given) = w.taken(i).ok_or(TrouserError::NotInner)?;
    Ok((t.piece, Leg::read(&given.piece, t.seam)?))
}

/// Front and back, for the first two asks.
pub(in crate::book) fn pair(w: &Work<'_>) -> Result<([usize; 2], Pair), TrouserError> {
    let ((f, front), (b, back)) = (leg(w, 0)?, leg(w, 1)?);
    if f == b { Err(TrouserError::OnePiece) } else { Ok(([f, b], Pair { front, back })) }
}

/// Lines in the frame of a leg, drawn on its piece.
pub(in crate::book) fn drawn(leg: &Leg, lines: impl IntoIterator<Item = Line>, name: &'static str, look: Look) -> Vec<Drawn> {
    lines.into_iter().map(|l| Drawn { line: l.turned(leg.home()), name, look }).collect()
}

/// What became of piece `piece`, which was `before`.
pub(in crate::book) fn change(w: &Work<'_>, piece: usize, before: &Leg, mut leg: Leg) -> Change {
    let notches = w.input.pieces.get(piece).map_or(&[][..], |g| &g.notches);
    leg.carry_notches(before, notches);
    let made = leg.write();
    let inner = made.inner.into_iter().map(|i| Inner { line: i.line, from: i.from, divided: i.divided }).collect();
    Change { piece, outline: Some(made.outline), segments: made.segments, inner: Some(inner), moved: made.moved, ..Change::default() }
}

/// The seams of front and back that are sewn together, and how wide the leg is.
pub(in crate::book) fn tell(out: &mut Outcome, now: &Pair) {
    out.say("Side seam, front", now.front.side.length(), Unit::Cm);
    out.say("Side seam, back", now.back.side.length(), Unit::Cm);
    out.say("Inner seam, front", now.front.inseam.length(), Unit::Cm);
    out.say("Inner seam, back", now.back.inseam.length(), Unit::Cm);
    if let Some(knee) = now.knee_width() {
        out.say("Leg at the knee", knee, Unit::Cm);
    }
    out.say("Leg at the hem", now.hem_width(), Unit::Cm);
}

/// The changes of both pieces and the numbers of the whole leg.
pub(in crate::book) fn both(w: &Work<'_>, pieces: [usize; 2], before: &Pair, now: Pair) -> Outcome {
    let mut out = Outcome::default();
    tell(&mut out, &now);
    out.changes = vec![change(w, pieces[0], &before.front, now.front), change(w, pieces[1], &before.back, now.back)];
    out
}

/// A pair of pieces cut twice, mirrored, with the grain along the crease.
fn part(name: &str, outline: Line, grain: kurbo::Point) -> Part {
    let mut p = Part::new(name, outline);
    (p.count, p.grain) = (2, Some((grain, kurbo::Vec2::new(0.0, 1.0))));
    p
}
