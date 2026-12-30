//! A sleeve that is bent like the arm: divided at the elbow, with more length there and none at the other seams.

use kurbo::{Affine, Point};

use super::CHAPTER;
use crate::book::arms::fitting::read::{Res, bowed, hanging, on, piece_of, whole};
use crate::book::arms::set_in::Arm;
use crate::book::arms::walk::along;
use crate::book::darts::shared::{on_cloth, origins};
use crate::book::shape::torso::inner_on;
use crate::book::{Ask, Drawn, Field, Inner, Kind, Look, NO_ROOM, Outcome, Part, Pick, Unit, Work};
use crate::bridge::stretched;
use crate::lay_on::run::{arrives, at, between, chain, close, curve, end, far_along, hit, leaves, long, pulled, pulled_at_start, start};
use crate::points::ON_LINE;
use crate::shape::{Line, Piece, backwards, crosses_itself};
use crate::spread::{Opening, spread};

pub const KEY: &str = "bentElbow";

/// Where the wedges lie, as parts of the seam at the elbow between the cross seams.
const AT: [f64; 2] = [1.0 / 3.0, 2.0 / 3.0];

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Bent Elbow",
        chapter: CHAPTER,
        about: "The sleeve is divided into an upper and an under sleeve, and gets more length only at the elbow, so that it is bent like the arm.",
        asks: vec![Ask::one(Pick::Seam, "Cap of the sleeve")],
        fields: vec![
            Field::cm("above", "Seam above the Back Notch by", 2.0, 0.0, 12.0),
            Field::number("behind", "Under Sleeve at the Hem", Unit::Percent, 33.0, 15.0, 50.0),
            Field::cm("bow", "Seam Bowed to the Front by", 1.0, 0.0, 4.0),
            Field::cm("more", "Longer at the Elbow by, Twice", 1.5, 0.3, 4.0),
            Field::tick("across", "Divide the Upper Sleeve across", true),
            Field::cm("upperDown", "Upper Cross Seam below the Armhole by", 15.0, 5.0, 30.0).with("across", 1),
            Field::cm("lowerFront", "Lower Cross Seam above the Hem in Front by", 15.0, 3.0, 30.0).with("across", 1),
            Field::cm("lowerBack", "Lower Cross Seam above the Hem Behind by", 10.0, 3.0, 30.0).with("across", 1),
            Field::tick("swapped", "Front and Back of the Sleeve Swapped", false),
        ],
    }
}

/// A part of the sleeve opened along lines, and how each bit of it moved.
struct Bent {
    outline: Line,
    /// The seam at the elbow, down.
    elbow: Line,
    moves: Vec<(Line, Affine)>,
}

/// A smooth line instead of one that was opened at these places (cm): through each of them and midway between.
fn smooth(line: &Line, open: [f64; 2]) -> Line {
    const REACH: f64 = 4.0;
    let whole = long(line);
    let all = [0.0, open[0], 0.5 * (open[0] + open[1]), open[1], whole];
    let place = |cm: f64| at(line, cm.clamp(0.0, whole)).unwrap_or_default();
    let way = |cm: f64| {
        let near = REACH.min(cm).min(whole - cm);
        if cm <= 0.0 {
            leaves(line)
        } else if cm >= whole {
            arrives(line)
        } else {
            (place(cm + near) - place(cm - near)).normalize()
        }
    };
    let bits: Vec<Line> = all.iter().zip(all.iter().skip(1)).map(|(p, q)| curve(place(*p), way(*p), place(*q), way(*q))).collect();
    chain(&bits.iter().collect::<Vec<_>>())
}

