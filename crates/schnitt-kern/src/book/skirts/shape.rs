//! The block, and skirts whose pieces stay whole.

use super::draw::{Made, Piece, above_hem, both, change, drawn, pleat_lines, say, told};
use crate::book::{Look, NO_ROOM, Outcome, Part, Unit, Work};
use crate::measure::length as long;
use crate::shape::Line;
use crate::skirts::{self, BlockMeasures, Figure, Half, Hem, Moves, Opening, Read};

const NAMES: [&str; 2] = ["Vorderrock", "Rückenrock"];

pub(super) fn block(w: &Work<'_>) -> Made {
    let m = BlockMeasures {
        waist: w.get("waist"),
        hip: w.get("hip"),
        deep: w.get("hipDepth"),
        long: w.get("long"),
        hip_ease: w.get("hipEase"),
        waist_ease: w.get("waistEase"),
        raise: w.get("raise"),
        front: w.get("front"),
        side: w.get("side"),
        backs: Some(w.count("darts")).filter(|n| *n > 0),
        out: w.get("out"),
        shaped: w.on("shaped"),
    };
    let made = skirts::block(&m).map_err(told)?;
    let mut out = Outcome::default();
    let hip = |h: &Half| drawn(Line::polyline([(0.0, m.deep), (h.width(long(&h.centre) - m.deep), m.deep)]), "Hüftlinie", Look::Help);
    if w.count("pieces") == 1 {
        out.parts.push(for_both(&made, hip(&made.front)));
    } else {
        for (k, (h, name)) in [&made.front, &made.back].into_iter().zip(NAMES).enumerate() {
            let mut part = Part::new(name, h.outline()).upright();
            part.lines.push(hip(h));
            (part.fold, part.count) = (k == 0, if k == 0 { 1 } else { 2 });
            out.parts.push(part);
        }
    }
    say(&mut out, Some(&made.front), Some(&made.back), |h| long(&h.centre) - m.deep);
    out.say("Taken in at the side seams, on half the skirt", made.side, Unit::Cm);
    out.say("Dart in front", made.front_dart, Unit::Cm);
    for (label, wide) in ["Dart at the back", "Second dart at the back"].into_iter().zip(&made.back_darts) {
        out.say(label, *wide, Unit::Cm);
    }
    if made.back_darts.iter().any(|d| *d > 4.05) || made.front_dart > 3.05 {
        out.notes.push("A dart is very wide: let the side seams take more, or use two darts at the back");
    }
    Ok(out)
}

/// One pattern for front and back: the darts of both are drawn on it, to be marked through holes.
fn for_both(made: &skirts::Block, hip: crate::book::Drawn) -> Part {
    let plain = Half { waist: vec![made.front.level()], legs: vec![], ..made.front.clone() };
    let mut part = Part::new("Vorder- und Rückenrock", plain.outline()).upright();
    part.lines.push(hip);
    for (h, name) in [(&made.front, "Abnäher vorne"), (&made.back, "Abnäher hinten")] {
        for [a, b] in &h.legs {
            let ends = [a.nodes.first(), a.nodes.last(), b.nodes.last()].into_iter().flatten().map(|n| n.p);
            part.lines.push(drawn(Line::polyline(ends), name, Look::Plain));
        }
    }
    part.count = 2;
    part
}

/// Change every clicked piece with `f`, which is told whether it is the front.
fn each(w: &Work<'_>, f: impl Fn(&Half, bool) -> Result<Option<(Half, Moves)>, String>) -> Result<(Outcome, [Option<Half>; 2]), String> {
    let mut out = Outcome::default();
    let mut halves = [None, None];
    for ((read, half), front) in both(w)?.iter().zip(&mut halves).zip([true, false]) {
        let Some((piece, of)) = read else { continue };
        *half = Some(of.half.clone());
        if let Some((new, moves)) = f(&of.half, front)? {
            out.changes.push(change(*piece, of, &new, &moves));
            *half = Some(new);
        }
    }
    Ok((out, halves))
}

pub(super) fn flare(w: &Work<'_>) -> Made {
    let cuts = w.count("cuts") + 1;
    let all = both(w)?;
    let up = |h: &Half| above_hem(h, w);
    let mut opening = if w.count("how") == 1 { Opening::Closed(w.get("above")) } else { Opening::Cm(w.get("open")) };
    let mut out = Outcome::default();
    let mut halves = [None, None];
    let (mut left, mut open) = (vec![], 0.0);
    for (read, half) in all.iter().zip(&mut halves) {
        let Some((piece, of)) = read else { continue };
        let made = skirts::flared(&of.half, cuts, up(&of.half), &opening, true).map_err(told)?;
        out.changes.push(change(*piece, of, &made.half, &made.moves));
        left.push(made.left);
        // The back opens as far as the front does.
        (open, *half) = (made.open, Some(made.half));
        opening = Opening::Cm(open);
    }
    say(&mut out, halves[0].as_ref(), halves[1].as_ref(), up);
    out.say("Each cut opens at the hem by", open, Unit::Cm);
    for (label, left) in ["Left of the darts, front", "Left of the darts, back"].into_iter().zip(left) {
        out.say(label, left, Unit::Cm);
    }
    Ok(out)
}

