//! Pockets that stand away from the piece: with a gusset, or with pleats, and their flaps.

use kurbo::{Affine, Point, Vec2};

use super::draw::{FOLD, MOVE, Res, STITCH, button, cut, drawn, fold, hole, kind, on_piece, other_piece, rect, rounded, same_piece};
use super::edge::{Edge, End, mirrored};
use crate::book::darts::shared::on_cloth;
use crate::book::{Ask, Change, Drawn, Field, Kind, Look, Outcome, Part, Pick, Unit, Work};
use crate::lay_on::{Ends, lay_seam};
use crate::measure::segment_length;
use crate::pleats::{self, Hand, Mark, Pleat, lay};
use crate::pocket::STANDS_OUT;
use crate::shape::{Line, Node, Piece, SAME};

const CHAPTER: &str = "Pockets with Room";
/// From the upper edge of the pocket up to the seam of its flap (cm).
const ABOVE: f64 = 1.5;
/// From the lower edge of the flap to the middle of its buttonholes (cm).
const UP: f64 = 2.0;

const FLAP: &[(&str, &str)] = &[("cut", "Corners Cut Off"), ("point", "Pointed"), ("square", "Straight"), ("round", "Rounded Corners")];
const LAID: &str = "The seam of the other piece does not fit here";

pub fn kinds() -> Vec<Kind> {
    let place = || {
        vec![
            Ask::one(Pick::Place, "Middle of the upper edge of the pocket"),
            Ask::maybe(Pick::Seam, "Side seam, if the pocket lies across it"),
            Ask::maybe(Pick::Seam, "The same seam on the other piece"),
        ]
    };
    vec![
        kind(
            ("cargo", "Cargo Pocket"),
            CHAPTER,
            "A patch pocket with a gusset, so that it stands away from the piece, and with a flap.",
            place(),
            vec![
                Field::cm("width", "Width", 20.0, 5.0, 50.0),
                Field::cm("depth", "Depth", 21.0, 5.0, 60.0),
                Field::choice(
                    "sides",
                    "Gusset",
                    &[
                        ("strip", "A Strip of Its Own"),
                        ("folded", "A Strip Folded in the Middle"),
                        ("on", "Cut in One with the Pocket"),
                        ("only", "Only at the Sides, Folded in the Middle"),
                    ],
                ),
                Field::cm("gusset", "Width of the Gusset", 3.0, 0.5, 12.0),
                Field::cm("pleat", "Cloth in a Box Pleat in the Middle", 0.0, 0.0, 20.0),
                Field::cm("hem", "Hem at the Upper Edge", 2.5, 0.0, 8.0),
                Field::number("tilt", "Turned by", Unit::Degrees, 0.0, -90.0, 90.0),
                Field::tick("flap", "Flap", true),
                Field::choice("shape", "Shape of the Flap", FLAP).with("flap", 1),
                Field::cm("flapDepth", "Depth of the Flap", 7.0, 2.0, 25.0).with("flap", 1),
                Field::cm("flapWider", "Flap Wider than the Pocket by", 0.6, 0.0, 5.0).with("flap", 1),
                Field::count("buttons", "Buttons", 2.0, 0.0, 6.0).with("flap", 1),
                Field::cm("narrower", "Narrower at the Bottom by", 2.5, 0.0, 20.0).with("sides", 3),
                Field::cm("round", "Corners of the Flap Rounded by", 1.0, 0.1, 8.0).with("shape", 3),
            ],
        ),
        kind(
            ("pleatPocket", "Pleated Patch Pocket"),
            CHAPTER,
            "A patch pocket with one or two pleats that give it room, with or without a flap.",
            place(),
            vec![
                Field::cm("width", "Width", 11.5, 5.0, 50.0),
                Field::cm("depth", "Depth at the Sides", 12.5, 5.0, 60.0),
                Field::cm("point", "Point at the Lower Edge", 2.5, 0.0, 10.0),
                Field::choice("pleats", "Pleats", &[("one", "One in the Middle"), ("two", "Two")]),
                Field::choice(
                    "fold",
                    "How They Are Laid",
                    &[("box", "Box Pleat, on Top"), ("inverted", "Inverted Pleat, Underneath"), ("outward", "Laid to the Outside")],
                ),
                Field::cm("pleat", "Cloth in Each Pleat", 5.0, 0.4, 20.0),
                Field::cm("hem", "Hem at the Upper Edge", 2.0, 0.0, 8.0),
                Field::number("tilt", "Turned by", Unit::Degrees, 0.0, -90.0, 90.0),
                Field::tick("flap", "Flap", true),
                Field::choice("shape", "Shape of the Flap", FLAP).with("flap", 1),
                Field::cm("flapDepth", "Depth of the Flap", 5.0, 2.0, 25.0).with("flap", 1),
                Field::cm("flapWider", "Flap Wider than the Pocket by", 0.3, 0.0, 5.0).with("flap", 1),
                Field::count("buttons", "Buttons", 1.0, 0.0, 6.0).with("flap", 1),
                Field::cm("round", "Corners of the Flap Rounded by", 1.0, 0.1, 8.0).with("shape", 3),
                Field::cm("between", "Between the Pleats, 0 for a Third of the Width", 0.0, 0.0, 40.0).with("pleats", 1),
                Field::cm("left", "Fold at the Left Side", 0.0, 0.0, 10.0),
                Field::cm("right", "Fold at the Right Side", 0.0, 0.0, 10.0),
            ],
        ),
    ]
}