/// `outline` opened by `more` at each of `lines`, which run from the seam that stays to the elbow. Both seams are given
/// by their upper and lower ends, and get smooth; the one that stays keeps its length.
fn opened(outline: &Line, lines: [(Point, Point); 2], more: f64, elbow: [Point; 2], stays: [Point; 2]) -> Res<Bent> {
    let all = lines.map(|(p, q)| Opening { start: p, end: q, at_start: 0.0, at_end: more });
    let [(a, b), (c, d)] = lines;
    let piece = Piece { outline: outline.clone(), inner: vec![] };
    let hold = a.midpoint(b).midpoint(c.midpoint(d));
    let made = spread(&piece, &all, Some(hold), true, ON_LINE).map_err(|e| e.to_string())?;
    let motion = |p: Point| {
        let far = |l: &Line| l.nearest(p).map_or(f64::INFINITY, |n| n.distance);
        made.parts.iter().min_by(|a, b| far(&a.0).total_cmp(&far(&b.0))).map_or(p, |(_, by)| *by * p)
    };
    let node = |p: Point| made.outline.nodes.iter().position(|n| n.p.distance(motion(p)) < 1e-4).ok_or(NO_ROOM);
    let line = |l: &Line, p: Point, q: Point| Ok::<_, String>(between(l, node(p)?, node(q)?));
    // The one of the two seams that the outline runs down, and the one it runs up.
    let near = |l: &Line, p: Point| l.nearest(p).is_some_and(|n| n.distance < 0.01);
    let first = line(&made.outline, elbow[0], elbow[1])?;
    let down_elbow = near(&first, motion(b));
    let (down, up) = if down_elbow { (elbow, stays) } else { (stays, elbow) };
    let [one, low, two, high] = [
        line(&made.outline, down[0], down[1])?,
        line(&made.outline, down[1], up[1])?,
        line(&made.outline, up[1], up[0])?,
        line(&made.outline, up[0], down[0])?,
    ];
    let (old_elbow, old_stay) = if down_elbow { (one, backwards(&two)) } else { (backwards(&two), one) };
    // The middle of the gap that came of the place `p`: between where its two sides went.
    let gap = |line: &Line, p: Point| {
        let sides = made.parts.iter().filter(|(l, _)| near(l, p)).map(|(_, by)| far_along(line, *by * p)).collect::<Vec<_>>();
        sides.iter().sum::<f64>() / sides.len().max(1) as f64
    };
    let new_elbow = smooth(&old_elbow, [b, d].map(|p| gap(&old_elbow, p)));
    let stay = smooth(&old_stay, [a, c].map(|p| gap(&old_stay, p)));
    let stay = stretched(&stay, long(&old_stay));
    let shift = end(&stay) - end(&old_stay);
    let outline = if down_elbow {
        close(&[&new_elbow, &pulled(&low, shift), &backwards(&stay), &high])
    } else {
        close(&[&stay, &pulled_at_start(&low, shift), &backwards(&new_elbow), &high])
    };
    if crosses_itself(&outline) {
        return Err(NO_ROOM.into());
    }
    Ok(Bent { outline, elbow: new_elbow, moves: made.parts })
}

/// A part with what of the sleeve lies on it.
fn put(w: &Work<'_>, arm: &Arm, name: &str, b: &Bent, marks: &[Point]) -> Res<Part> {
    let given = w.input.pieces.get(arm.number()).ok_or(NO_ROOM)?;
    let ways: Vec<Affine> = b.moves.iter().map(|m| m.1.inverse()).collect();
    let mut part = Part::new(name, b.outline.clone());
    let old = &given.piece.outline;
    part.from = Some((arm.number(), origins(&part.outline, old, &|p| ways.iter().map(|m| *m * p).collect())));
    let lines = given.piece.inner.iter().enumerate().map(|(from, l)| Inner { line: l.clone(), from, divided: false }).collect();
    let on_it = inner_on(lines, &b.moves);
    part.lines = on_it.iter().flat_map(|i| on_cloth(&i.line, &b.outline)).map(|line| Drawn { line, name: "Hilfslinie", look: Look::Plain }).collect();
    let own = [arm.top, arm.notches[0], arm.notches[1]];
    let moved = own.iter().flat_map(|p| {
        let on = b.moves.iter().find(|(l, _)| l.nearest(*p).is_some_and(|n| n.distance < 0.01));
        on.map(|(_, m)| *m * *p)
    });
    part.notches = moved.chain(marks.iter().copied()).filter(|p| part.outline.nearest(*p).is_some_and(|n| n.distance < 0.01)).collect();
    Ok(hanging(part, -arm.up(), 2))
}

