//! Closures along an edge: the hidden button placket, the fly of trousers, and a zip in any seam.

use kurbo::{Point, Vec2};

use super::draw::{FOLD, HOLE, MOVE, Res, button, cut, drawn, fold, frame, kind, other, other_piece, rect, stitch};
use super::edge::{Bit, Edge, End, around, bit, reversed, walk, way};
use crate::book::{Ask, Field, Given, Kind, Look, Outcome, Part, Pick, Taken, Unit, Work};
use crate::measure::{length, seams};
use crate::placket::{Measures, placket};
use crate::shape::{Line, Node, SAME};

const CHAPTER: &str = "Hidden Buttons and Zips";

pub fn kinds() -> Vec<Kind> {
    vec![
        kind(
            ("hiddenPlacket", "Hidden Button Placket"),
            CHAPTER,
            "The front edge is folded in layers, so that the buttonholes lie out of sight.",
            vec![Ask::one(Pick::Seam, "Centre of the front")],
            vec![
                Field::choice(
                    "way",
                    "Number of Layers",
                    &[
                        ("four", "Four, the Inner Ones Narrower"),
                        ("three", "Three, All a Little Wider"),
                        ("two", "Two, Turned In Twice, Holes in Sight"),
                    ],
                ),
                Field::cm("width", "Width of the Placket", 3.0, 1.5, 10.0),
                Field::cm("less", "Narrower or Wider by", 0.3, 0.0, 1.0),
                Field::count("buttons", "Buttons", 5.0, 0.0, 20.0),
                Field::cm("first", "First Button below the Neck", 8.0, 0.5, 40.0),
                Field::cm("spacing", "Distance from Button to Button", 8.0, 1.0, 30.0),
                Field::cm("hole", "Length of a Buttonhole", 1.5, 0.5, 6.0),
                Field::cm("stop", "Stitching Ends above the Hem by", 0.0, 0.0, 60.0),
                Field::tick("apart", "Placket as a Piece of Its Own", false),
                other(),
            ],
        ),
        kind(
            ("fly", "Trouser Fly with Zip"),
            CHAPTER,
            "Facing, underlap and the curved stitching at the centre front of trousers or a skirt.",
            vec![Ask::one(Pick::Seam, "Crotch seam of the front")],
            vec![
                Field::choice("facing", "Facing", &[("own", "A Piece of Its Own"), ("on", "Cut in One with the Front")]),
                Field::cm("zip", "Length of the Zip", 18.0, 5.0, 40.0),
                Field::cm("width", "Stitching beside the Centre Front", 3.8, 1.5, 8.0),
                Field::cm("wider", "Facing Wider than the Stitching by", 0.6, 0.0, 3.0),
                Field::choice("shape", "Underlap", &[("straight", "Straight, Doubled"), ("curved", "Curved, with a Button")]),
                Field::cm("under", "Width of the Underlap", 4.5, 2.0, 10.0),
                Field::cm("longer", "Underlap Longer than the Zip by", 2.0, 0.0, 8.0),
                other(),
            ],
        ),
        kind(
            ("zip", "Zip in a Seam"),
            CHAPTER,
            "Room for a zip in a seam: an allowance cut on, the stitching, a facing and an underlap.",
            vec![Ask::one(Pick::Seam, "Seam with the zip"), Ask::maybe(Pick::Seam, "The same seam on the other piece")],
            vec![
                Field::cm("zip", "Length of the Zip", 20.0, 5.0, 120.0),
                Field::cm("begin", "Begins below the End of the Seam by", 0.0, 0.0, 60.0),
                Field::cm("add", "Allowance Cut On", 2.0, 0.0, 6.0),
                Field::cm("stitch", "Stitching beside the Seam", 1.0, 0.0, 4.0),
                Field::tick("under", "Underlap", true),
                Field::cm("underWidth", "Width of the Underlap", 3.0, 1.0, 10.0).with("under", 1),
                Field::tick("facing", "Facing", false),
                Field::cm("facingWidth", "Width of the Facing", 4.0, 1.0, 15.0).with("facing", 1),
                Field::cm("longer", "Facing and Underlap Longer by", 2.0, 0.0, 10.0),
                other(),
            ],
        ),
    ]
}

