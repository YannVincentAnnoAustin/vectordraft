//! Casings for a cord or elastic, and ribbing.

use kurbo::{Point, Vec2};

use super::draw::{FOLD, MOVE, Res, cut, drawn, drill, fold, kind, rect, stitch};
use super::edge::{Edge, End};
use crate::book::{Ask, Change, Field, Inner, Kind, Look, Outcome, Part, Pick, Unit, Work};
use crate::facing::{comes_from, facing};
use crate::measure::{length, place_on, seams};
use crate::shape::SAME;
use crate::split::split;

const CHAPTER: &str = "Casings and Ribbing";

pub fn kinds() -> Vec<Kind> {
    vec![
        kind(
            ("casing", "Casing with Eyelets"),
            CHAPTER,
            "A casing for a cord or elastic at the edge of a hood, a waist or a hem.",
            vec![Ask::one(Pick::Seam, "Edge with the casing, near the opening")],
            vec![
                Field::choice(
                    "way",
                    "Casing",
                    &[("in", "Cut On and Turned In"), ("facing", "A Facing of the Same Shape"), ("strip", "A Doubled Strip Sewn to the Edge")],
                ),
                Field::cm("width", "Finished Width", 2.5, 0.5, 12.0),
                Field::choice("eyelets", "Eyelets", &[("one", "One, near the Click"), ("both", "At Both Ends"), ("none", "No Eyelets")]),
                Field::cm("from", "Eyelet from the End", 2.5, 0.5, 40.0),
                Field::cm("size", "Size of an Eyelet", 0.8, 0.2, 3.0),
            ],
        ),
        kind(
            ("ribbing", "Ribbing"),
            CHAPTER,
            "A knitted band that is shorter than the edge it is stretched onto.",
            vec![Ask::some(Pick::Seam, "Edges that get the ribbing, in their order", 1)],
            vec![
                Field::number("share", "Length of the Ribbing", Unit::Percent, 85.0, 30.0, 100.0),
                Field::cm("height", "Finished Height", 6.0, 1.0, 40.0),
                Field::tick("doubled", "Doubled, with a Fold", true),
                Field::tick("twice", "Edges of Half a Garment", true),
                Field::tick("shorten", "Take the Height off the Pieces", false),
            ],
        ),
    ]
}

pub fn casing(w: &Work<'_>) -> Res<Outcome> {
    let (t, given) = w.taken(0).ok_or(MOVE)?;
    let mut e = Edge::clicked((t, given), End::Clicked, false)?;
    let (wide, from) = (w.get("width"), w.get("from"));
    let mut places = match w.count("eyelets") {
        0 => vec![from],
        1 => vec![from, e.length - from],
        _ => vec![],
    };
    if places.iter().any(|d| *d < 0.0 || *d > e.length) {
        return Err("The eyelet lies beyond the end of the edge".into());
    }
    let mut out = Outcome::default();
    out.say("Edge with the casing", e.length, Unit::Cm);
    let mut eyelets = vec![];
    let mut change = Change { piece: t.piece, ..Change::default() };
    if w.count("way") == 2 {
        let mut strip = Part::new("Tunnelstreifen", rect(e.length, 2.0 * wide));
        strip.lines.push(fold(Point::new(0.0, wide), Point::new(e.length, wide)));
        strip.lines.extend(places.drain(..).flat_map(|d| drill(Point::new(d, 0.5 * wide), w.get("size"), "Öse")));
        out.say("Edge of the strip", e.length, Unit::Cm);
        out.parts.push(cut(strip, 1, Vec2::new(1.0, 0.0)));
    } else {
        for d in places {
            let (p, along) = e.at(d);
            eyelets.extend(drill(p - e.out(along) * (0.5 * wide), w.get("size"), "Öse"));
        }
        let seam = e.inset(0.0, e.length, wide)?;
        if w.count("way") == 0 {
            if e.straight().is_err() {
                return Err("This edge is curved. Take a facing of the same shape".into());
            }
            let made = e.layers(&[wide])?;
            change = e.change(t.piece);
            change.lines.extend(made.folds.into_iter().map(|l| drawn(l, FOLD, Look::Fold)));
        } else {
            let made = facing(&given.piece, t.seam, wide).map_err(|e| e.to_string())?;
            let mut p = Part::new("Tunnelbeleg", made.piece.outline);
            p.lines.extend(eyelets.iter().cloned());
            p.from = Some((t.piece, made.segments));
            out.say("Edge of the facing", e.length, Unit::Cm);
            out.parts.push(cut(p, 1, e.chord()));
        }
        change.lines.push(stitch(seam));
    }
    if w.count("way") > 0 {
        out.notes.push("If the edge goes on in the other half, cut the casing on the fold or twice");
    }
    change.lines.extend(eyelets);
    out.changes.push(change);
    Ok(out)
}