/// `outline` with pleats at these x, from its top to its bottom, and its fold lines. The left edge is at 0 again.
fn pleated(outline: Line, at: &[f64], (kind, each): (pleats::Kind, f64), (top, low): (f64, f64)) -> Res<(Line, Vec<crate::book::Drawn>)> {
    if at.is_empty() || each < SAME {
        return Ok((outline, vec![]));
    }
    let set: Vec<Pleat> = at.iter().map(|x| Pleat::new(Point::new(*x, top), Point::new(*x, low), kind, [each; 2])).collect();
    let made = lay(&Piece { outline, inner: vec![] }, &set, None, 0.05).map_err(|e| e.to_string())?;
    let left = made.outline.nodes.iter().map(|n| n.p.x).fold(f64::INFINITY, f64::min);
    let by = Affine::translate((-left, 0.0));
    let lines = made.pleats.iter().flat_map(|p| &p.marks).map(|(mark, l)| {
        let l = l.turned(by);
        if *mark == Mark::Fold { drawn(l, FOLD, Look::Fold) } else { drawn(l, "Faltenlinie", Look::Plain) }
    });
    Ok((made.outline.turned(by), lines.collect()))
}

/// The flap, its upper edge from the origin to the right.
fn flap(w: &Work<'_>, wide: f64) -> Res<(Line, Vec<Point>)> {
    let deep = w.get("flapDepth");
    let cut = (0.3 * deep).min(0.25 * wide);
    let low: Vec<(f64, f64)> = match w.count("shape") {
        0 => vec![(wide, deep - cut), (wide - cut, deep), (cut, deep), (0.0, deep - cut)],
        1 => vec![(wide, deep - cut), (0.5 * wide, deep), (0.0, deep - cut)],
        _ => vec![(wide, deep), (0.0, deep)],
    };
    let outline = Line::polygon([(0.0, 0.0), (wide, 0.0)].into_iter().chain(low));
    let outline = if w.count("shape") == 3 {
        let n = outline.segments();
        rounded((outline, vec![None; n]), &[Point::new(wide, deep), Point::new(0.0, deep)], w.get("round"))?.0
    } else {
        outline
    };
    let count = w.count("buttons");
    let up = if count > 1 && w.count("shape") == 1 { UP + cut } else { UP };
    if count > 0 && up + 0.5 > deep {
        return Err("The flap is too short for buttonholes".into());
    }
    let side = (0.15 * wide).max(cut);
    let at = |k: usize| if count < 2 { 0.5 * wide } else { side + (wide - 2.0 * side) * k as f64 / (count - 1) as f64 };
    Ok((outline, (0..count).map(|k| Point::new(at(k), deep - up)).collect()))
}

