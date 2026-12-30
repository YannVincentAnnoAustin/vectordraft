//! Legs that zip off: the leg is divided across, there is room for the zip, and a flap covers it.

use kurbo::{Affine, Point, Vec2};

use super::super::tube::{Moves, Tube, arched, half_way, halved};
use super::super::{BACK, FRONT};
use super::CHAPTER;
use crate::book::darts::shared::Res;
use crate::book::{Drawn, Field, Kind, Look, NO_ROOM, Outcome, Part, Unit, Work};
use crate::bridge::stretched;
use crate::lay_on::run::{close, end, long, pulled, start};
use crate::shape::{Line, backwards};

pub const KEY: &str = "zipOff";

/// The short trousers get wider from this far below the crotch on (cm).
const FROM: f64 = 7.0;

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Legs That Zip Off",
        chapter: CHAPTER,
        about: "The leg is divided across for a zip all around it, and a cover on the short trousers hides the zip.",
        asks: vec![FRONT, BACK],
        fields: vec![
            Field::cm("zipDown", "Below the Crotch", 23.0, 10.0, 60.0),
            Field::cm("zipWide", "Room for the Zip", 1.5, 0.0, 4.0),
            Field::cm("flapHigh", "Height of the Cover", 3.5, 1.5, 10.0),
            Field::choice("flap", "Cover over the Zip", &[("one", "In One with the Short Trousers"), ("own", "A Piece of Its Own")]),
            Field::cm("bowed", "Back Higher in the Middle by", 1.0, 0.0, 4.0),
            Field::cm("wider", "Short Trousers Wider at Each Seam by", 0.5, 0.0, 3.0),
        ],
    }
}

/// How far above the hem, along the side and along the inner seam, the leg is divided.
type Up = [f64; 2];

/// The leg across, from the side to the inner seam.
fn across(t: &Tube<'_>, up: Up, bow: f64) -> Res<Line> {
    let [a, b] = [0, 1].map(|i| halved(t.seam(i), long(t.seam(i)) - up[i]).map(|h| end(&h[0])));
    Ok(arched(a?, b?, bow))
}

/// Both seams of the short trousers, from where they get wider down to the end of the flap.
fn widened(t: &Tube<'_>, up: Up, flap: f64, by: f64) -> Res<[[Line; 2]; 2]> {
    let crotch = t.crotch.ok_or(NO_ROOM)?;
    let one = |i: usize| {
        let seam = t.seam(i);
        let [short, _] = halved(seam, long(seam) - up[i] + flap)?;
        let from = t.level(i, crotch.y + FROM).ok_or(NO_ROOM)?.0;
        let [above, low] = halved(&short, from)?;
        let out = Vec2::new(if i == 0 { -by } else { by }, 0.0);
        Ok::<_, String>([above, stretched(&pulled(&low, out), long(&low))])
    };
    Ok([one(0)?, one(1)?])
}

struct Half {
    parts: Vec<Part>,
    /// The edges that the zip is sewn to, on the short trousers and on the lower leg.
    zip: [f64; 2],
    /// Side and inner seam of the short trousers and of the lower leg.
    seams: [[f64; 2]; 2],
}