pub(super) fn gathered(w: &Work<'_>) -> Made {
    let up = |h: &Half| above_hem(h, w);
    let before: Vec<f64> = both(w)?.iter().flatten().map(|(_, r)| r.half.sewn()).collect();
    let (mut out, [front, back]) = each(w, |h, _| {
        let made = skirts::gathered(h, w.count("cuts") + 1, up(h), w.get("top"), w.get("open")).map_err(told)?;
        Ok(Some((made.half, made.moves)))
    })?;
    say(&mut out, front.as_ref(), back.as_ref(), up);
    out.say("Gather the waist to", 2.0 * before.iter().sum::<f64>(), Unit::Cm);
    out.notes.push("Stop gathering about 7 cm before the side seams");
    Ok(out)
}

pub(super) fn length(w: &Work<'_>) -> Made {
    let (by, out_by) = (w.get("longer"), w.get("out"));
    let (mut out, [front, back]) = each(w, |h, _| {
        // Narrower to the hem it only gets some way below the hip, so that it doesn't pull at the thighs.
        let new = skirts::lengthened(h, by, out_by, above_hem(h, w), 9.0).map_err(told)?;
        Ok(Some((new, Moves::default())))
    })?;
    say(&mut out, front.as_ref(), back.as_ref(), |h| above_hem(h, w));
    out.say("Length at the centre", front.as_ref().map_or(0.0, |h| long(&h.centre)), Unit::Cm);
    if out_by < 0.0 {
        out.notes.push("A narrow hem needs a vent or a pleat to walk in");
    }
    Ok(out)
}

pub(super) fn hem(w: &Work<'_>) -> Made {
    let form = w.count("form");
    if form == 2 {
        return slanting(w);
    }
    let (mut out, [front, back]) = each(w, |h, front| {
        let new = match form {
            0 => skirts::hemmed(h, w.get(if front { "front" } else { "back" }), 0.0, Hem::Curved),
            _ => skirts::hemmed(h, 0.0, w.get("points"), Hem::Straight),
        };
        Ok(Some((new.map_err(told)?, Moves::default())))
    })?;
    say(&mut out, front.as_ref(), back.as_ref(), |h| 0.6 * long(&h.side));
    out.says.retain(|s| !s.label.starts_with("Hip"));
    Ok(out)
}

/// Front and back as a whole each, with a hem that slants from one side seam to the other.
fn slanting(w: &Work<'_>) -> Made {
    let by = w.get("slant");
    let mut out = Outcome::default();
    for ((read, name), front) in both(w)?.iter().zip(["Vorderrock ganz", "Rückenrock ganz"]).zip([true, false]) {
        let Some((piece, of)) = read else { continue };
        let ends = [by, -by].map(|side| skirts::hemmed(&of.half, 0.0, side, Hem::Straight).map_err(told));
        let [longer, shorter] = ends;
        let (longer, shorter) = (longer?, shorter?);
        // The long side is the same one on the body: seen from outside, front and back are mirrored.
        let (right, left) = if on_right(of, front) { (&longer, &shorter) } else { (&shorter, &longer) };
        out.parts.push(whole((*piece, of), name, right, left));
        let label =
            if front { ["Longer side seam, front", "Shorter side seam, front"] } else { ["Longer side seam, back", "Shorter side seam, back"] };
        for (label, h) in label.into_iter().zip([&longer, &shorter]) {
            out.say(label, long(&h.side), Unit::Cm);
        }
    }
    out.notes.push("The pieces show the skirt from outside; sew the long sides together");
    Ok(out)
}

/// Is the side that is to be on the page's right in front, and on its left behind, to the right in the frame
/// of the skirt? Seen from outside, that is one and the same side of the body.
fn on_right(of: &Read, front: bool) -> bool {
    front == (of.to.determinant() > 0.0)
}

