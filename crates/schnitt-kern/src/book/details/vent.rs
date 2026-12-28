//! Vents and side slits: both edges are folded in, and at the hem their corners are mitred.

use kurbo::{Point, Vec2};

use super::draw::{FOLD, MOVE, Res, drawn, kind, other_piece, stitch};
use super::edge::{Bit, Edge, End, bit, mirrored, way};
use crate::book::{Ask, Field, Given, Kind, Look, Outcome, Pick, Taken, Unit, Work};
use crate::measure::seams;
use crate::shape::{Line, SAME};

pub fn kinds() -> Vec<Kind> {
    vec![kind(
        ("vent", "Vent or Side Slit"),
        "Vents",
        "An opening at the lower end of a seam, with cloth cut on that is folded in or lies under it.",
        vec![Ask::one(Pick::Seam, "Seam with the opening, on the upper piece"), Ask::maybe(Pick::Seam, "The same seam on the other piece")],
        vec![
            Field::choice("way", "Kind of Opening", &[("vent", "Vent, One Side under the Other"), ("slit", "Slit, Both Sides Folded In")]),
            Field::cm("length", "Length of the Opening", 19.0, 2.0, 100.0),
            Field::cm("width", "Width Cut On", 4.5, 1.0, 20.0),
            Field::cm("slant", "Outer Edge Shorter by", 2.5, 0.0, 15.0),
            Field::tick("mitre", "Mitred Corner at the Hem", true),
            Field::cm("hem", "Width of the Hem", 4.0, 1.0, 15.0).with("mitre", 1),
            super::draw::other(),
        ],
    )]
}

pub fn vent(w: &Work<'_>) -> Res<Outcome> {
    let first = w.taken(0).ok_or(MOVE)?;
    let slit = w.count("way") == 1;
    let mut out = Outcome::default();
    side(w, first, (true, "Seam above the opening"), &mut out)?;
    if let Some(second) = w.taken(1) {
        other_piece(first.0, second.0)?;
        side(w, second, (slit, "Seam above the opening, on the other piece"), &mut out)?;
    }
    out.say("Length of the opening", w.get("length"), Unit::Cm);
    if w.on("mitre") {
        out.notes.push("The hem is cut on already where the corner is mitred. It needs no wider allowance");
    }
    if !slit {
        out.notes.push("Clip the allowance of the under piece at the notch, so that the vent can lie to one side");
    }
    Ok(out)
}

/// Where the cut edges of a mitred corner end: on the cloth that is folded in at the seam along `up`, `wide`
/// of it, and on the hem along `along`, `deep`. Folded in, both lie on the same place.
fn mitre(corner: Point, (up, wide): (Vec2, f64), (along, deep): (Vec2, f64)) -> Option<[Point; 2]> {
    let sine = up.cross(along).abs();
    let q = along * (wide / sine) + up * (deep / sine);
    (sine > 0.5).then(|| [corner + mirrored(q, up), corner + mirrored(q, along)])
}

/// One of the two pieces. `folds` when its cloth is folded in, else it lies flat under the other one.
fn side(w: &Work<'_>, (t, given): (&Taken, &Given), (folds, label): (bool, &'static str), out: &mut Outcome) -> Res<()> {
    let mut e = Edge::clicked((t, given), End::Lower, w.on("other"))?;
    let (long, wide, slant) = (w.get("length"), w.get("width"), w.get("slant"));
    if long > e.length - 0.5 {
        return Err("The opening is longer than this seam".into());
    }
    if slant > long - 1.0 {
        return Err("The outer edge gets too short. Make the slant smaller".into());
    }
    let [low, own, _] = e.sides();
    let stop = e.at(long).0;
    let mut edge = e.outset(0.0, long - slant, wide)?;
    let top = edge.nodes.last().ok_or(MOVE)?.p;
    let (seam, up) = (e.stretch(0.0, long)?, e.at(0.0).1);
    let mut bits: Vec<Bit> = vec![];
    let mut fold = vec![];
    if w.on("mitre") {
        let deep = w.get("hem");
        // The hem, from its far end to the corner.
        let hem = seams(&given.piece.outline)
            .into_iter()
            .enumerate()
            .find(|(i, s)| *i != t.seam && (s.start.distance(e.a) < 1e-6 || s.end.distance(e.a) < 1e-6))
            .map(|(_, s)| s)
            .ok_or(MOVE)?;
        let h = Edge::of(&given.piece.outline, &hem, hem.end.distance(e.a) < 1e-6)?;
        let far = h.a;
        let [p1, p2] = mitre(e.a, (up, wide), (e.neighbour(), deep)).ok_or("The corner at the hem is too pointed for this")?;
        // Only as far as the mitred corner; the points beyond it would fold the edge back.
        let short = if folds { (p2 - e.a).dot(e.neighbour()).max(0.0) } else { 0.0 };
        if short > h.length - 1.0 {
            return Err("The hem is too short for this".into());
        }
        let mut new = h.outset(0.0, h.length - short, deep)?;
        if (top - p1).dot(up) < 0.5 {
            return Err("The hem is too wide for an opening this short".into());
        }
        let start = new.nodes.first().ok_or(MOVE)?.p;
        let beside = h.sides()[0];
        if let Some(last) = new.nodes.last_mut() {
            *last = crate::split::moved(*last, if folds { p2 } else { e.a + mirrored(up * (deep / up.cross(e.neighbour()).abs()), e.neighbour()) });
        }
        bits.push(bit(Line::polyline([far, start]), beside));
        fold.push(drawn(h.seam.clone(), FOLD, Look::Fold));
        if folds {
            bits.push(bit(new, None));
            bits.push(bit(Line::polyline([p2, e.a, p1]), None));
            // As at the hem: the edge begins at the mitred corner.
            edge = e.outset((p1 - e.a).dot(up).max(0.0), long - slant, wide)?;
            if let Some(first) = edge.nodes.first_mut() {
                *first = crate::split::moved(*first, p1);
            }
        } else {
            // Flat under the other piece: the hem goes on over it.
            let (corner, turned) = (edge.nodes.first().ok_or(MOVE)?.p, new.nodes.last().ok_or(MOVE)?.p);
            let on = corner + (turned - e.a);
            bits.push(bit(new, None));
            bits.push(bit(Line::polyline([turned, on]), None));
            bits.push(bit(Line::polyline([on, corner]), None));
            fold.push(drawn(Line::polyline([e.a, corner]), FOLD, Look::Fold));
        }
    } else if let Some(first) = edge.nodes.first() {
        bits.push(bit(Line::polyline([e.a, first.p]), low));
    }
    e.point(stop)?;
    bits.push(bit(edge, own));
    bits.push(bit(Line::polyline([top, stop]), None));
    e.replace(way(bits))?;
    let mut change = e.change(t.piece);
    change.lines = fold;
    if folds {
        change.lines.push(drawn(seam, FOLD, Look::Fold));
        // Where the slanted end lies once it is folded in, it is stitched down.
        if slant > SAME {
            let there = e.at(long - slant);
            let inside = there.0 + mirrored(top - there.0, there.1);
            change.lines.push(stitch(Line::polyline([stop, inside])));
        }
    } else {
        change.lines.push(drawn(seam, "Nahtlinie", Look::Plain));
    }
    change.notches.push(stop);
    out.say(label, e.length - long, Unit::Cm);
    out.changes.push(change);
    Ok(())
}
