//! Slits with a placket: at the hem of a sleeve, at the neck, and the band along the whole front edge.

use kurbo::{Affine, Point, Vec2};

use super::draw::{MOVE, Res, button, cut, drawn, fold, frame, hole, kind, on_piece, other, rect, spaced, stitch};
use super::edge::{Bit, Edge, End, around, bit, reversed, way};
use crate::book::{Ask, Change, Field, Kind, Look, Outcome, Part, Pick, Unit, Work};
use crate::measure::length;
use crate::shape::{Line, SAME};

const CHAPTER: &str = "Slits and Plackets";
/// The shortest closed cloth that has to be left beyond a slit (cm).
const LEFT: f64 = 1.0;

pub fn kinds() -> Vec<Kind> {
    vec![
        kind(
            ("sleeveSlit", "Sleeve Slit"),
            CHAPTER,
            "A slit at the hem of the sleeve, with a shirt placket or a narrow binding.",
            vec![Ask::one(Pick::Seam, "Hem of the sleeve, near the back seam")],
            vec![
                Field::choice("style", "How It Is Finished", &[("placket", "Shirt Placket with Point"), ("bound", "Narrow Binding")]),
                Field::cm("length", "Length of the Slit", 10.0, 2.0, 40.0),
                Field::number("share", "Place on the Hem, from the Back Seam", Unit::Percent, 25.0, 5.0, 95.0),
                Field::cm("width", "Width of the Placket", 2.5, 1.0, 6.0).with("style", 0),
                Field::cm("cap", "Stitched Shut above the Slit", 2.0, 0.0, 6.0).with("style", 0),
                Field::cm("point", "Height of the Point", 2.0, 0.0, 6.0).with("style", 0),
                Field::cm("under", "Finished Width of the Binding", 1.0, 0.3, 4.0),
            ],
        ),
        kind(
            ("neckSlit", "Polo Placket"),
            CHAPTER,
            "A short opening at the centre front with two bands of its own.",
            vec![Ask::one(Pick::Seam, "Centre of the front")],
            vec![
                Field::cm("length", "Length of the Opening", 17.0, 3.0, 60.0),
                Field::cm("width", "Width of the Placket", 3.8, 1.0, 10.0),
                Field::tick("pointed", "Pointed Lower End", true),
                Field::cm("point", "Height of the Point", 2.5, 0.5, 8.0).with("pointed", 1),
                Field::cm("shut", "Stitched Shut above the End", 2.5, 0.0, 8.0),
                Field::count("buttons", "Buttons", 3.0, 0.0, 12.0),
                Field::cm("first", "First Button below the Neck", 1.9, 0.5, 20.0),
                Field::cm("last", "Last Button above the Stitching", 3.0, 0.0, 20.0),
                Field::cm("hole", "Length of a Buttonhole", 1.5, 0.5, 6.0),
                other(),
            ],
        ),
        kind(
            ("frontBand", "Front Band"),
            CHAPTER,
            "A doubled band along the whole front edge, shaped as the neck and the hem.",
            vec![Ask::one(Pick::Seam, "Centre of the front")],
            vec![
                Field::choice("way", "How It Is Sewn On", &[("edge", "To the Edge of the Front"), ("top", "On Top of the Front")]),
                Field::cm("width", "Width of the Band", 3.8, 1.0, 14.0),
                Field::count("buttons", "Buttons", 6.0, 0.0, 20.0),
                Field::cm("first", "First Button below the Neck", 1.9, 0.5, 40.0),
                Field::cm("last", "Last Button above the Hem", 10.0, 0.5, 60.0),
                Field::cm("hole", "Length of a Buttonhole", 1.5, 0.5, 6.0),
                other(),
            ],
        ),
    ]
}