pub fn hidden(w: &Work<'_>) -> Res<Outcome> {
    let (t, given) = w.taken(0).ok_or(MOVE)?;
    let first = Edge::clicked((t, given), End::Upper, w.on("other"))?;
    first.straight()?;
    let (wide, less) = (w.get("width"), w.get("less"));
    let set = Measures { overlap: 0.5 * wide, facing: 0.0, buttons: 0, ..Measures::default() };
    let on = placket(&given.piece, t.seam, &set).map_err(|e| e.to_string())?;
    // The same edge half the placket farther out.
    let (down, out) = (first.chord(), first.out(first.chord()));
    let (a, b) = (first.a + out * (0.5 * wide), first.b + out * (0.5 * wide));
    let near = |p: Point, q: Point| p.distance(q) < 1e-6;
    let all = seams(&on.outline);
    let (edge, forth) = all
        .iter()
        .find_map(|s| if near(s.start, a) && near(s.end, b) { Some((s, true)) } else { (near(s.start, b) && near(s.end, a)).then_some((s, false)) })
        .ok_or(MOVE)?;
    let mut e = Edge::of(&on.outline, edge, forth)?;
    e.from = e.from.iter().map(|i| i.and_then(|i| on.segments.get(i).copied().flatten())).collect();
    let widths = match w.count("way") {
        0 => vec![wide, wide - less, wide - less, wide],
        1 => vec![wide + less; 3],
        _ => vec![wide, wide - less],
    };
    let before = first.length;
    let made = e.layers(&widths)?;
    let mut lines: Vec<_> = made.folds.into_iter().map(|l| drawn(l, FOLD, Look::Fold)).collect();
    lines.push(drawn(on.centre, "Vordere Mitte", Look::Plain));
    let inner = first.beyond(false, down, 0.5 * wide)?;
    let low = first.beyond(true, down, 0.5 * wide)?;
    let end = |b: &Bit| b.0.nodes.last().map(|n| n.p).ok_or(MOVE);
    let (top, foot) = (end(&inner)?, end(&low)?);
    let stop = w.get("stop");
    lines.push(stitch(if stop > SAME { rounded_off(top, b - down * stop, down, out * wide)? } else { Line::polyline([top, foot]) }));
    // The holes are in the second layer, on the centre front once it is folded; turned in twice they go through all.
    let onto = made.cut.get(1).copied().filter(|_| w.count("way") != 2).unwrap_or_default();
    let last = w.get("first") + w.get("spacing") * (w.count("buttons").max(1) - 1) as f64;
    if w.count("buttons") > 0 && last > before - 1.0 {
        return Err("There is no room for these buttons".into());
    }
    for k in 0..w.count("buttons") {
        let p = first.a + down * (w.get("first") + w.get("spacing") * k as f64);
        let v = down * (0.5 * w.get("hole"));
        lines.push(drawn(Line::polyline([onto * (p - v), onto * (p + v)]), HOLE, Look::Plain));
        lines.extend(button(p, down));
    }
    let mut made = Outcome::default();
    if w.on("apart") {
        e.point(top)?;
        e.point(foot)?;
        let seam = Line::polyline([top, foot]);
        let (outline, from) = around(vec![e.run(top, foot)?, reversed(bit(seam.clone(), None))]);
        let mut p = Part::new("Verdeckte Knopfleiste", outline);
        (p.from, p.lines) = (Some((t.piece, from)), lines);
        made.parts.push(cut(p, 1, down));
        let mut front = first.clone();
        front.point(top)?;
        front.point(foot)?;
        front.replace(bit(seam, front.sides()[1]))?;
        made.changes.push(super::fronts::changed(w, t, &front)?);
        made.say("Seam of the placket", top.distance(foot), Unit::Cm);
    } else {
        let mut change = e.change(t.piece);
        change.lines = lines;
        made.changes.push(change);
    }
    made.say("Cloth added at the front edge", 0.5 * wide + widths.iter().sum::<f64>(), Unit::Cm);
    made.say("Edge of the front, before", before, Unit::Cm);
    made.say("Edge of the front, after", length(&Line::polyline([a, b])), Unit::Cm);
    if w.count("way") == 2 {
        made.notes.push("Both fronts are turned in like this");
    } else {
        made.notes.push("This is the side with the buttonholes. The other front gets a plain button stand");
    }
    Ok(made)
}

/// From `top` straight along `down`, and in a quarter circle out to `edge`, which is `out` beside it.
fn rounded_off(top: Point, edge: Point, down: Vec2, out: Vec2) -> Res<Line> {
    const REACH: f64 = 0.55;
    let turn = edge - out - down * out.hypot();
    if (turn - top).dot(down) < 0.5 {
        return Err("There is no room for this stitching".into());
    }
    let nodes = vec![Node::new(top, top, top), Node::new(turn, turn, turn + down * (REACH * out.hypot())), Node::new(edge, edge - out * REACH, edge)];
    Ok(Line { nodes, closed: false })
}

