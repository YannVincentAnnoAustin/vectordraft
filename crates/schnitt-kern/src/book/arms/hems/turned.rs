//! A cuff for a short sleeve that is cut on: it is turned over the hem, and its points stand off.

use super::CHAPTER;
use crate::book::arms::fitting::read::{Res, bowed, hanging, kept, piece_of};
use crate::book::arms::walk::{CURVE, Edge};
use crate::book::{Ask, Field, Kind, NO_ROOM, Outcome, Part, Pick, Unit, Work};
use crate::lay_on::run::{arrives, close, end, long, start, straight};
use crate::shape::{Line, backwards, crosses_itself, inside};
use kurbo::{Point, Vec2};

pub const KEY: &str = "turnedCuff";

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Turned Cuff with Points",
        chapter: CHAPTER,
        about: "A cuff for a short sleeve cut in one with the body; its points stand off at the upper arm.",
        asks: vec![
            Ask::one(Pick::Seam, "Hem of the sleeve on the front, near the upper arm"),
            Ask::maybe(Pick::Seam, "Hem of the sleeve on the back, near the upper arm"),
        ],
        fields: vec![
            Field::cm("cuffOver", "Height at the Upper Arm", 7.0, 1.0, 15.0),
            Field::cm("cuffUnder", "Height under the Arm", 3.0, 1.0, 15.0),
            Field::cm("offOver", "Point Stands Off at the Upper Arm by", 1.5, 0.0, 5.0),
            Field::cm("offUnder", "Point Stands Off under the Arm by", 0.3, 0.0, 3.0),
            Field::cm("cuffBow", "Edge Is Hollow by", 1.0, 0.0, 3.0),
        ],
    }
}

/// The hem of a sleeve from the upper arm to the underarm, and the two edges that leave it into the piece.
struct Sleeve {
    hem: Line,
    over: Line,
    under: Line,
}

fn read(w: &Work<'_>, i: usize) -> Res<Option<(usize, Sleeve)>> {
    let Some((t, given)) = w.taken(i) else { return Ok(None) };
    let outline = &given.piece.outline;
    let e = Edge::of(outline);
    let hem = e.whole(t.seam, CURVE);
    let beside = |after: bool| e.run(e.whole(hem.beside(after), CURVE));
    let line = e.run(hem);
    if long(&line) > 40.0 || long(&line) < 6.0 {
        return Err("Click the hem of a short sleeve that is cut in one with the piece".into());
    }
    let (before, after) = (backwards(&beside(false)), beside(true));
    let sleeve = if t.at.distance(start(&line)) < t.at.distance(end(&line)) {
        Sleeve { hem: line, over: before, under: after }
    } else {
        Sleeve { hem: backwards(&line), over: after, under: before }
    };
    Ok(Some((t.piece, sleeve)))
}

/// The point `far` along an edge from the hem, moved `off` out of the piece.
fn point(edge: &Line, outline: &Line, far: f64, off: f64) -> Res<Point> {
    if long(edge) < far + 0.5 {
        return Err("The sleeve is too short for this cuff: make the cuff lower".into());
    }
    let to = piece_of(edge, 0.0, far)?;
    let (p, way) = (end(&to), arrives(&to));
    let square = Vec2::new(-way.y, way.x);
    let area = outline.to_path();
    let out = if inside(&area, p + square * 0.2) { -square } else { square };
    Ok(p + out * off)
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let mut out = Outcome::default();
    let sides = [read(w, 0)?, read(w, 1)?];
    if let [Some(f), Some(b)] = &sides
        && f.0 == b.0
    {
        return Err("Front and back must be two pieces".into());
    }
    let told = [
        ("Aufschlag vorne", ["Hem, front", "Cuff on the hem, front", "Cuff at the upper arm, front", "Cuff under the arm, front"]),
        ("Aufschlag hinten", ["Hem, back", "Cuff on the hem, back", "Cuff at the upper arm, back", "Cuff under the arm, back"]),
    ];
    for ((number, s), (name, says)) in sides.into_iter().flatten().zip(told) {
        let outline = &w.input.pieces.get(number).ok_or(NO_ROOM)?.piece.outline;
        let over = point(&s.over, outline, w.get("cuffOver"), w.get("offOver"))?;
        let under = point(&s.under, outline, w.get("cuffUnder"), w.get("offUnder"))?;
        let (first, last) = (start(&s.hem), end(&s.hem));
        let half = over.midpoint(under);
        let to_hem = first.midpoint(last) - half;
        let v = (over - under).normalize();
        let square = Vec2::new(-v.y, v.x);
        let bow = if square.dot(to_hem) < 0.0 { -square } else { square } * w.get("cuffBow");
        let line = close(&[&s.hem, &straight(last, under), &bowed(under, over, bow), &straight(over, first)]);
        if crosses_itself(&line) || to_hem.hypot() < bow.hypot() + 0.5 {
            return Err("The edges of the cuff would meet: make it higher or its edge less hollow".into());
        }
        let hem = long(&s.hem);
        for (label, cm) in says.into_iter().zip([hem, hem, over.distance(first), under.distance(last)]) {
            out.say(label, cm, Unit::Cm);
        }
        let mut part = Part::new(name, line);
        part.from = Some((number, kept(&part.outline, outline, &[(&s.hem, &s.hem)])));
        out.parts.push(hanging(part, (last - first).normalize(), 4));
    }
    out.notes.push("Sew the front and the back cuff together at the upper arm and under the arm, then turn the cuff over the hem");
    Ok(out)
}
