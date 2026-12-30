//! Slits with a placket: at the hem of a sleeve, at the neck, and the band along the whole front edge.

use kurbo::{Affine, Point, Vec2};

use super::super::collars::bent::along;
use super::draw::{FOLD, MOVE, Res, button, cut, drawn, fold, frame, hole, kind, on_piece, other, rect, rounded, spaced, stitch};
use super::edge::{Bit, Edge, End, around, bit, mirrored, reversed, walk, way};
use crate::book::{Ask, Change, Field, Kind, Look, Outcome, Part, Pick, Unit, Work};
use crate::measure::length;
use crate::shape::{Line, SAME, backwards, inside};

const CHAPTER: &str = "Slits and Plackets";
const CURVED: &str = "This edge is curved: take a facing of the same shape, or draw the front edge straight first";
/// The shortest closed cloth that has to be left beyond a slit (cm).
const LEFT: f64 = 1.0;
/// What is cut open between the placket and the binding that are one piece (cm).
const GAP: f64 = 1.0;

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
                Field::count("buttons", "Buttons", 1.0, 0.0, 6.0).with("style", 0),
                Field::tick("whole", "Placket and Binding in One Piece", false).with("style", 0),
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
                Field::choice("edge", "Visible Edge", &[("straight", "Straight"), ("slanted", "Slanted, Wider at the Neck")]),
                Field::cm("wider", "Wider at the Neck by", 2.5, 0.0, 10.0).with("edge", 1),
                Field::cm("drop", "Neck Edge of the Band Drops by", 1.5, 0.0, 10.0).with("edge", 1),
                Field::cm("beside", "Buttons inside the Slanted Edge by", 1.0, 0.3, 10.0).with("edge", 1),
                Field::cm("pleat", "Pleat below the Opening", 0.0, 0.0, 20.0),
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
                Field::cm("collar", "Goes on over a Collar This High", 0.0, 0.0, 20.0),
                Field::choice("closed", "Closed with", &[("holes", "Buttonholes in the Middle"), ("studs", "Press Studs near the Free Edge")]),
                Field::cm("beside", "Press Studs from the Edges", 1.5, 0.5, 6.0).with("closed", 1),
                Field::cm("round", "Corners at the Free Edge Rounded by", 0.0, 0.0, 6.0),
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
        let count = w.count("buttons");
        let holes: Vec<_> = (0..count).map(|k| -long * (k as f64 + 0.5) / count as f64).collect();
        band.lines.extend(holes.iter().map(|y| hole(Point::new(half, *y), Vec2::new(0.0, -1.0), 1.5)));
        band.notches.push(Point::new(0.0, -long));
        if w.on("whole") {
            // The slit is cut in the middle of the strip between the two folded parts.
            let first = (2.0 * wide, GAP);
            let last = first.0 + first.1 + 2.0 * under;
            let points = [(0.0, 0.0), (last, 0.0), (last, -long), (wide, -long), (wide, shut)];
            band.outline = Line::polygon(points.into_iter().chain(tip).chain([(0.0, shut)]));
            let level = |x: f64| Line::polyline([(x, 0.0), (x, -long)]);
            band.lines.extend([first.0, first.0 + first.1, last - under].map(|x| drawn(level(x), FOLD, Look::Fold)));
            band.lines.push(drawn(level(first.0 + 0.5 * first.1), "Schlitz", Look::Cut));
            band.name = "Besatz Ärmelschlitz".into();
            band.notches = vec![Point::new(first.0 + 0.5 * first.1, 0.0)];
            let on = frame(at + front * (first.0 + 0.5 * first.1), -front, -up);
            out.parts.push(cut(band, 2, Vec2::new(0.0, 1.0)).turned(on));
        } else {
            out.parts.push(cut(band, 2, Vec2::new(0.0, 1.0)).turned(on));
        }
        lines.push(drawn(Line::polygon(face).turned(on), "Ansatzlinie", Look::Plain));
        out.say("Edge of the placket", long, Unit::Cm);
        (long + cap + point, half + under)
    } else {
        (long, under)
    };
    if !on_piece(outline, &Line::polyline([at + up * 0.1, at + up * (reach + LEFT)])) {
        return Err("The slit is too long for this piece".into());
    }
    if shirt && w.on("whole") {
        out.notes.push("Lay the cutting line on the slit, the wide part towards the front of the sleeve");
    }
    let (name, edge) = if shirt { ("Untertritt Ärmelschlitz", long) } else { ("Einfassung Ärmelschlitz", 2.0 * long) };
    let mut strip = Part::new(name, rect(2.0 * under, edge));
    strip.lines.push(fold(Point::new(under, 0.0), Point::new(under, edge)));
    if !shirt {
        // The end of the slit is in the middle of the strip.
        strip.notches = vec![Point::new(0.0, long), Point::new(2.0 * under, long)];
    }
    if !(shirt && w.on("whole")) {
        out.parts.push(cut(strip, 2, Vec2::new(0.0, 1.0)).turned(frame(at, front, up)));
    }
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
    e.foldable()?;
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
    let deep = 0.5 * w.get("pleat");
    e.point(side)?;
    if deep > SAME {
        // Half the pleat goes on beyond the centre, and the hem with it, mirrored.
        let out = e.out(down);
        let low = e.beyond(true, down, deep)?;
        let low = (low.0.turned(Affine::reflect(e.b, down)), low.1);
        let end = low.0.nodes.last().map(|n| n.p).ok_or(MOVE)?;
        if (end - middle).dot(down) < LEFT {
            return Err("The opening is longer than the centre front".into());
        }
        e.replace(way(vec![bit(Line::polyline([side, corner, middle + out * deep, end]), own), reversed(low)]))?;
    } else {
        e.point(middle)?;
        e.replace(bit(Line::polyline([side, corner, middle]), own))?;
    }
    let mut change = e.change(t.piece);
    if deep > SAME {
        change.lines.push(drawn(Line::polyline([middle, e.b]), "Falte", Look::Fold));
    }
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
    let mut out = Outcome::default();
    out.say("Edge of the opening", side.distance(corner), Unit::Cm);
    if w.count("edge") == 1 {
        let tip = (point > 0.0).then_some(tip);
        // The neck goes on beyond the centre, sloping down.
        let on = Line::polyline([a - inward * half + down * w.get("drop"), a]);
        let half = way(vec![bit(on, None), neck.clone(), bit(Line::polyline([side, corner].into_iter().chain(tip).chain([mirror * corner])), own)]);
        slanted(w, t.piece, half, [a, middle], (&mut change, &mut out))?;
        out.changes.push(change);
        out.notes.push("Lay the front on the fold before you cut it");
        return Ok(out);
    }
    let shut = a + down * (long - w.get("shut"));
    let places = places(w, a, down, long - w.get("shut"))?;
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