/// The curved edge of a fly: from the waist `wide` beside the seam down, and round to the seam `long` below
/// the waist. Also the waist from the seam to where it begins.
fn curved(e: &Edge, down: Vec2, wide: f64, long: f64) -> Res<(Bit, Line)> {
    let inward = -e.out(down);
    let end = e.at(long).0;
    let short = "The facing is too wide for a zip this short";
    let line = kurbo::Line::new(e.a + inward * wide - down * 1e3, e.a + inward * wide + down * 1e3);
    let whole = e.beyond(false, e.chord(), wide + 0.5).map_err(|_| "The waist is too short for this")?;
    // Where the waist is this far beside the zip.
    let hits = whole.0.iter_segments().flat_map(|c| crate::meet::hits(&c, line)).map(|h| line.p0.lerp(line.p1, h.on_line));
    let start = hits.min_by(|p, q| p.distance(e.a).total_cmp(&q.distance(e.a))).ok_or("The waist is too short for this")?;
    let round = (1.3 * wide).min(0.5 * long);
    let low = e.a + inward * wide + down * (long - round);
    if (low - start).dot(down) < 0.5 {
        return Err(short.into());
    }
    let bow = Line {
        nodes: vec![
            Node::new(start, start, start),
            Node::new(low, low, low + down * (0.6 * round)),
            Node::new(end, end + inward * (0.55 * wide), end),
        ],
        closed: false,
    };
    let on = whole.0.nearest(start).ok_or(MOVE)?;
    let before: f64 = (0..on.seg).map(|i| crate::measure::segment_length(&whole.0, i)).sum();
    let waist = crate::made::curve::part(&whole.0, 0.0, before + whole.0.into_segment(&on));
    Ok((bit(waist, whole.1.first().copied().flatten()), bow))
}

pub fn fly(w: &Work<'_>) -> Res<Outcome> {
    let (t, given) = w.taken(0).ok_or(MOVE)?;
    // The waist is at the straighter end of the seam.
    let up = Edge::clicked((t, given), End::Upper, false)?;
    let down_side = Edge::clicked((t, given), End::Upper, true)?;
    let bend = |e: &Edge| {
        let half = e.stretch(0.0, 0.5 * e.length)?;
        let chord = Line::polyline([half.nodes.first().map_or(e.a, |n| n.p), half.nodes.last().map_or(e.b, |n| n.p)]);
        Ok::<f64, String>(
            (1..8).map(|k| chord.nearest(walk(&half, length(&half) * f64::from(k) / 8.0).0).map_or(0.0, |n| n.distance)).fold(0.0, f64::max),
        )
    };
    let turned = bend(&up)? > bend(&down_side)? + 0.05;
    let mut e = if turned == w.on("other") { up } else { down_side };
    let (zip, wide, wider) = (w.get("zip"), w.get("width"), w.get("wider"));
    if zip + w.get("longer").max(wider) > e.length - 0.5 {
        return Err("The zip is longer than this seam".into());
    }
    let own = e.sides()[1];
    let down = (e.at(0.6 * zip).0 - e.a).normalize();
    let mut out = Outcome::default();
    let (_, bow) = curved(&e, down, wide, zip)?;
    let stop = e.at(zip).0;
    let long = zip + wider;
    let (waist, edge) = curved(&e, down, wide + wider, long)?;
    let front = e.stretch(0.0, long)?;
    // The underlap, where it lies behind the front.
    let under = w.get("under");
    let under_long = zip + w.get("longer");
    let part = if w.count("shape") == 0 {
        let mut p = Part::new("Schlitzuntertritt", rect(2.0 * under, under_long));
        p.lines.push(fold(Point::new(under, 0.0), Point::new(under, under_long)));
        p.notches = vec![Point::new(0.0, zip), Point::new(2.0 * under, zip)];
        cut(p, 1, Vec2::new(0.0, 1.0)).turned(frame(e.a, -e.out(down), down))
    } else {
        let (waist, edge) = curved(&e, down, under, under_long)?;
        let (outline, from) = around(vec![bit(e.stretch(0.0, under_long)?, own), reversed(bit(edge, None)), reversed(waist)]);
        let mut p = Part::new("Schlitzuntertritt", outline);
        p.from = Some((t.piece, from));
        p.lines.extend(button(e.a - e.out(down) * (under - 1.3) + down * 2.0, down));
        p.notches = vec![stop];
        cut(p, 2, down)
    };
    let mut change;
    if w.count("facing") == 0 {
        let (outline, from) = around(vec![bit(front.clone(), own), reversed(bit(edge, None)), reversed(waist)]);
        let mut p = Part::new("Schlitzbeleg", outline);
        p.from = Some((t.piece, from));
        p.notches = vec![stop];
        out.parts.push(cut(p, 1, down));
        change = crate::book::Change { piece: t.piece, ..Default::default() };
    } else {
        if !Edge::is_straight(&front) {
            return Err("The centre front is curved here. Take a facing of its own".into());
        }
        let end = e.at(long).0;
        let mirror = kurbo::Affine::reflect(e.a, end - e.a);
        e.point(end)?;
        e.replace(way(vec![(waist.0.turned(mirror), waist.1.clone()), bit(edge.turned(mirror), None)]))?;
        change = e.change(t.piece);
        change.lines.push(fold(e.a, end));
    }
    change.lines.push(stitch(bow));
    change.notches.push(stop);
    out.changes.push(change);
    out.parts.push(part);
    out.say("Opening for the zip", zip, Unit::Cm);
    out.say("Facing at the centre front", length(&front), Unit::Cm);
    out.say("Underlap at the centre front", under_long, Unit::Cm);
    out.notes.push("The facing belongs to one front, the underlap to the other one");
    Ok(out)
}

