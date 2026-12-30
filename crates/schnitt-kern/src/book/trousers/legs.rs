//! The shape and the length of the legs, their hem, the crotch and where the seams lie.

use kurbo::Point;

use super::super::{Drawn, Field, Kind, Look, Outcome, Unit, Work};
use super::{BACK, FRONT, Made, both, change, drawn, kind, pair, tell};
use crate::shape::Line;
use crate::trousers::legs::Pair;
use crate::trousers::{Leg, TrouserError, hem};

const SHAPE: &str = "Shape of the Legs";
const LENGTH: &str = "Length and Hem";
const SEAMS: &str = "Crotch and Seams";

const TO: &[(&str, &str)] = &[
    ("capri", "Capri, Below the Knee"),
    ("calf", "Shorter from the Hem"),
    ("bermuda", "Bermuda, Above the Knee"),
    ("shorts", "Shorts, by the Inner Seam"),
    ("longer", "Longer"),
];

pub(super) fn kinds() -> Vec<Kind> {
    let of = |chapter, key, label, about, fields| kind(chapter, key, label, about, vec![FRONT, BACK], fields);
    vec![
        of(
            SHAPE,
            "legWidth",
            "Width at Knee and Hem",
            "The leg gets the widths you say at the knee and at the hem, evenly at all seams.",
            vec![
                Field::cm("knee", "Leg at the Knee", 44.0, 24.0, 110.0),
                Field::cm("hem", "Leg at the Hem", 40.0, 20.0, 150.0),
                Field::cm("square", "Seams Square to the Hem for", 4.0, 0.0, 15.0),
            ],
        ),
        of(
            SHAPE,
            "cigarette",
            "Cigarette Trousers",
            "Narrow legs that are as wide at the knee as at the hem.",
            vec![Field::cm("knee", "Leg at Knee and Hem", 40.0, 24.0, 80.0)],
        ),
        of(
            SHAPE,
            "straight",
            "Straight Trousers without a Crease",
            "The side falls straight down from the hip and the inner seam mirrors it; the crotch gets a little wider.",
            vec![Field::cm("wider", "Widen the Crotch by", 1.0, 0.0, 3.0)],
        ),
        of(
            SHAPE,
            "flared",
            "Flared from the Knee",
            "The leg is taken in at the knee and flares from there, as a bootcut or a trumpet.",
            vec![
                Field::cm("takenIn", "Take In at the Knee by", 1.5, 0.0, 5.0),
                Field::cm("out", "Flare at Each Seam by", 3.5, 0.5, 20.0),
                Field::cm("above", "Begin Above the Knee by", 0.0, -10.0, 15.0),
                Field::tick("even", "Seams Stay as Long as They Were", false),
            ],
        ),
        of(
            SHAPE,
            "wide",
            "Wide Trousers",
            "The seams run straight from the seat to a wide hem, all of them widened alike.",
            vec![Field::cm("hem", "Leg at the Hem", 54.0, 30.0, 150.0)],
        ),
        of(
            LENGTH,
            "legLength",
            "Shorter or Longer",
            "Shorts, bermudas, capri trousers or a longer leg, with the hem as wide as you want.",
            vec![
                Field::choice("to", "Length", TO),
                Field::cm("below", "Below the Knee", 14.0, 0.0, 35.0).with("to", 0),
                Field::cm("up", "Shorter by", 12.0, 0.1, 60.0).with("to", 1),
                Field::cm("over", "Above the Knee", 8.0, 0.0, 28.0).with("to", 2),
                Field::cm("inner", "Inner Seam", 8.0, 2.0, 60.0).with("to", 3),
                Field::cm("longer", "Longer by", 3.0, 0.1, 30.0).with("to", 4),
                Field::tick("narrow", "Set the Width of the Hem", false),
                Field::cm("hem", "Leg at the Hem", 34.0, 20.0, 150.0).with("narrow", 1),
                Field::cm("square", "Seams Square to the Hem for", 3.0, 0.0, 15.0).with("narrow", 1),
                Field::cm("slit", "Slit at the Side", 0.0, 0.0, 25.0),
            ],
        ),
        of(
            LENGTH,
            "legTurnUp",
            "Turn-Up at the Hem",
            "A turn-up is cut on below the hem; the seams run square to it there, so that it lies flat.",
            vec![
                Field::cm("high", "Height of the Turn-Up", 4.0, 1.0, 12.0),
                Field::cm("hem", "Hem Turned In", 2.5, 0.0, 6.0),
                Field::tick("own", "As a Piece of Its Own", false),
            ],
        ),
        of(
            LENGTH,
            "slantedHem",
            "Slanted Hem",
            "The hem rises at the crease in front and drops at the crease behind.",
            vec![Field::cm("front", "Raise in Front by", 0.5, 0.0, 3.0), Field::cm("back", "Lower Behind by", 0.5, 0.0, 3.0)],
        ),
        of(
            SEAMS,
            "crotch",
            "Wider or Deeper Crotch",
            "The points of the crotch move and its curves are drawn anew; the crease follows by half of it.",
            vec![
                Field::cm("front", "Widen in Front by", 0.75, -2.0, 4.0),
                Field::cm("back", "Widen Behind by", 1.5, -3.0, 5.0),
                Field::cm("deeper", "Deeper by", 0.5, 0.0, 4.0),
            ],
        ),
        of(
            SEAMS,
            "moveSeams",
            "Move Side and Inner Seam",
            "What the front loses at a seam the back gets, so that the leg stays as wide.",
            vec![
                Field::choice("how", "New Seams", &[("even", "Beside the Old Ones"), ("slant", "Side Seam Slanted Across the Front")]),
                Field::cm("side", "Side Seam to the Front by", 1.0, -5.0, 5.0).with("how", 0),
                Field::cm("inner", "Inner Seam to the Front by", 0.0, -3.0, 3.0).with("how", 0),
                Field::cm("waist", "Beside the Side Seam at the Waist", 9.0, 1.0, 14.0).with("how", 1),
                Field::cm("low", "Ends Below the Crotch by", 7.0, 0.0, 30.0).with("how", 1),
            ],
        ),
    ]
}