/// Where the pocket and its flap lie on the piece, and the parts for them. `body` is the pocket with its hem
/// folded, `parts` lie from the pocket's upper left corner. The first one has `extra` cloth in its pleats.
fn put(w: &Work<'_>, (body, extra): (Line, f64), mut parts: Vec<Part>, out: &mut Outcome) -> Res<()> {
    let (t, _) = w.taken(0).ok_or(MOVE)?;
    let wide = w.get("width");
    let on = Affine::translate(t.at.to_vec2()) * Affine::rotate(w.get("tilt").to_radians()) * Affine::translate((-0.5 * wide, 0.0));
    let mut marks = vec![drawn(body, "Ansatzlinie", Look::Plain)];
    if w.on("flap") {
        let (all, more) = (wide + w.get("flapWider"), 0.5 * w.get("flapWider"));
        let (outline, holes) = flap(w, all)?;
        let up = Affine::translate((-more, -ABOVE));
        marks.push(drawn(Line::polyline([(-more, -ABOVE), (all - more, -ABOVE)]), "Ansatzlinie", Look::Plain));
        let mut p = Part::new("Klappe", outline);
        p.lines = holes.iter().map(|q| hole(*q, Vec2::new(0.0, 1.0), 1.8)).collect();
        // The buttons are sewn to the pocket, under the holes.
        let shift = |x: f64| {
            extra
                * if x > 0.5 * all + SAME {
                    1.0
                } else if x < 0.5 * all - SAME {
                    0.0
                } else {
                    0.5
                }
        };
        let sewn: Vec<_> = holes.iter().map(|q| up * *q + Vec2::new(shift(q.x), 0.0)).flat_map(|q| button(q, Vec2::new(0.0, 1.0))).collect();
        if let Some(pocket) = parts.first_mut() {
            pocket.lines.extend(sewn);
        }
        parts.push(cut(p, 2, Vec2::new(0.0, 1.0)).turned(up));
        out.say("Width of the flap", all, Unit::Cm);
    }
    out.parts = parts.into_iter().map(|p| p.turned(on)).collect();
    across(w, marks.into_iter().map(|d| drawn(d.line.turned(on), d.name, d.look)).collect(), out)
}