fn half(w: &Work<'_>, t: &Tube<'_>, up: Up, bow: f64, names: [&str; 3]) -> Res<Half> {
    let (room, flap) = (w.get("zipWide"), w.get("flapHigh"));
    let own = w.count("flap") == 1;
    let [side, inner] = widened(t, up, flap, w.get("wider"))?;
    let at = |l: &[Line; 2], cm: f64| halved(&l[1], long(&l[1]) - cm);
    let zip = arched(end(&at(&side, flap)?[0]), end(&at(&inner, flap)?[0]), bow);
    let edge = arched(end(&side[1]), end(&inner[1]), bow);
    let whole: Moves = vec![(t.base.given.piece.outline.turned(t.to), Affine::IDENTITY)];
    let (below, lengths) = if own { (&zip, flap) } else { (&edge, 0.0) };
    let ends = |l: &[Line; 2]| if own { at(l, lengths).map(|h| h[0].clone()) } else { Ok(l[1].clone()) };
    let (low_side, low_inner) = (ends(&side)?, ends(&inner)?);
    let short = close(&[&t.top, &inner[0], &low_inner, &backwards(below), &backwards(&low_side), &backwards(&side[0])]);
    let mut top = t.part(names[0], &short, &whole, &[below])?;
    let line = |l: &Line, name| Drawn { line: t.page(l), name, look: Look::Plain };
    let page = |p: Point| t.to.inverse() * p;
    top.notches.push(page(half_way(&zip)));
    let mut parts = vec![];
    if own {
        let strip = close(&[&zip, &at(&inner, flap)?[1], &backwards(&edge), &backwards(&at(&side, flap)?[1])]);
        let mut strip = t.part(names[2], &strip, &whole, &[&zip, &edge])?;
        strip.notches.push(page(half_way(&zip)));
        parts.push(strip);
    } else {
        top.lines.push(line(&zip, "Reißverschluss"));
        top.notches.pop();
        top.notches.extend([start(&zip), end(&zip)].map(page));
    }
    let begin = across(t, [up[0] - room, up[1] - room], bow)?;
    let [low_side, low_inner] = [0, 1].map(|i| halved(t.seam(i), long(t.seam(i)) - up[i] + room).map(|h| h[1].clone()));
    let (low_side, low_inner) = (low_side?, low_inner?);
    let leg = close(&[&begin, &low_inner, &t.hem, &backwards(&low_side)]);
    let mut leg = t.part(names[1], &leg, &whole, &[&begin])?;
    leg.notches.push(page(half_way(&begin)));
    if let Some(y) = t.knee
        && let (Some(a), Some(b)) = (t.level(0, y), t.level(1, y))
        && a.0 > long(&t.side) - up[0] + room
        && leg.lines.is_empty()
    {
        leg.lines.push(Drawn { line: t.page(&Line::polyline([a.1, b.1])), name: "Knie", look: Look::Help });
    }
    let seams = [[long(&side[0]) + long(&side[1]) - lengths, long(&inner[0]) + long(&inner[1]) - lengths], [long(&low_side), long(&low_inner)]];
    parts.insert(0, top);
    parts.push(leg);
    Ok(Half { parts, zip: [long(&zip), long(&begin)], seams })
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let (front, back) = (Tube::of(w, 0)?, Tube::of(w, 1)?);
    if front.piece == back.piece {
        return Err("Front and back must be two pieces".into());
    }
    let crotch = front.crotch.zip(back.crotch).ok_or("Use whole trousers, with the crotch and the waist")?.0;
    let y = crotch.y + w.get("zipDown");
    let up = |i: usize| front.level(i, y).map(|(cm, _)| long(front.seam(i)) - cm);
    let (Some(a), Some(b)) = (up(0), up(1)) else { return Err("The trousers end above the zip: divide them higher".into()) };
    if a.min(b) < w.get("flapHigh") + 3.0 {
        return Err("The trousers end too near below the zip: divide them higher".into());
    }
    let one = half(w, &front, [a, b], 0.0, ["Kurze Hose vorne", "Unterbein vorne", "Blende vorne"])?;
    let two = half(w, &back, [a, b], w.get("bowed"), ["Kurze Hose hinten", "Unterbein hinten", "Blende hinten"])?;
    let mut out = Outcome::default();
    let (short, leg) = (one.zip[0] + two.zip[0], one.zip[1] + two.zip[1]);
    out.say("Edge at the zip, short trousers", short, Unit::Cm);
    out.say("Edge at the zip, lower leg", leg, Unit::Cm);
    out.say("Ease the short trousers in by", short - leg, Unit::Cm);
    out.say("Side seam of the short trousers, front", one.seams[0][0], Unit::Cm);
    out.say("Side seam of the short trousers, back", two.seams[0][0], Unit::Cm);
    out.say("Side seam of the lower leg, front", one.seams[1][0], Unit::Cm);
    out.say("Side seam of the lower leg, back", two.seams[1][0], Unit::Cm);
    out.parts = one.parts.into_iter().chain(two.parts).collect();
    if short - leg > 0.05 {
        out.notes.push("The short trousers are wider than the lower leg: ease them in evenly when you sew the zip");
    }
    out.notes.push("The zip must be one that comes apart, as long as the edge of the lower leg");
    Ok(out)
}