pub(super) fn run(w: &Work<'_>) -> Made {
    let made = match w.kind.key {
        "legWidth" => shaped(w, |p| p.with_widths(Some(w.get("knee")), w.get("hem"), w.get("square"))),
        "cigarette" => shaped(w, |p| p.with_widths(Some(w.get("knee")), w.get("knee"), 0.0)),
        "straight" => shaped(w, |p| p.straight(w.get("wider"))),
        "flared" => shaped(w, |p| p.flared(w.get("takenIn"), w.get("out"), w.get("above"), w.on("even"))),
        "wide" => shaped(w, |p| p.with_widths(None, w.get("hem"), 0.0)),
        "legLength" => length(w),
        "legTurnUp" => turn_up(w),
        "slantedHem" => slanted(w),
        "crotch" => crotch(w),
        "moveSeams" if w.count("how") == 1 => slanted_side(w),
        "moveSeams" => shaped(w, |p| p.seams_moved(w.get("side"), w.get("inner"))),
        _ => return None,
    };
    Some(made)
}

fn shaped(w: &Work<'_>, f: impl Fn(Pair) -> Result<Pair, TrouserError>) -> Result<Outcome, TrouserError> {
    let (pieces, before) = pair(w)?;
    let now = f(before.clone())?;
    let hem = before.hem_width();
    let thigh = now.front.thigh() + now.back.thigh();
    let mut out = both(w, pieces, &before, now);
    out.say("Leg at the hem before", hem, Unit::Cm);
    out.say("Thigh of the leg", thigh, Unit::Cm);
    Ok(out)
}

fn slanted_side(w: &Work<'_>) -> Result<Outcome, TrouserError> {
    let (pieces, before) = pair(w)?;
    let now = before.clone().side_slanted(w.get("waist"), w.get("low"))?;
    let [old, new] = [&before, &now].map(|p| p.front.waist_width() + p.back.waist_width());
    let mut out = both(w, pieces, &before, now);
    out.say("Waist before, front and back", old, Unit::Cm);
    out.say("Waist now, front and back", new, Unit::Cm);
    out.notes.push("Smooth the corner where the new seam leaves the old one, or put a seam across the leg there");
    Ok(out)
}