/// The `lines` of a pocket on the piece that was clicked first; with a seam clicked on it and on another piece
/// they go on over that seam.
pub(in crate::book) fn across(w: &Work<'_>, lines: Vec<Drawn>, out: &mut Outcome) -> Res<()> {
    let (t, given) = w.taken(0).ok_or(MOVE)?;
    let mut change = Change { piece: t.piece, lines, ..Change::default() };
    if let (Some(a), Some(b)) = (w.taken(1), w.taken(2)) {
        same_piece(t, a.0)?;
        other_piece(t, b.0)?;
        // The pocket is drawn once across both pieces, laid together at the seam, and each keeps its part.
        let (one, two) = (Edge::clicked(a, End::Upper, false)?, Edge::clicked(b, End::Upper, false)?);
        let (long, other) = (one.length, two.length);
        // Only beside the pocket: the seams may bend away from each other elsewhere.
        let beside = |p: Point| {
            let n = one.seam.nearest(p)?;
            let before: f64 = (0..n.seg).map(|i| segment_length(&one.seam, i)).sum();
            Some(before + one.seam.into_segment(&n))
        };
        let all: Vec<f64> = change.lines.iter().flat_map(|d| &d.line.nodes).filter_map(|n| beside(n.p)).collect();
        let from = all.iter().copied().fold(f64::INFINITY, f64::min);
        let to = all.iter().copied().fold(0.0, f64::max).min(other);
        if to - from < 1.0 {
            return Err(LAID.into());
        }
        let ends = |e: &Edge| Ends { start: e.at(from).0, end: e.at(to).0 };
        let (one, two) = (ends(&one), ends(&two));
        let laid = lay_seam(&given.piece, one, &b.1.piece, two, 0.0).map_err(|_| LAID)?;
        let next = b.1.piece.outline.turned(laid.by);
        if !change
            .lines
            .iter()
            .flat_map(|d| &d.line.nodes)
            .all(|n| on_piece(&given.piece.outline, &Line::polyline([n.p])) || on_piece(&next, &Line::polyline([n.p])))
        {
            out.notes.push(STANDS_OUT);
        }
        let back = laid.by.inverse();
        let part = |outline: &Line, by: Affine| -> Vec<Drawn> {
            let own = |d: &Drawn| on_cloth(&d.line, outline).into_iter().map(|l| drawn(l.turned(by), d.name, d.look)).collect::<Vec<_>>();
            change.lines.iter().flat_map(own).collect()
        };
        let (here, there) = (part(&given.piece.outline, Affine::IDENTITY), part(&next, back));
        if there.is_empty() {
            return Err("The pocket does not reach the other piece".into());
        }
        out.changes.push(Change { piece: b.0.piece, lines: there, ..Change::default() });
        change.lines = here;
        out.say("Side seam", long, Unit::Cm);
        out.say("Side seam of the other piece", other, Unit::Cm);
    } else if !change.lines.iter().all(|d| on_piece(&given.piece.outline, &d.line)) {
        out.notes.push(STANDS_OUT);
    }
    out.changes.push(change);
    Ok(())
}

pub fn cargo(w: &Work<'_>) -> Res<Outcome> {
    let (wide, deep, gusset, hem) = (w.get("width"), w.get("depth"), w.get("gusset"), w.get("hem"));
    let down = Vec2::new(0.0, 1.0);
    let mut out = Outcome::default();
    if w.count("sides") == 3 {
        return bellows(w);
    }
    let cut_on = w.count("sides") == 2;
    let g = if cut_on { gusset } else { 0.0 };
    let shape = if cut_on {
        // The lower corners are cut out: their edges are sewn together to make the gusset stand.
        Line::polygon([(-g, -hem), (wide + g, -hem), (wide + g, deep), (wide, deep), (wide, deep + g), (0.0, deep + g), (0.0, deep), (-g, deep)])
    } else {
        Line::polygon([(0.0, -hem), (wide, -hem), (wide, deep), (0.0, deep)])
    };
    let (outline, lines) = pleated(shape, &[0.5 * wide], (pleats::Kind::Box, w.get("pleat")), (-hem, deep + g))?;
    let left = Affine::translate((-g, 0.0));
    let all = wide + w.get("pleat");
    let mut pocket = Part::new("Blasebalgtasche", if w.get("pleat") > SAME { outline.turned(left) } else { outline });
    pocket.lines = lines.into_iter().map(|d| drawn(d.line.turned(left), d.name, d.look)).collect();
    if hem > SAME {
        pocket.lines.push(fold(Point::new(-g, 0.0), Point::new(all + g, 0.0)));
    }
    if cut_on {
        let corners = [(0.0, -hem), (0.0, deep), (all, deep), (all, -hem)];
        pocket.lines.extend(corners.windows(2).filter_map(|p| Some(drawn(Line::polyline([*p.first()?, *p.get(1)?]), FOLD, Look::Fold))));
        out.say("Edges sewn together at a lower corner", g, Unit::Cm);
    }
    let mut parts = vec![cut(pocket, 1, down)];
    if !cut_on {
        let long = 2.0 * deep + wide;
        let across = if w.count("sides") == 1 { 2.0 * gusset } else { gusset };
        let mut strip = Part::new("Blasebalgstreifen", rect(across, long + 2.0 * hem));
        for y in [hem, hem + long].into_iter().filter(|_| hem > SAME) {
            strip.lines.push(fold(Point::new(0.0, y), Point::new(across, y)));
        }
        if w.count("sides") == 1 {
            strip.lines.push(fold(Point::new(gusset, 0.0), Point::new(gusset, long + 2.0 * hem)));
        }
        strip.notches = [hem + deep, hem + deep + wide].into_iter().flat_map(|y| [Point::new(0.0, y), Point::new(across, y)]).collect();
        // Beside the pocket.
        parts.push(cut(strip, 1, down).turned(Affine::translate((all + 4.0, -hem))));
        out.say("Sides and lower edge of the pocket", 2.0 * deep + wide, Unit::Cm);
        out.say("Edge of the gusset", long, Unit::Cm);
        out.notes.push("Clip the allowance of the gusset at the notches; they lie at the lower corners");
    }
    put(w, (rect(wide, deep), w.get("pleat")), parts, &mut out)?;
    Ok(out)
}