pub fn ribbing(w: &Work<'_>) -> Res<Outcome> {
    let (share, high) = (0.01 * w.get("share"), w.get("height"));
    let mut out = Outcome::default();
    let mut long = vec![];
    for t in w.all(0) {
        let given = w.input.pieces.get(t.piece).ok_or(MOVE)?;
        let e = Edge::clicked((t, given), End::Upper, false)?;
        if !w.on("shorten") {
            long.push(e.length);
            continue;
        }
        if out.changes.iter().any(|c| c.piece == t.piece) {
            return Err("The height can only be taken off one edge of a piece".into());
        }
        let edge = e.inset(0.0, e.length, high)?;
        let old = &given.piece.outline;
        let middle = seams(old).get(t.seam).map(|s| place_on(old, s, 0.5 * s.length)).ok_or(MOVE)?;
        let halves = split(&given.piece, &edge, 0.05).map_err(|e| e.to_string())?;
        let half = halves.into_iter().find(|h| h.piece.outline.nearest(middle).is_none_or(|n| n.distance > 0.01)).ok_or(MOVE)?;
        let segments = comes_from(&half.piece.outline, old).into_iter().map(|s| s.or(e.sides()[1])).collect();
        let whole = |i: usize| given.piece.inner.get(i).map_or(0.0, length);
        let inner = half.piece.inner.into_iter().zip(half.from);
        let inner = inner.map(|(line, from)| Inner { divided: length(&line) < whole(from) - 10.0 * SAME, line, from }).collect();
        long.push(length(&edge));
        out.changes.push(Change { piece: t.piece, outline: Some(half.piece.outline), segments, inner: Some(inner), ..Change::default() });
    }
    let times = if w.on("twice") { 2.0 } else { 1.0 };
    let sum = times * long.iter().sum::<f64>();
    let band = sum * share;
    let across = if w.on("doubled") { 2.0 * high } else { high };
    let mut p = Part::new("Bündchen", rect(band, across));
    if w.on("doubled") {
        p.lines.push(fold(Point::new(0.0, high), Point::new(band, high)));
    }
    // Where one edge ends and the next one begins; the other half of the garment follows in turn.
    let back: Vec<f64> = if w.on("twice") { long.iter().rev().copied().collect() } else { vec![] };
    let mut x = 0.0;
    let all: Vec<f64> = long.iter().chain(&back).copied().collect();
    for l in all.iter().take(all.len().saturating_sub(1)) {
        x += l * share;
        p.notches.push(Point::new(x, 0.0));
        if w.on("doubled") {
            p.notches.push(Point::new(x, across));
        }
    }
    out.parts.push(cut(p, 1, Vec2::new(0.0, 1.0)));
    out.say("Edges together", sum, Unit::Cm);
    out.say("Ribbing", band, Unit::Cm);
    out.notes.push("Try the stretch of your knit first. Stretch the ribbing from notch to notch as you sew");
    Ok(out)
}