pub fn sleeve(w: &Work<'_>) -> Res<Outcome> {
    let (t, given) = w.taken(0).ok_or(MOVE)?;
    let e = Edge::clicked((t, given), End::Clicked, false)?;
    let (long, under) = (w.get("length"), w.get("under"));
    let (at, front) = e.at(0.01 * w.get("share") * e.length);
    let up = -e.out(front);
    let outline = &given.piece.outline;
    let mut out = Outcome::default();
    let mut lines = vec![drawn(Line::polyline([at, at + up * long]), "Schlitz", Look::Cut)];
    out.say("Hem of the sleeve", e.length, Unit::Cm);
    out.say("Edge of the slit", long, Unit::Cm);
    let shirt = w.count("style") == 0;
    let (reach, more) = if shirt {
        let (wide, cap, point) = (w.get("width"), w.get("cap"), w.get("point"));
        let half = 0.5 * wide;
        // The band covers the slit in the middle; it is sewn on beside the slit, towards the front.
        let on = frame(at + front * half, -front, -up);
        let shut = -(long + cap);
        let tip = (point > SAME).then_some((half, shut - point));
        let face: Vec<(f64, f64)> = [(0.0, 0.0), (wide, 0.0), (wide, shut)].into_iter().chain(tip).chain([(0.0, shut)]).collect();
        let whole = [(0.0, 0.0), (2.0 * wide, 0.0), (2.0 * wide, -long), (wide, -long), (wide, shut)];
        let whole = Line::polygon(whole.into_iter().chain(tip).chain([(0.0, shut)]));
        let mut band = Part::new("Übertritt Ärmelschlitz", whole);
        band.lines.push(fold(Point::new(wide, 0.0), Point::new(wide, -long)));
        band.lines.push(stitch(Line::polyline([(0.0, -long), (wide, -long)])));
        band.lines.push(hole(Point::new(half, -0.5 * long), Vec2::new(0.0, -1.0), 1.5));
        band.notches.push(Point::new(0.0, -long));
        out.parts.push(cut(band, 2, Vec2::new(0.0, 1.0)).turned(on));
        lines.push(drawn(Line::polygon(face).turned(on), "Ansatzlinie", Look::Plain));
        out.say("Edge of the placket", long, Unit::Cm);
        (long + cap + point, half + under)
    } else {
        (long, under)
    };
    if !on_piece(outline, &Line::polyline([at + up * 0.1, at + up * (reach + LEFT)])) {
        return Err("The slit is too long for this piece".into());
    }
    let (name, edge) = if shirt { ("Untertritt Ärmelschlitz", long) } else { ("Einfassung Ärmelschlitz", 2.0 * long) };
    let mut strip = Part::new(name, rect(2.0 * under, edge));
    strip.lines.push(fold(Point::new(under, 0.0), Point::new(under, edge)));
    if !shirt {
        // The end of the slit is in the middle of the strip.
        strip.notches = vec![Point::new(0.0, long), Point::new(2.0 * under, long)];
    }
    out.parts.push(cut(strip, 2, Vec2::new(0.0, 1.0)).turned(frame(at, front, up)));
    out.say("Edge of the binding", edge, Unit::Cm);
    out.say("Edge that is sewn to the cuff", e.length + more, Unit::Cm);
    out.changes.push(Change { piece: t.piece, lines, notches: vec![at], ..Change::default() });
    Ok(out)
}

/// The edge of half a band from its fold round to its fold again, doubled: the outline of the whole one.
fn doubled(half: Bit, (a, b): (Point, Point)) -> Bit {
    let image = reversed((half.0.turned(Affine::reflect(a, b - a)), half.1.clone()));
    around(vec![half, image])
}

/// The buttons in the middle of a band, `down` its length from `top`, or their holes along it.
fn closing(part: &mut Part, places: &[Point], down: Vec2, holes: Option<f64>) {
    for p in places {
        match holes {
            Some(long) => part.lines.push(hole(*p, -down, long)),
            None => part.lines.extend(button(*p, down)),
        }
    }
}

fn places(w: &Work<'_>, top: Point, down: Vec2, end: f64) -> Res<Vec<Point>> {
    let count = w.count("buttons");
    let (first, last) = (w.get("first"), end - w.get("last"));
    if count > 1 && last < first {
        return Err("There is no room for these buttons".into());
    }
    Ok(spaced(first, last, count).into_iter().map(|d| top + d * down).collect())
}

