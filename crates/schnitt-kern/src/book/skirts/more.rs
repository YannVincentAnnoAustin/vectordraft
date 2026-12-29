//! Skirts with pockets that are cut into them, and with flounces cut from them.

use std::f64::consts::{FRAC_PI_2, PI};

use kurbo::{Affine, Point, Vec2};

use super::draw::{Made, above_hem, both, change, drawn, pleat_lines, single, told, uneven};
use super::edges::{Edges, Pleated, along_to, halves};
use super::{BACK_TOO, FRONT, HIP};
use crate::book::{Drawn, Field, Kind, Look, NO_ROOM, Outcome, Part, Unit, Work};
use crate::made::curve::{along, arc, bent, chain, closed, straight};
use crate::measure::length;
use crate::pleats::{Hand, Kind as Lay, Pleat, Taper};
use crate::shape::{Line, backwards, crosses_itself};
use crate::skirts::waist::Dart;
use crate::skirts::{self, Hem, Moves, arrives, first, last, leaves, through};
use crate::split::crossings;

const FLOUNCES: &str = "Skirts with Flounces";
const POCKETS: &str = "Pockets Cut into the Skirt";

pub(super) fn kinds() -> Vec<Kind> {
    let kind = |chapter, key, label, about, asks, fields| Kind { key, label, chapter, about, asks, fields };
    let cone = vec![
        Field::cm("fromSide", "Opening Begins Before the Side Seam", 9.0, 4.0, 18.0),
        Field::cm("up", "Opening Ends Above the Hip", 1.75, -5.0, 10.0),
        Field::cm("out", "Opening Stands Away by", 6.0, 1.0, 12.0),
        Field::cm("fold", "Pleat at the Waist, with the Dart", 4.0, 0.0, 10.0),
        Field::cm("less", "Edge Shorter Than Both Openings by", 1.0, 0.2, 4.0),
        Field::cm("bag", "Depth of the Pocket Bag", 20.0, 10.0, 30.0),
        Field::cm("raise", "Waist Higher at the Opening by", 0.5, 0.0, 1.5),
        HIP,
    ];
    let level = vec![
        Field::cm("deep", "Opening Below the Waist", 10.0, 5.0, 20.0),
        Field::cm("wide", "Length of the Opening", 13.0, 8.0, 20.0),
        Field::cm("rise", "Rises to the Side by", 0.5, -8.0, 4.0),
        Field::count("count", "Small Pleats in the Side Part", 2.0, 0.0, 4.0),
        Field::cm("fold", "Depth of Each Pleat", 2.5, 0.5, 5.0),
        Field::cm("bag", "Depth of the Pocket Bag", 17.0, 10.0, 25.0),
    ];
    let hem = vec![
        Field::cm("high", "Height of the Flounce", 15.0, 3.0, 50.0),
        Field::number("round", "Arc of Each Flounce Piece", Unit::Degrees, 90.0, 5.0, 350.0),
    ];
    let fall = vec![
        Field::cm("past", "Straight Past the Centre", 4.0, 1.0, 8.0),
        Field::cm("wide", "Width of the Flounce at Its End", 23.0, 8.0, 50.0),
        Field::cm("up", "Edge at the Centre Above the Hem", 12.0, 2.0, 50.0),
        Field::cm("side", "Shorter at the Side Seam by", 2.0, 0.0, 10.0),
        Field::count("count", "Pleats", 5.0, 1.0, 8.0),
        Field::cm("top", "Depth of Each Pleat at the Top", 4.0, 1.0, 8.0),
        Field::cm("low", "Depth of Each Pleat at the Edge", 9.0, 1.0, 25.0),
    ];
    vec![
        kind(
            POCKETS,
            "conePocket",
            "Pocket That Stands Away",
            "The side is cut wider so that the slanting pocket opening stands away; the bag is cut on in one piece.",
            vec![FRONT, BACK_TOO],
            cone,
        ),
        kind(
            POCKETS,
            "levelPocket",
            "Pocket with a Level Opening",
            "A part beside the hip is cut out for a pocket, with small pleats across it if wanted; the dart goes into its seam.",
            vec![FRONT],
            level,
        ),
        kind(
            FLOUNCES,
            "hemFlounce",
            "Flounce Cut from the Hem",
            "The lower part of the skirt is cut off and spread evenly into a flounce.",
            vec![FRONT, BACK_TOO],
            hem,
        ),
        kind(
            FLOUNCES,
            "waterfall",
            "Overskirt with Waterfall Flounce",
            "The front goes on past the centre as a round flounce in pleats, which is turned back over the skirt.",
            vec![FRONT, BACK_TOO],
            fall,
        ),
    ]
}