/// A whole front or back from its two halves, with the lines that are on one.
fn whole((piece, of): (usize, &Read), name: &str, right: &Half, left: &Half) -> Part {
    let flip = kurbo::Affine::FLIP_X;
    let outline = skirts::whole(right, left);
    let mut part = Part::new(name, outline).upright();
    let centre = Line::polyline(right.centre.nodes.iter().map(|n| n.p).rev());
    part.lines.push(drawn(centre, "Mitte", Look::Plain));
    for (l, _, _) in of.carried(&right.outline(), &Moves::default()) {
        part.lines.push(drawn(l, "Hilfslinie", Look::Plain));
    }
    for (l, _, _) in of.carried(&left.outline(), &Moves::default()) {
        part.lines.push(drawn(l.turned(flip), "Hilfslinie", Look::Plain));
    }
    // Which of the piece's seams an edge comes from: nearest on either half.
    let halves = [of.segments(right, &[]), of.segments(left, &[])];
    let edges = [right.outline(), left.outline().turned(flip)];
    let from = part.outline.iter_segments().map(|s| {
        use kurbo::ParamCurve;
        let near = |l: &Line| l.nearest(s.eval(0.5));
        let (a, b) = (near(&edges[0]), near(&edges[1]));
        let (k, n) = if a.map_or(f64::INFINITY, |n| n.distance) <= b.map_or(f64::INFINITY, |n| n.distance) { (0, a) } else { (1, b) };
        halves.get(k).and_then(|h: &Vec<Option<usize>>| h.get(n?.seg).copied().flatten())
    });
    part.from = Some((piece, from.collect()));
    part.turned(of.to)
}

pub(super) fn figure(w: &Work<'_>) -> Made {
    let by = w.get("by");
    let kinds = [Figure::Belly, Figure::Seat, Figure::FullHips, Figure::FlatHips, Figure::HollowBack, Figure::LowFront, Figure::HighHip];
    let figure = kinds.get(w.count("figure")).copied().unwrap_or(Figure::Belly);
    if figure == Figure::HighHip {
        let mut out = Outcome::default();
        for ((read, name), front) in both(w)?.iter().zip(["Vorderrock ganz", "Rückenrock ganz"]).zip([true, false]) {
            let Some((piece, of)) = read else { continue };
            let high = skirts::fitted(&of.half, front, figure, by).map_err(told)?.ok_or(NO_ROOM)?;
            let (right, left) = if on_right(of, front) { (&high, &of.half) } else { (&of.half, &high) };
            out.parts.push(whole((*piece, of), name, right, left));
            out.say(if front { "Waist, front" } else { "Waist, back" }, high.sewn() + of.half.sewn(), Unit::Cm);
            out.say(if front { "Side seam at the higher hip, front" } else { "Side seam at the higher hip, back" }, long(&high.side), Unit::Cm);
        }
        out.notes.push("The pieces show the skirt from outside; the higher hip is on the right of the front");
        return Ok(out);
    }
    let (mut out, [front, back]) = each(w, |h, front| Ok(skirts::fitted(h, front, figure, by).map_err(told)?.map(|h| (h, Moves::default()))))?;
    say(&mut out, front.as_ref(), back.as_ref(), |h| 0.6 * long(&h.side));
    out.says.retain(|s| !s.label.starts_with("Hip"));
    for (label, h) in ["Darts, front", "Darts, back"].into_iter().zip([&front, &back]) {
        out.say(label, h.as_ref().map_or(0.0, Half::taken), Unit::Cm);
    }
    Ok(out)
}

pub(super) fn tulip(w: &Work<'_>) -> Made {
    let [front, back] = both(w)?;
    let front = front.ok_or(NO_ROOM)?;
    let narrower = |h: &Half| skirts::lengthened(h, 0.0, -w.get("narrower"), above_hem(h, w), 9.0).map_err(told);
    let mut out = Outcome::default();
    let half = narrower(&front.1.half)?;
    let made = skirts::tulip(&half, [w.get("fold"), w.get("second")], w.get("apart")).map_err(told)?;
    // The waist lies open in the folds: the piece is told by its outline alone.
    let of = &front.1;
    let flat = Half { waist: vec![half.level()], legs: vec![], ..half.clone() };
    let segments = of.segments(&flat, &[]);
    let mut part = Part::new("Vorderrock", made.outline.clone()).upright();
    part.lines = pleat_lines(&made.pleats);
    part.notches = made.pleats.iter().flat_map(|l| l.notches.clone()).collect();
    (part.fold, part.from) = (true, Some((front.0, made.from.iter().map(|i| segments.get(*i).copied().flatten()).collect())));
    out.parts.push(part.turned(of.to));
    let mut behind = None;
    if let Some(read) = &back {
        let new = narrower(&read.1.half)?;
        out.parts.push(Piece { count: 2, ..Piece::new(NAMES[1], read) }.part(&new));
        behind = Some(new);
    }
    say(&mut out, Some(&half), behind.as_ref(), |h| above_hem(h, w));
    out.notes.push("The side seam bends a little where the folds run out: ease it with an iron or smooth it");
    Ok(out)
}