fn length(w: &Work<'_>) -> Result<Outcome, TrouserError> {
    let (pieces, before) = pair(w)?;
    let f = &before.front;
    let y = f.hem_height();
    let from_knee = |down: f64| f.knee().map(|k| y - k - down).ok_or(TrouserError::NoKnee);
    let up = match w.count("to") {
        0 => from_knee(w.get("below"))?,
        1 => w.get("up"),
        2 => from_knee(-w.get("over"))?,
        3 => y - f.inseam.along(w.get("inner")).ok_or(TrouserError::TooShort)?.p.y,
        _ => -w.get("longer"),
    };
    let now = before.clone().shortened(up, w.on("narrow").then(|| w.get("hem")), w.get("square"))?;
    let slit = w.get("slit");
    let notch = |l: &Leg| l.side.along(slit).map(|p| l.home() * p.p);
    let notches = [notch(&now.front), notch(&now.back)];
    let mut out = both(w, pieces, &before, now);
    if slit > 0.0 {
        out.changes.iter_mut().zip(notches).for_each(|(c, n)| c.notches.extend(n));
        out.notes.push("The notches at the side show where the slit begins");
    }
    Ok(out)
}

fn turn_up(w: &Work<'_>) -> Result<Outcome, TrouserError> {
    let (pieces, before) = pair(w)?;
    let mut now = before.clone();
    let (high, turn) = (w.get("high"), w.get("hem"));
    if w.on("own") {
        return Ok(own_turn_up(pieces, &before, high, turn));
    }
    let hems = before.hem_width();
    let front = hem::turned_up(&mut now.front, high, turn)?;
    let back = hem::turned_up(&mut now.back, high, turn)?;
    let mut out = Outcome::default();
    tell(&mut out, &now);
    out.say("Leg at the hem before", hems, Unit::Cm);
    out.say("Added below the hem", 2.0 * high + turn, Unit::Cm);
    let folds = |l: &Leg, f: hem::Folds| drawn(l, f, "Umbruch", Look::Fold);
    let lines: [Vec<Drawn>; 2] = [folds(&now.front, front), folds(&now.back, back)];
    out.changes = vec![change(w, pieces[0], &before.front, now.front), change(w, pieces[1], &before.back, now.back)];
    out.changes.iter_mut().zip(lines).for_each(|(c, l)| c.lines = l);
    Ok(out)
}

/// Strips to sew to the hem in place of a turn-up that is cut on, as wide as the leg is there.
fn own_turn_up(pieces: [usize; 2], before: &Pair, high: f64, turn: f64) -> Outcome {
    let mut out = Outcome::default();
    let whole = 2.0 * high + turn;
    let both = [("Aufschlag vorne", "Hem, front", "Turn-up, front"), ("Aufschlag hinten", "Hem, back", "Turn-up, back")];
    for ((piece, leg), (name, hem, strip)) in pieces.into_iter().zip([&before.front, &before.back]).zip(both) {
        let wide = leg.hem_width();
        let mut p = super::part(name, crate::book::details::draw::rect(wide, whole), Point::new(0.5 * wide, high));
        let folds = [high, 2.0 * high].into_iter().filter(|y| *y < whole - 0.05);
        p.lines = folds.map(|y| Drawn { line: Line::polyline([(0.0, y), (wide, y)]), name: "Umbruch", look: Look::Fold }).collect();
        // Its first edge is sewn to the hem.
        p.from = Some((piece, (0..p.outline.segments()).map(|i| leg.hem.first().filter(|_| i == 0)).collect()));
        out.say(hem, wide, Unit::Cm);
        out.say(strip, crate::measure::segment_length(&p.outline, 0), Unit::Cm);
        out.parts.push(p);
    }
    out.notes.push("Make it before you open a pleat at the hem: the strip is as wide as the hem with the pleat laid");
    out
}

fn slanted(w: &Work<'_>) -> Result<Outcome, TrouserError> {
    let (pieces, before) = pair(w)?;
    let mut now = before.clone();
    hem::slanted(&mut now.front, w.get("front"));
    hem::slanted(&mut now.back, -w.get("back"));
    Ok(both(w, pieces, &before, now))
}

fn crotch(w: &Work<'_>) -> Result<Outcome, TrouserError> {
    let (pieces, before) = pair(w)?;
    let now = before.clone().crotch([w.get("front"), w.get("back")], w.get("deeper"))?;
    let width = |p: &Pair| p.front.crotch_width() + p.back.crotch_width();
    let hip = 2.0 * (before.front.wide(before.front.seat()) + before.back.wide(before.back.seat()));
    let says =
        [("Crotch width before", width(&before)), ("Crotch width, front and back", width(&now)), ("A quarter of the hip less 5", 0.25 * hip - 5.0)];
    let thigh = now.front.thigh() + now.back.thigh();
    let mut out = both(w, pieces, &before, now);
    says.into_iter().for_each(|(label, v)| out.say(label, v, Unit::Cm));
    out.say("Thigh of the leg", thigh, Unit::Cm);
    Ok(out)
}