pub(super) fn run(w: &Work<'_>) -> Made {
    match w.kind.key {
        "conePocket" => cone(w),
        "levelPocket" => level(w),
        "hemFlounce" => flounce(w),
        "waterfall" => waterfall(w),
        _ => Err(NO_ROOM.into()),
    }
}

/// The part `made` is, brought back to where the piece lies.
fn part_of(made: &Pleated, name: &str, piece: usize, to: Affine, lines: Vec<Drawn>, notches: Vec<Point>) -> Part {
    let mut part = Part::new(name, made.outline.clone()).upright();
    part.lines = pleat_lines(&made.pleats);
    part.lines.extend(lines);
    part.notches = made.notches();
    part.notches.extend(notches);
    part.from = Some((piece, made.from.clone()));
    part.turned(to)
}

/// `v` mirrored in a line that runs along `axis`.
fn mirrored(v: Vec2, axis: Vec2) -> Vec2 {
    let n = axis.normalize();
    2.0 * v.dot(n) * n - v
}

/// `line` with its end `by` higher, risen to there over some way.
fn risen(line: &Line, by: f64) -> Line {
    let long = length(line);
    let far = (0.7 * long).min(9.0);
    let [rest, end] = halves(line, long - far);
    let to = last(&end) - Vec2::new(0.0, by);
    if by < 1e-6 { line.clone() } else { chain(&[rest, bent(first(&end), leaves(&end) * (0.35 * far), to, arrives(&end) * (0.35 * far))]) }
}