/// The two bands of an opening whose visible edge is slanted. `half` runs over the neck, down the opening and
/// round its lower end, from corner to corner of the visible edge; `centre` is the centre front beside it.
fn slanted(w: &Work<'_>, piece: usize, mut half: Bit, centre: [Point; 2], (change, out): (&mut Change, &mut Outcome)) -> Res<()> {
    let [a, b] = centre;
    let down = (b - a).normalize();
    let back = backwards(&half.0);
    let (corner, run) = walk(&back, length(&back));
    let upper = corner + run * w.get("wider");
    half = way(vec![bit(Line::polyline([upper, corner]), None), half]);
    let lower = half.0.nodes.last().map(|n| n.p).ok_or(MOVE)?;
    let slant = (lower - upper).normalize();
    let inward = Vec2::new(-slant.y, slant.x);
    let inward = if inward.dot(run) > 0.0 { -inward } else { inward };
    let long = upper.distance(lower) - w.get("shut");
    let places = places(w, upper + inward * w.get("beside"), slant, long)?;
    let middle = || drawn(Line::polyline(centre), "Vordere Mitte", Look::Plain);
    let (outline, from) = doubled(half.clone(), (upper, lower));
    let mut over = Part::new("Blende oben", outline);
    over.from = Some((piece, from));
    over.lines.push(fold(upper, lower));
    over.lines.push(middle());
    over.notches = vec![a];
    closing(&mut over, &places, slant, Some(w.get("hole")));
    let (outline, from) = around(vec![half, bit(Line::polyline([lower, upper]), None)]);
    let mut under = Part::new("Blende unten", outline);
    under.from = Some((piece, from));
    under.lines.push(middle());
    under.notches = vec![a];
    // The buttons lie under the holes: on the other front where it reaches that far, or else on the lower band.
    let region = change.outline.as_ref().ok_or(MOVE)?.to_path();
    let mirror = Affine::reflect(a, down);
    for p in places {
        if inside(&region, mirror * p) {
            change.lines.extend(button(mirror * p, mirrored(slant, down)));
        } else {
            under.lines.extend(button(p, slant));
        }
    }
    out.say("Slanted edge", upper.distance(lower), Unit::Cm);
    out.parts.push(cut(over, 1, slant));
    out.parts.push(cut(under, 2, down));
    Ok(())
}