pub fn pleat(w: &Work<'_>) -> Res<Outcome> {
    let (wide, deep, point, hem, each) = (w.get("width"), w.get("depth"), w.get("point"), w.get("hem"), w.get("pleat"));
    let tip = (point > SAME).then_some((0.5 * wide, deep + point));
    let shape = |top: f64| Line::polygon([(0.0, top), (wide, top), (wide, deep)].into_iter().chain(tip).chain([(0.0, deep)]));
    let low = |x: f64| deep + point * (1.0 - (x - 0.5 * wide).abs() / (0.5 * wide));
    let between = w.get("between");
    let at = match w.count("pleats") {
        0 => vec![0.5 * wide],
        _ if between > SAME => vec![0.5 * (wide - between), 0.5 * (wide + between)],
        _ => vec![wide / 3.0, wide * 2.0 / 3.0],
    };
    if between > wide - 1.0 && w.count("pleats") == 1 {
        return Err("The pleats lie beside the pocket. Move them closer together".into());
    }
    let fold_way = |x: f64| match w.count("fold") {
        0 => pleats::Kind::Box,
        1 => pleats::Kind::Inverted,
        // The edge that is seen belongs to the middle of the pocket.
        _ => pleats::Kind::OneWay { under: Hand::of(Point::new(x, 0.0), Point::new(x, deep), Point::new(0.5 * wide, 0.0)) },
    };
    let (mut outline, mut lines) = (shape(-hem), vec![]);
    // One after the other from the right, so that each keeps its place.
    for x in at.iter().rev() {
        let (next, new) = pleated(outline, &[*x], (fold_way(*x), each), (-hem, low(*x)))?;
        let by = Affine::translate((each, 0.0));
        lines = lines.into_iter().map(|d: crate::book::Drawn| drawn(d.line.turned(by), d.name, d.look)).chain(new).collect();
        outline = next;
    }
    let all = wide + each * at.len() as f64;
    let mut pocket = Part::new("Faltentasche", outline);
    pocket.lines = lines;
    if hem > SAME {
        pocket.lines.push(fold(Point::new(0.0, 0.0), Point::new(all, 0.0)));
    }
    pocket.lines.push(drawn(Line::polyline([(0.0, 0.3), (all, 0.3)]), STITCH, Look::Help));
    let mut out = Outcome::default();
    let (left, right) = (w.get("left"), w.get("right"));
    if left + right > SAME {
        beside(&mut pocket, (left, right), (all, -hem, deep));
        out.notes.push("The cloth beside the folds goes under the pocket, so that it stands away there");
    }
    out.say("Upper edge as it is cut", all + left + right, Unit::Cm);
    out.say("Upper edge with the pleats laid", wide, Unit::Cm);
    put(w, (shape(0.0), all - wide), vec![cut(pocket, 1, Vec2::new(0.0, 1.0))], &mut out)?;
    Ok(out)
}