/// A front whose side stands away as a pocket: the opening, the bag and the part beside it are one piece.
fn cone(w: &Work<'_>) -> Made {
    let [front, back] = both(w)?;
    let (piece, read) = front.ok_or(NO_ROOM)?;
    let old = &read.half;
    let flat = old.filled();
    let (waist, taken) = (flat.level(), old.taken());
    let at = length(&waist) - w.get("fromSide");
    let hip = length(&flat.side) - above_hem(old, w);
    let down = hip - w.get("up");
    if at < 6.0 || down < 4.0 || down > length(&flat.side) - 10.0 {
        return Err(NO_ROOM.into());
    }
    // The waist rises to the opening, on both sides of it, so that it has no corner there once it is closed.
    let [before, beside] = halves(&waist, at);
    let before = risen(&before, w.get("raise"));
    let beside = backwards(&risen(&backwards(&beside), w.get("raise")));
    let [upper, lower] = halves(&flat.side, down);
    let (p, e, foot) = (last(&before), last(&upper), last(&lower));
    // The seam below the opening swings out round its foot and stays as long.
    let far = e.distance(foot);
    let swing = Affine::rotate_about(2.0 * (0.5 * w.get("out") / far).min(0.9).asin(), foot);
    let n = swing * e;
    let (was, new) = (p.distance(e), p.distance(n));
    // The part beside the opening goes on from there, a little less than straight.
    let d = was + new - w.get("less");
    let cos = (new * new + d * d - was * was) / (2.0 * new * d);
    if !(-1.0..=1.0).contains(&cos) {
        return Err("The edge of the pocket is too short for its openings".into());
    }
    let q = p + (Affine::rotate(-cos.acos()) * ((n - p) / new * d).to_point()).to_vec2();
    let turn = (q - n).atan2() - (p - e).atan2();
    let to = Affine::translate(n.to_vec2()) * Affine::rotate(turn) * Affine::translate(-e.to_vec2());
    // The bag: behind the front its waist runs like that of the front, and both its halves are alike.
    let wide = 2.0 + w.get("fold").max(taken);
    let edge = q - p;
    let a = p + mirrored(-arrives(&before).normalize() * wide, n - p);
    let out = Vec2::new(edge.y, -edge.x).normalize();
    let middle = p.midpoint(q);
    let b = a + edge.normalize() * (2.0 * (middle - a).dot(edge.normalize()));
    let tip = middle + out * w.get("bag");
    if (a - p).dot(out) < 1.0 || (tip - a).dot(out) < 1.0 {
        return Err(NO_ROOM.into());
    }
    let along_edge = edge.normalize() * (0.17 * d);
    let side = tip - along_edge - a;
    let other = b - (tip + along_edge);
    let mut edges = Edges::of(&read, &flat);
    edges.old(&before, Affine::IDENTITY);
    edges.fresh(straight(p, a));
    edges.fresh(chain(&[bent(a, 0.4 * side, tip, along_edge), bent(tip, along_edge, b, 0.4 * other)]));
    edges.fresh(straight(b, q));
    edges.old(&beside, to);
    edges.old(&upper, to);
    edges.old(&lower, swing);
    edges.old(&flat.hem, Affine::IDENTITY);
    edges.old(&flat.centre, Affine::IDENTITY);
    let plain = edges.closed()?;
    let kinds: [(&'static str, Look); 3] = [("Umbruch Eingriff", Look::Fold), ("Eingriff Seitenteil", Look::Help), ("Umbruch Beutel", Look::Fold)];
    let inner = vec![straight(p, n), straight(n, q), straight(middle, tip)];
    let fold = w.get("fold").max(taken);
    let mut made = None;
    if fold > 0.05 {
        let start = along(&before, length(&before) - 2.0);
        let end = crossings(&flat.hem, &straight(start, start + Vec2::new(0.0, 400.0))).into_iter().next().ok_or(NO_ROOM)?;
        let under = Hand::of(start, end, start + Vec2::new(-50.0, 10.0));
        // The dart goes into the pleat, and what the waist got longer by where it rises.
        let mut less = taken;
        for _ in 0..8 {
            let mut pleat = Pleat::new(start, end, Lay::OneWay { under }, [fold - taken, 0.0]);
            if less > 1e-4 {
                pleat.taper[0] = Taper { narrower: less, over: 10.0 };
            }
            let laid = plain.clone().laid(&[pleat], inner.clone(), flat.top() + Vec2::new(0.5, 5.0))?;
            let off = laid.seen(|e| e == 0 || e == 4) - old.sewn();
            made = Some(laid);
            if off.abs() < 1e-5 {
                break;
            }
            less = (less + off).max(0.0);
        }
    }
    let made = made.unwrap_or_else(|| Pleated { inner: inner.into_iter().enumerate().map(|(i, l)| (l, i)).collect(), ..plain });
    let lines: Vec<Drawn> = made.inner.iter().filter_map(|(l, i)| kinds.get(*i).map(|(name, look)| drawn(l.clone(), name, *look))).collect();
    let marks = made.inner.iter().filter(|(_, i)| *i < 2).flat_map(|(l, _)| [first(l), last(l)]);
    let mut notches: Vec<Point> = vec![];
    marks.for_each(|m| {
        if notches.iter().all(|k| k.distance(m) > 0.1) {
            notches.push(m);
        }
    });
    let mut part = part_of(&made, "Vorderrock mit Tütentasche", piece, read.to, lines, notches);
    part.fold = true;
    // On the skirt itself, not on the bag.
    part.grain = Some((read.to * Point::new(4.0, 0.6 * first(&flat.centre).y), read.to * Point::new(0.0, 1.0) - read.to * Point::ORIGIN));
    let mut out = Outcome { parts: vec![part], ..Outcome::default() };
    out.say("Pocket opening before", was, Unit::Cm);
    out.say("Pocket opening that stands away", new, Unit::Cm);
    out.say("Waist of the front before", old.sewn(), Unit::Cm);
    out.say("Waist of the front, pleat laid", made.seen(|e| e == 0 || e == 4), Unit::Cm);
    out.say("Side seam, front", made.seen(|e| e == 5 || e == 6), Unit::Cm);
    if let Some((_, back)) = &back {
        out.say("Side seam, back", length(&back.half.side), Unit::Cm);
        uneven(&mut out, Some(old), Some(&back.half));
    }
    out.notes.push("The bag is folded twice, at the opening and in its middle; cut it from the skirt's cloth, for it can be seen");
    Ok(out)
}

/// A pocket whose level opening is cut out of the front, and the part of the side that shows in it.
fn level(w: &Work<'_>) -> Made {
    let (piece, read) = single(w)?;
    let old = &read.half;
    let (deep, wide, rise) = (w.get("deep"), w.get("wide"), w.get("rise"));
    let waist = old.level();
    // Where the opening begins: so far below the waist, and as long as asked for.
    let mut corner = along(&waist, 0.5 * length(&waist)) + Vec2::new(0.0, deep);
    let mut end = corner;
    for _ in 0..8 {
        let ray = straight(Point::new(-50.0, corner.y - rise), Point::new(200.0, corner.y - rise));
        end = crossings(&old.side, &ray).into_iter().next().ok_or(NO_ROOM)?;
        let x = end.x - (wide * wide - rise * rise).max(0.0).sqrt();
        let top = crossings(&waist, &straight(Point::new(x, -100.0), Point::new(x, 300.0))).into_iter().next();
        corner = Point::new(x, top.ok_or("The opening is longer than the front is wide")?.y + deep);
    }
    if corner.x < 1.0 {
        return Err("The opening is longer than the front is wide".into());
    }
    let dart = Dart { middle: corner - Vec2::new(0.0, deep), up: Vec2::new(0.0, -1.0), deep, width: 1.0, curved: false };
    let half = old.redarted(&[dart]).map_err(told)?;
    let ([one, two], [[leg, up]]) = (half.waist.as_slice(), half.legs.as_slice()) else { return Err(NO_ROOM.into()) };
    let c = last(leg);
    let down = along_to(&half.side, end).ok_or(NO_ROOM)?;
    let [upper, lower] = halves(&half.side, down);
    let opening = straight(c, last(&upper));

    let mut edges = Edges::of(&read, &half);
    edges.old(one, Affine::IDENTITY);
    edges.fresh(leg.clone());
    edges.fresh(opening.clone());
    for l in [&lower, &half.hem, &half.centre] {
        edges.old(l, Affine::IDENTITY);
    }
    let main = edges.closed()?;
    let mut skirt = part_of(&main, "Vorderrock", piece, read.to, vec![], vec![]);
    skirt.fold = true;

    let mut edges = Edges::of(&read, &half);
    edges.fresh(up.clone());
    edges.old(two, Affine::IDENTITY);
    edges.old(&upper, Affine::IDENTITY);
    edges.fresh(backwards(&opening));
    let mut side = edges.closed()?;
    let count = w.count("count");
    if count > 0 {
        let way = last(&opening) - c;
        let fold = |k: usize| {
            let start = along(up, length(up) * k as f64 / (count + 1) as f64);
            let end = crossings(&upper, &straight(start + way.normalize(), start + way * 3.0)).into_iter().next();
            let end = end.ok_or("There is no room for the small pleats: put the opening lower")?;
            let under = Hand::of(start, end, start + Vec2::new(0.0, -50.0));
            Ok::<_, String>(Pleat::new(start, end, Lay::OneWay { under }, [w.get("fold"), 0.0]))
        };
        let pleats = (1..=count).map(fold).collect::<Result<Vec<_>, _>>()?;
        side = side.laid(&pleats, vec![], c.midpoint(last(&opening)) - Vec2::new(0.0, 0.5))?;
    }
    let mut flap = part_of(&side, "Seitenteil am Eingriff", piece, read.to, vec![], vec![]);
    let low = c.lerp(last(&opening), 0.5) - Vec2::new(0.0, 1.5);
    (flap.count, flap.grain) = (2, Some((read.to * low, read.to * Point::new(0.0, 1.0) - read.to * Point::ORIGIN)));

    // The bag hangs from the opening and is sewn into the side seam.
    let y = c.y + w.get("bag");
    let floor = crossings(&lower, &straight(Point::new(-50.0, y), Point::new(200.0, y))).into_iter().next();
    let floor = floor.ok_or("The pocket bag reaches below the hem")?;
    let [beside, _] = halves(&lower, along_to(&lower, floor).ok_or(NO_ROOM)?);
    let r = 4.0;
    let round = arc(Point::new(c.x + r, y - r), r, FRAC_PI_2, PI);
    let bag = closed(&[opening.clone(), beside, straight(floor, first(&round)), round.clone(), straight(last(&round), c)]);
    let mut bag = Part::new("Taschenbeutel", bag).upright();
    bag.count = 4;

    let mut out = Outcome { parts: vec![skirt, flap, bag.turned(read.to)], ..Outcome::default() };
    out.say("Pocket opening", length(&opening), Unit::Cm);
    out.say("Waist of the front before", old.sewn(), Unit::Cm);
    out.say("Waist of the skirt and of the side part", length(one) + length(two), Unit::Cm);
    out.say("Seam on the skirt beside the pocket", length(leg), Unit::Cm);
    out.say("Seam on the side part, pleats laid", side.seen(|e| e == 0), Unit::Cm);
    out.say("Side seam before", length(&old.side), Unit::Cm);
    out.say("Side seam of the skirt and of the side part", length(&lower) + side.seen(|e| e == 2), Unit::Cm);
    out.notes.push("One bag is sewn to the opening of the skirt, the other one to the lower edge of the side part");
    Ok(out)
}

/// The hem cut off and spread into a flounce for the whole front, and one for the back.
fn flounce(w: &Work<'_>) -> Made {
    let (high, angle) = (w.get("high"), w.get("round").to_radians());
    let mut out = Outcome::default();
    let (mut parts, mut sewn, mut upper, mut hem): (Vec<(Part, f64)>, f64, f64, f64) = (vec![], 0.0, 0.0, 0.0);
    let mut halves = [None, None];
    let names = [("Volant vorne", "Vordere Mitte"), ("Volant hinten", "Hintere Mitte")];
    for ((read, (name, centre)), kept) in both(w)?.iter().zip(names).zip(&mut halves) {
        let Some((piece, read)) = read else { continue };
        let short = skirts::hemmed(&read.half, -high, -high, Hem::Curved).map_err(told)?;
        if crosses_itself(&short.outline()) {
            return Err("The flounce reaches up into the darts".into());
        }
        out.changes.push(change(*piece, read, &short, &Moves::default()));
        let long = 2.0 * length(&short.hem);
        let r = long / angle;
        let (from, to) = (FRAC_PI_2 + 0.5 * angle, FRAC_PI_2 - 0.5 * angle);
        let [inner, outer] = [r, r + high].map(|r| arc(Point::ORIGIN, r, from, to));
        let edges = [inner.clone(), straight(last(&inner), last(&outer)), backwards(&outer), straight(first(&outer), first(&inner))];
        let mut part = Part::new(name, closed(&edges));
        part.lines.push(drawn(straight(Point::new(0.0, r), Point::new(0.0, r + high)), centre, Look::Plain));
        part.notches.push(Point::new(0.0, r));
        // Along a side seam: then the centre lies on the bias.
        part.grain = Some((Point::new(0.0, r + 0.5 * high), Vec2::from_angle(to)));
        sewn += long;
        upper += length(&inner);
        hem += length(&outer);
        parts.push((part, long));
        *kept = Some(short);
    }
    let one = matches!(parts.as_slice(), [(_, a), (_, b)] if (a - b).abs() < 1e-3);
    if one {
        parts.truncate(1);
        parts.iter_mut().for_each(|(p, _)| {
            (p.name, p.count) = ("Volant".into(), 2);
            p.lines.iter_mut().for_each(|l| l.name = "Mitte");
        });
    }
    let whole = halves.iter().all(Option::is_some);
    let label = if whole {
        ["Lower edge of the skirt, all round", "Upper edge of the flounce, all round", "Hem of the flounce, all round"]
    } else {
        ["Lower edge of this piece, both halves", "Upper edge of its flounce", "Hem of its flounce"]
    };
    for (label, v) in label.into_iter().zip([sewn, upper, hem]) {
        out.say(label, v, Unit::Cm);
    }
    for (label, h) in ["Side seam, front", "Side seam, back"].into_iter().zip(&halves) {
        if let Some(h) = h {
            out.say(label, length(&h.side) + high, Unit::Cm);
        }
    }
    uneven(&mut out, halves[0].as_ref(), halves[1].as_ref());
    out.parts = parts.into_iter().map(|(p, _)| p).collect();
    Ok(out)
}

/// A front that goes on past its centre as a round flounce in pleats. Turned back at the centre, its upper edge
/// lies along the waist of the front, and is as long.
fn waterfall(w: &Work<'_>) -> Made {
    let [front, back] = both(w)?;
    let (piece, read) = front.ok_or(NO_ROOM)?;
    let half = &read.half;
    let (past, wide, count) = (w.get("past"), w.get("wide"), w.count("count"));
    let quarter = half.sewn() - past;
    let r = quarter / FRAC_PI_2;
    let long = length(&half.side) - w.get("side");
    if r < 2.0 || long < 20.0 {
        return Err(NO_ROOM.into());
    }
    let (top, low) = (half.top(), first(&half.centre));
    let z = top + Vec2::new(-past, -r);
    let inner = arc(z, r, PI, FRAC_PI_2);
    let end = first(&inner);
    let tip = end - Vec2::new(wide, 0.0);
    let turn = low - Vec2::new(0.0, w.get("up"));
    if turn.y < top.y + 20.0 {
        return Err(NO_ROOM.into());
    }
    let side = crate::made::curve::part(&half.side, 0.0, long);
    let foot = last(&side);
    // The outer edge is about a quarter of an ellipse from the side seam to the end of the flounce.
    let (a, b, x) = (foot.x - tip.x, foot.y - tip.y, foot.x - turn.x);
    let slope = b * x / (a * a * (1.0 - (x / a).powi(2)).max(0.05).sqrt());
    let across = arrives(&side);
    let outer = through(&[(foot, Vec2::new(-across.y, across.x)), (turn, Vec2::new(-1.0, -slope)), (tip, Vec2::new(0.0, -1.0))]);

    let mut edges = Edges::of(&read, half);
    edges.fresh(straight(tip, end));
    edges.fresh(inner.clone());
    edges.fresh(straight(last(&inner), top));
    let mut legs = half.legs.iter();
    for l in &half.waist {
        edges.old(l, Affine::IDENTITY);
        legs.next().into_iter().flatten().for_each(|l| edges.old(l, Affine::IDENTITY));
    }
    let seam = 3 + half.waist.len() + 2 * half.legs.len();
    edges.old(&side, Affine::IDENTITY);
    edges.fresh(outer.clone());
    // From the centre round to the end: shares of the upper edge, and of a circle farther out.
    let ring = r + 10.0;
    let begin = (past / ring).acos();
    let pleats = (0..count).map(|k| {
        let (k, n) = (k as f64, count as f64);
        let start = z + r * Vec2::from_angle(FRAC_PI_2 * (1.0 + k / n));
        let over = z + ring * Vec2::from_angle(begin + (PI - begin) * (k + 1.0) / (n + 1.0));
        let edge = crossings(&outer, &straight(start, start + (over - start).normalize() * 300.0)).into_iter().next().ok_or(NO_ROOM)?;
        // The folds point to the centre, each over the one after it.
        let under = Hand::of(start, edge, z + Vec2::new(-ring, -5.0));
        Ok::<_, String>(Pleat::new(start, edge, Lay::OneWay { under }, [w.get("top"), w.get("low")]))
    });
    let pleats = pleats.collect::<Result<Vec<_>, _>>()?;
    let mut made = edges.closed()?.laid(&pleats, vec![straight(top, turn)], top + Vec2::new(3.0, 25.0))?;
    made.evened(seam + 1, turn)?;
    let lines = made.inner.iter().map(|(l, _)| drawn(l.clone(), "Umbruch vordere Mitte", Look::Fold)).collect();
    let mut part = part_of(&made, "Überrock vorne", piece, read.to, lines, vec![top, turn]);
    (part.count, part.grain) = (2, Some((read.to * Point::new(5.0, 0.4 * low.y), read.to * Point::new(0.0, 1.0) - read.to * Point::ORIGIN)));
    let mut out = Outcome { parts: vec![part], ..Outcome::default() };
    out.say("Waist of the front", half.sewn(), Unit::Cm);
    out.say("Upper edge of the flounce, pleats laid", made.seen(|e| e == 1 || e == 2), Unit::Cm);
    out.say("Outer edge, pleats open", made.length_of(|e| e == seam + 1), Unit::Cm);
    out.say("Side seam, front", length(&side), Unit::Cm);
    if let Some((piece, back)) = &back {
        let short = skirts::hemmed(&back.half, 0.0, length(&side) - length(&back.half.side), Hem::Curved).map_err(told)?;
        out.changes.push(change(*piece, back, &short, &Moves::default()));
        out.say("Side seam, back", length(&short.side), Unit::Cm);
    }
    out.notes.push("The flounce shows its wrong side: use cloth that is good on both sides, or line it");
    out.notes.push("Below it goes a skirt of its own: the same skirt, made shorter");
    Ok(out)
}