pub fn band(w: &Work<'_>) -> Res<Outcome> {
    let (t, given) = w.taken(0).ok_or(MOVE)?;
    let e = Edge::clicked((t, given), End::Upper, w.on("other"))?;
    if e.straight().is_ok() {
        return layered(w, false);
    }
    // Along a centre that bends there is no fold: the band gets a seam at its free edge.
    let made = along(w, 0.5 * w.get("width") + 0.1, |w| layered(w, true)).ok_or(CURVED)?;
    made.map(|mut out| {
        out.notes.push("The centre front bends, and cloth cannot be folded there: the band is cut in two layers with a seam at its free edge");
        out
    })
}

/// The band on a straight centre, folded at its free edge, or `sewn` there.
fn layered(w: &Work<'_>, sewn: bool) -> Res<Outcome> {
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
    let collar = w.get("collar");
    let (end, up) = (over, -down * collar);
    let over = if collar > SAME { mirror * top + up } else { over };
    let upper = if collar > SAME {
        vec![bit(Line::polyline([over, top + up]), None), bit(Line::polyline([top + up, low]), own)]
    } else {
        vec![reversed(image(&neck)), neck.clone(), bit(Line::polyline([top, low]), own)]
    };
    let whole = way(upper.into_iter().chain([reversed(hem.clone()), image(&hem)]).collect());
    let round = w.get("round");
    let sewn = sewn || round > SAME;
    let (outline, from) = if sewn {
        // Rounded corners need an edge with a seam, not a fold.
        // Its ends consist of two halves that meet at the centre front.
        if round > SAME && (2.0 * round > over.distance(under) || round > half - 0.02) {
            return Err("The corners can be rounded by less than half the width of the band".into());
        }
        let (line, from) = around(vec![whole, bit(Line::polyline([under, over]), None)]);
        if round > SAME { rounded((line, from), &[over, under], round)? } else { (line, from) }
    } else {
        doubled(whole, (over, under))
    };
    let mut part = Part::new("Blende", outline);
    part.from = Some((t.piece, from));
    if !sewn {
        part.lines.push(fold(over, under));
    }
    part.lines.push(drawn(Line::polyline([a + up, b]), "Vordere Mitte", Look::Plain));
    let mut places = places(w, a, down, e.length)?;
    if w.count("closed") == 0 {
        closing(&mut part, &places, down, Some(w.get("hole")));
    } else {
        // Near the free edge, and two more over the collar.
        let beside = w.get("beside");
        if collar > 2.0 * beside {
            places.extend([a + up + down * beside, a - down * beside]);
        }
        let out = e.out(down) * (half - beside);
        places = places.into_iter().map(|p| p + out).collect();
    }
    part.notches = if collar > SAME { vec![top, end, b] } else { vec![a, b] };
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
    if collar > SAME {
        out.say("Edge of the front and the collar", top.distance(low) + collar, Unit::Cm);
    }
    out.say("Edge of the band", (top + up).distance(low), Unit::Cm);
    // On top of the front only one side is covered; on its edge both fronts have a band.
    let layers = if sewn { 2 } else { 1 };
    out.parts.push(cut(part, if w.count("way") == 0 { 2 * layers } else { layers }, down));
    Ok(out)
}