/// Cloth beside the pocket that is folded under it at its left and its right edge.
fn beside(pocket: &mut Part, (left, right): (f64, f64), (all, top, low): (f64, f64, f64)) {
    for (edge, wide) in [(0.0, -left), (all, right)].into_iter().filter(|(_, wide)| wide.abs() > SAME) {
        let on = |p: Point| (p.x - edge).abs() < 10.0 * SAME;
        let nodes = &mut pocket.outline.nodes;
        let pair = |i: &usize| Some((nodes.get(*i)?.p, nodes.get((i + 1) % nodes.len())?.p)).filter(|(a, b)| on(*a) && on(*b));
        let Some((i, (a, b))) = (0..nodes.len()).find_map(|i| Some((i, pair(&i)?))) else { continue };
        let out = Vec2::new(wide, 0.0);
        nodes.splice(i + 1..i + 1, [Node::corner(a + out), Node::corner(b + out)]);
        pocket.lines.push(fold(Point::new(edge, top), Point::new(edge, low)));
    }
}

/// A pocket whose gusset is cut on at both sides, folded in the middle, and ends at the lower edge.
fn bellows(w: &Work<'_>) -> Res<Outcome> {
    let (wide, deep, gusset, hem, each) = (w.get("width"), w.get("depth"), w.get("gusset"), w.get("hem"), w.get("pleat"));
    let slant = 0.5 * w.get("narrower");
    if wide - 2.0 * slant < 3.0 || slant > 0.7 * deep {
        return Err("The pocket gets too narrow at the bottom".into());
    }
    if hem > 0.5 * deep {
        return Err("The hem is too wide for this pocket".into());
    }
    // The left side runs from the corner at the top to the one at the bottom; the hem is folded in over the pocket.
    let (top, low, turned) = (Point::ORIGIN, Point::new(slant, deep), Point::new(slant * hem / deep, -hem));
    let side = low - top;
    let level = Vec2::new(gusset * side.hypot() / deep, 0.0);
    let back = mirrored(level, side.normalize());
    // Folded under the pocket and out again: mirrored at its side, then beside that as the pocket itself.
    let gone = |p: Point| [p + back, p + back - level];
    let ([a, b], [c, d]) = (gone(top), gone(low));
    let left = [low, c, d, b, a, top, turned];
    let flip = |p: Point| Point::new(wide - p.x, p.y);
    let points: Vec<Point> = left.into_iter().chain(left.into_iter().rev().map(flip)).collect();
    let shape = Line::polyline(dedup(points));
    let shape = Line { closed: true, ..shape };
    let far = shape.nodes.iter().map(|n| n.p.x).fold(f64::INFINITY, f64::min);
    let (outline, lines) = pleated(shape, &[0.5 * wide], (pleats::Kind::Box, each), (-hem, deep))?;
    let by = Affine::translate((if each > SAME { far } else { 0.0 }, 0.0));
    let mut pocket = Part::new("Blasebalgtasche", outline.turned(by));
    pocket.lines = lines.into_iter().map(|d| drawn(d.line.turned(by), d.name, d.look)).collect();
    let all = wide + each;
    for (p, q) in [(top, low), (a, c)] {
        pocket.lines.push(fold(p, q));
        pocket.lines.push(fold(Point::new(all - p.x, p.y), Point::new(all - q.x, q.y)));
    }
    if hem > SAME {
        pocket.lines.push(fold(top, Point::new(all, 0.0)));
    }
    let mut out = Outcome::default();
    out.say("Side of the pocket", side.hypot(), Unit::Cm);
    out.say("Edge of the gusset", b.distance(d), Unit::Cm);
    out.notes.push("The gusset ends at the lower edge, where the pocket is sewn down flat");
    let body = Line::polygon([(0.0, 0.0), (wide, 0.0), (wide - slant, deep), (slant, deep)]);
    put(w, (body, each), vec![cut(pocket, 1, Vec2::new(0.0, 1.0))], &mut out)?;
    Ok(out)
}

/// The points without those that lie on the one before.
fn dedup(points: Vec<Point>) -> Vec<Point> {
    let mut all: Vec<Point> = vec![];
    for p in points {
        if all.last().is_none_or(|q| q.distance(p) > SAME) {
            all.push(p);
        }
    }
    all
}