pub fn neck(w: &Work<'_>) -> Res<Outcome> {
    let (t, given) = w.taken(0).ok_or(MOVE)?;
    let mut e = Edge::clicked((t, given), End::Upper, w.on("other"))?;
    e.straight()?;
    let (long, half) = (w.get("length"), 0.5 * w.get("width"));
    let point = if w.on("pointed") { w.get("point") } else { 0.0 };
    if long + point + LEFT > e.length {
        return Err("The opening is longer than the centre front".into());
    }
    let (a, down, own) = (e.a, e.chord(), e.sides()[1]);
    let inward = -e.out(down);
    // The neck over half the band, from the centre.
    let neck = e.beyond(false, down, half)?;
    let side = neck.0.nodes.last().map(|n| n.p).ok_or(MOVE)?;
    let (middle, corner, tip) = (a + down * long, a + down * long + inward * half, a + down * (long + point));
    if (corner - side).dot(down) < 1.0 {
        return Err("The opening is shorter than the neck is deep".into());
    }
    e.point(side)?;
    e.point(middle)?;
    e.replace(bit(Line::polyline([side, corner, middle]), own))?;
    let mut change = e.change(t.piece);
    if point > 0.0 {
        change.lines.push(stitch(Line::polyline([corner, tip])));
    }
    change.notches.push(corner);

    let mirror = Affine::reflect(a, down);
    let far = (neck.0.turned(mirror), neck.1.clone());
    let sides = |end: &[Point]| {
        let line = |points: Vec<Point>| bit(Line::polyline(points), own);
        let low = [mirror * corner].into_iter().chain(end.iter().copied()).chain([corner]).collect();
        doubled(way(vec![reversed(neck.clone()), far.clone(), line(vec![mirror * side, mirror * corner]), line(low)]), (side, corner))
    };
    let shut = a + down * (long - w.get("shut"));
    let places = places(w, a, down, long - w.get("shut"))?;
    let mut out = Outcome::default();
    out.say("Edge of the opening", side.distance(corner), Unit::Cm);
    for (name, end, holes) in [("Blende oben", if point > 0.0 { vec![tip] } else { vec![] }, Some(w.get("hole"))), ("Blende unten", vec![], None)] {
        let (outline, from) = sides(&end);
        let mut part = Part::new(name, outline);
        part.from = Some((t.piece, from));
        part.lines.push(fold(side, corner));
        part.lines.push(drawn(Line::polyline([a, middle]), "Vordere Mitte", Look::Plain));
        closing(&mut part, &places, down, holes);
        if w.get("shut") > SAME {
            part.lines.push(stitch(Line::polyline([shut - inward * half, shut + inward * half])));
        }
        part.notches = vec![a, mirror * corner];
        out.parts.push(cut(part, 1, down));
    }
    out.say("Edge of the bands", (mirror * side).distance(mirror * corner), Unit::Cm);
    out.say("Neck on one band", 2.0 * length(&neck.0), Unit::Cm);
    out.changes.push(change);
    out.notes.push("Lay the front on the fold before you cut it");
    Ok(out)
}

pub fn band(w: &Work<'_>) -> Res<Outcome> {
    let (t, given) = w.taken(0).ok_or(MOVE)?;
    let mut e = Edge::clicked((t, given), End::Upper, w.on("other"))?;
    e.straight()?;
    let half = 0.5 * w.get("width");
    let (a, b, down, own) = (e.a, e.b, e.chord(), e.sides()[1]);
    let (neck, hem) = (e.beyond(false, down, half)?, e.beyond(true, down, half)?);
    let end = |bit: &Bit| bit.0.nodes.last().map(|n| n.p).ok_or(MOVE);
    let (top, low) = (end(&neck)?, end(&hem)?);
    let mirror = Affine::reflect(a, down);
    let image = |b: &Bit| (b.0.turned(mirror), b.1.clone());
    // Folded at its outer edge, sewn on with the inner one.
    let (over, under) = (mirror * top, mirror * low);
    let whole = way(vec![reversed(image(&neck)), neck.clone(), bit(Line::polyline([top, low]), own), reversed(hem.clone()), image(&hem)]);
    let (outline, from) = doubled(whole, (over, under));
    let mut part = Part::new("Blende", outline);
    part.from = Some((t.piece, from));
    part.lines.push(fold(over, under));
    part.lines.push(drawn(Line::polyline([a, b]), "Vordere Mitte", Look::Plain));
    let places = places(w, a, down, e.length)?;
    closing(&mut part, &places, down, Some(w.get("hole")));
    part.notches = vec![a, b];
    let mut out = Outcome::default();
    let mut change = Change { piece: t.piece, ..Change::default() };
    if w.count("way") == 0 {
        e.point(top)?;
        e.point(low)?;
        e.replace(bit(Line::polyline([top, low]), own))?;
        change = e.change(t.piece);
    } else {
        change.lines.push(drawn(Line::polyline([top, low]), "Ansatzlinie", Look::Plain));
    }
    for p in &places {
        part.lines.extend(button(*p, down));
    }
    out.changes.push(change);
    out.say("Edge of the front", top.distance(low), Unit::Cm);
    out.say("Edge of the band", top.distance(low), Unit::Cm);
    out.parts.push(cut(part, if w.count("way") == 0 { 2 } else { 1 }, down));
    Ok(out)
}