pub fn zip(w: &Work<'_>) -> Res<Outcome> {
    let (t, given) = w.taken(0).ok_or(MOVE)?;
    let mut out = Outcome::default();
    side(w, (t, given), true, &mut out)?;
    if let Some((s, given)) = w.taken(1) {
        other_piece(t, s)?;
        side(w, (s, given), false, &mut out)?;
    }
    if w.on("under") {
        let (wide, long) = (w.get("underWidth"), w.get("zip") + w.get("longer"));
        let mut p = Part::new("Untertritt Reißverschluss", rect(2.0 * wide, long));
        p.lines.push(fold(Point::new(wide, 0.0), Point::new(wide, long)));
        p.notches = vec![Point::new(0.0, w.get("zip")), Point::new(2.0 * wide, w.get("zip"))];
        out.parts.push(cut(p, 1, Vec2::new(0.0, 1.0)));
        out.say("Length of the underlap", long, Unit::Cm);
    }
    out.say("Opening for the zip", w.get("zip"), Unit::Cm);
    Ok(out)
}

/// One of the two pieces at the zip.
fn side(w: &Work<'_>, (t, given): (&Taken, &Given), first: bool, out: &mut Outcome) -> Res<()> {
    let mut e = Edge::clicked((t, given), End::Upper, w.on("other"))?;
    let (begin, add, beside) = (w.get("begin"), w.get("add"), w.get("stitch"));
    let end = begin + w.get("zip");
    if end > e.length - 0.5 {
        return Err("The zip is longer than this seam".into());
    }
    out.say(if first { "Seam with the zip" } else { "Seam on the other piece" }, e.length, Unit::Cm);
    let [top, own, _] = e.sides();
    let (start, stop) = (e.at(begin).0, e.at(end).0);
    let seam = e.stretch(begin, end)?;
    let facing = w.on("facing").then(|| {
        let last = end + w.get("longer");
        if last > e.length - 0.1 {
            return Err::<Part, String>("The facing is longer than this seam".into());
        }
        let inner = e.inset(begin, last, w.get("facingWidth"))?;
        let (from, to) = (inner.nodes.first().ok_or(MOVE)?.p, inner.nodes.last().ok_or(MOVE)?.p);
        let mut whole = e.clone();
        let above = if begin < SAME {
            whole.point(from)?;
            whole.run(from, e.a)?
        } else {
            bit(Line::polyline([from, start]), None)
        };
        let low = e.at(last).0;
        let bits = vec![above, bit(e.stretch(begin, last)?, own), bit(Line::polyline([low, to]), None), reversed(bit(inner, None))];
        let (outline, from) = around(bits);
        let mut p = Part::new("Beleg Reißverschluss", outline);
        p.from = Some((t.piece, from));
        p.notches = vec![stop];
        Ok(cut(p, 1, e.chord()))
    });
    if let Some(p) = facing {
        out.parts.push(p?);
    }
    let mut lines = vec![];
    if beside > SAME {
        let line = e.beside(&seam, -beside)?;
        let last = line.nodes.last().ok_or(MOVE)?.p;
        lines.push(stitch(crate::made::curve::chain(&[line, Line::polyline([last, stop])])));
    }
    let mut change = if add > SAME {
        let edge = e.outset(begin, end, add)?;
        let (from, to) = (edge.nodes.first().ok_or(MOVE)?.p, edge.nodes.last().ok_or(MOVE)?.p);
        e.point(start)?;
        e.point(stop)?;
        let above = bit(Line::polyline([start, from]), if begin < SAME { top } else { None });
        e.replace(way(vec![above, bit(edge, own), bit(Line::polyline([to, stop]), None)]))?;
        lines.push(drawn(seam, FOLD, Look::Fold));
        e.change(t.piece)
    } else {
        crate::book::Change { piece: t.piece, ..Default::default() }
    };
    change.lines = lines;
    change.notches.push(stop);
    if begin > SAME {
        change.notches.push(start);
    }
    out.changes.push(change);
    Ok(())
}