/// The same for a part that did not move.
fn still(outline: Line) -> Bent {
    Bent { elbow: outline.clone(), moves: vec![(outline.clone(), Affine::IDENTITY)], outline }
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let mut out = Outcome::default();
    let arm = whole(w, 0, &mut out)?;
    if arm.dart().is_some() {
        return Err("The sleeve has a dart at the elbow: close it first".into());
    }
    let (cap, back, hem) = (&arm.now.cap, &arm.now.back, &arm.now.hem);
    // Down from the underarm, too.
    let front = backwards(&arm.now.front);
    let from = along(cap, arm.notches[1]).ok_or(NO_ROOM)? - w.get("above");
    let foot = 0.01 * w.get("behind") * long(hem);
    let (a, b) = (on(cap, from)?, on(hem, foot)?);
    let seam = bowed(a, b, arm.to_back() * -w.get("bow"));
    let whole = long(&seam);
    let across = w.on("across");
    let (high, low) = if across { (w.get("upperDown"), w.get("lowerBack")) } else { (15.0_f64.min(0.3 * whole), 10.0_f64.min(0.2 * whole)) };
    let low_front = if across { w.get("lowerFront") } else { 15.0_f64.min(0.3 * long(&front)) };
    let (span, span_front) = (whole - high - low, long(&front) - high - low_front);
    if span < 6.0 || span_front < 4.0 {
        return Err("The cross seams come too near to each other at the elbow".into());
    }
    let more = w.get("more");
    let places = AT.map(|t| high + t * span);

    // The upper sleeve.
    let (cap_front, hem_front) = (piece_of(cap, 0.0, from)?, piece_of(hem, foot, long(hem))?);
    let wedge = |t: f64| Ok::<_, String>((on(&front, high + t * span_front)?, on(&seam, high + t * span)?));
    let wedges = [wedge(AT[0])?, wedge(AT[1])?];
    let up = arm.up();
    let mut uppers = vec![];
    let bent = if across {
        let (p, q, r, s) = (on(&front, high)?, on(&seam, high)?, on(&front, long(&front) - low_front)?, on(&seam, whole - low)?);
        let (above, below) = (bowed(p, q, up * 1.5), bowed(r, s, up * -0.7));
        let top = close(&[&cap_front, &piece_of(&seam, 0.0, high)?, &backwards(&above), &piece_of(&front, high, 0.0)?]);
        let middle = close(&[&above, &piece_of(&seam, high, whole - low)?, &backwards(&below), &piece_of(&front, long(&front) - low_front, high)?]);
        let bottom = close(&[&below, &piece_of(&seam, whole - low, whole)?, &hem_front, &piece_of(&front, long(&front), long(&front) - low_front)?]);
        out.say("Upper cross seam", long(&above), Unit::Cm);
        out.say("Lower cross seam", long(&below), Unit::Cm);
        uppers = vec![("Oberärmel oben", still(top)), ("Oberärmel unten", still(bottom))];
        opened(&middle, wedges, more, [q, s], [p, r])?
    } else {
        opened(&close(&[&cap_front, &seam, &hem_front, &arm.now.front]), wedges, more, [a, b], [start(&front), end(&front)])?
    };
    let sewn = long(&bent.elbow) + if across { high + low } else { 0.0 };

    // The under sleeve, opened so far that its seam is as long.
    let under = close(&[&piece_of(cap, from, long(cap))?, back, &piece_of(hem, 0.0, foot)?, &backwards(&seam)]);
    let to = arm.to_back();
    let line = |cm: f64| {
        let q = on(&seam, cm)?;
        let p = hit(back, q, to).and_then(|c| at(back, c));
        p.map(|p| (p, q)).ok_or_else(|| "The seam at the elbow runs beside the under sleeve: set it nearer to the back notch".to_owned())
    };
    let lines = [line(places[0])?, line(places[1])?];
    let stays = [start(back), end(back)];
    let mut wide = more;
    let mut below = opened(&under, lines, wide, [a, b], stays)?;
    for _ in 0..8 {
        wide += 0.5 * (sewn - long(&below.elbow));
        below = opened(&under, lines, wide, [a, b], stays)?;
    }

    // Both seams are marked in the middle of each wedge, and at the cross seams.
    let marks: Vec<f64> =
        AT.iter().zip([0.5, 1.5]).map(|(t, k)| high + t * span + k * more).chain(if across { vec![high, sewn - low] } else { vec![] }).collect();
    let on_under: Vec<Point> = marks.iter().filter_map(|cm| at(&below.elbow, *cm)).collect();
    let shift = if across { high } else { 0.0 };
    let on_upper: Vec<Point> = marks.iter().take(2).filter_map(|cm| at(&bent.elbow, cm - shift)).collect();
    let name = if across { "Oberärmel Mitte" } else { "Oberärmel" };
    let mut parts = vec![put(w, &arm, name, &bent, &on_upper)?];
    for (i, (name, b)) in uppers.iter().enumerate() {
        let part = put(w, &arm, name, b, &[])?;
        if i == 0 { parts.insert(0, part) } else { parts.push(part) }
    }
    parts.push(put(w, &arm, "Unterärmel", &below, &on_under)?);
    out.parts = parts;
    out.say("Seam at the elbow, before", whole, Unit::Cm);
    out.say("Seam at the elbow, upper sleeve", sewn, Unit::Cm);
    out.say("Seam at the elbow, under sleeve", long(&below.elbow), Unit::Cm);
    out.say("Sleeve seam, front edge", long(&front), Unit::Cm);
    out.say("Sleeve seam, back edge", long(back), Unit::Cm);
    out.notes.push("Lay the parts at the elbow seam mark on mark; the sleeve seam under the arm stays as long as it was");
    Ok(out)
}
