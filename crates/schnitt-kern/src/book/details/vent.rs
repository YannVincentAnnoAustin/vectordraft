//! Vents and side slits: both edges are folded in, and at the hem their corners are mitred.

use kurbo::{Affine, Point, Vec2};

use super::draw::{FOLD, MOVE, Res, button, cut, drawn, hole, kind, other_piece, spaced, stitch};
use super::edge::{Bit, Edge, End, around, bit, mirrored, reversed, way};
use crate::book::{Ask, Drawn, Field, Given, Kind, Look, Outcome, Part, Pick, Taken, Unit, Work};
use crate::made::curve::chain;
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
            Field::cm("corner", "Corner of the Under Piece Cut Off by", 0.0, 0.0, 30.0).with("mitre", 0),
            Field::cm("flare", "Seam at the Hem Farther Out by", 0.0, -5.0, 10.0),
            Field::cm("flareOther", "The Same on the Other Piece", 0.0, -5.0, 10.0),
            Field::cm("more", "Under Piece Wider at the Hem by", 0.0, 0.0, 10.0).with("way", 0),
            Field::choice("under", "Under Piece", &[("single", "Single"), ("doubled", "Doubled, with a Fold at Its Edge")]).with("way", 0),
            Field::choice("facing", "Cloth of the Upper Piece", &[("on", "Cut On"), ("own", "A Strip of Its Own")]).with("way", 0),
            Field::tick("closed", "With Buttons", false).with("way", 0),
            Field::count("buttons", "Buttons", 4.0, 1.0, 20.0).with("closed", 1),
            Field::cm("lowest", "Lowest Button above the Hem", 2.0, 0.3, 60.0).with("closed", 1),
            Field::cm("highest", "Top Button below the End", 2.0, 0.3, 60.0).with("closed", 1),
            Field::cm("beside", "Buttons beside the Seam", 1.0, 0.3, 10.0).with("closed", 1),
            Field::cm("hole", "Length of a Buttonhole", 1.5, 0.5, 6.0).with("closed", 1),
            super::draw::other(),
        ],
    )]
}

pub fn vent(w: &Work<'_>) -> Res<Outcome> {
    let first = w.taken(0).ok_or(MOVE)?;
    let slit = w.count("way") == 1;
    let mut out = Outcome::default();
    side(w, first, (true, "Seam above the opening", w.get("flare")), &mut out)?;
    if let Some(second) = w.taken(1) {
        other_piece(first.0, second.0)?;
        side(w, second, (slit, "Seam above the opening, on the other piece", w.get("flareOther")), &mut out)?;
    } else if !slit && (w.count("under") == 1 || w.get("more") > SAME || w.get("corner") > SAME) {
        out.notes.push("Click the seam on the other piece too, so that it gets its under piece");
    }
    out.say("Length of the opening", w.get("length"), Unit::Cm);
    if mitred(w) {
        out.notes.push("The hem is cut on already where the corner is mitred. It needs no wider allowance");
    }
    if !slit {
        out.notes.push("Clip the allowance of the under piece at the notch, so that the vent can lie to one side");
    }
    Ok(out)
}

/// The corner is mitred, which takes cloth that is cut on.
fn mitred(w: &Work<'_>) -> bool {
    w.on("mitre") && !(w.count("way") == 0 && w.count("facing") == 1)
}

/// Where the cut edges of a mitred corner end: on the cloth that is folded in at the seam along `up`, `wide`
/// of it, and on the hem along `along`, `deep`. Folded in, both lie on the same place.
fn mitre(corner: Point, (up, wide): (Vec2, f64), (along, deep): (Vec2, f64)) -> Option<[Point; 2]> {
    let sine = up.cross(along).abs();
    let q = along * (wide / sine) + up * (deep / sine);
    (sine > 0.5).then(|| [corner + mirrored(q, up), corner + mirrored(q, along)])
}

/// One of the two pieces. `folds` when its cloth is folded in, else it lies flat under the other one.
fn side(w: &Work<'_>, (t, given): (&Taken, &Given), (folds, label, flare): (bool, &'static str, f64), out: &mut Outcome) -> Res<()> {
    let mut e = Edge::clicked((t, given), End::Lower, w.on("other"))?;
    let (long, wide, slant) = (w.get("length"), w.get("width"), w.get("slant"));
    if long > e.length - 0.5 {
        return Err("The opening is longer than this seam".into());
    }
    if slant > long - 1.0 {
        return Err("The outer edge gets too short. Make the slant smaller".into());
    }
    let vent = w.count("way") == 0;
    let cut_off = vent && !mitred(w) && w.get("corner") > SAME;
    // A fold and a slanted corner need a straight seam, on both pieces.
    let straight = vent && (w.count("under") == 1 || cut_off) && !Edge::is_straight(&e.stretch(0.0, long)?);
    let flared = flare.abs() > SAME || straight;
    if flared {
        e = e.flared(long, flare)?;
    }
    let [low, own, _] = e.sides();
    let stop = e.at(long).0;
    let more = if w.on("closed") && vent { buttons(w, &e, (long, folds), out)? } else { vec![] };
    if folds && vent && w.count("facing") == 1 {
        let (strip, line) = strip(&e, (long, wide, slant), t.piece)?;
        out.parts.push(strip);
        out.say(label, e.length - long, Unit::Cm);
        let mut change = e.change(t.piece);
        change.lines = more;
        change.lines.push(drawn(line, "Ansatzlinie", Look::Plain));
        change.notches.push(stop);
        out.changes.push(change);
        return Ok(());
    }
    let mut edge = e.outset(0.0, long - slant, wide)?;
    let top = edge.nodes.last().ok_or(MOVE)?.p;
    if !folds && w.get("more") > SAME {
        let first = edge.nodes.first().ok_or(MOVE)?.p;
        edge = Line::polyline([first - e.neighbour() * w.get("more"), top]);
    }
    let doubled = !folds && w.count("under") == 1;
    let (seam, up) = (e.stretch(0.0, long)?, e.at(0.0).1);
    let mut bits: Vec<Bit> = vec![];
    let mut fold = vec![];
    // The hem, from its far end to the corner.
    let hem = || {
        if flared {
            let hem = seams(&e.line).into_iter().find(|s| s.end.distance(e.a) < 1e-6).ok_or(MOVE)?;
            return Edge::of(&e.line, &hem, true);
        }
        let hem = seams(&given.piece.outline)
            .into_iter()
            .enumerate()
            .find(|(i, s)| *i != t.seam && (s.start.distance(e.a) < 1e-6 || s.end.distance(e.a) < 1e-6))
            .map(|(_, s)| s)
            .ok_or(MOVE)?;
        Edge::of(&given.piece.outline, &hem, hem.end.distance(e.a) < 1e-6)
    };
    // Where the cloth of an under piece begins on the seam and below it, and its lowest place at the outer edge.
    let (mut begin, mut foot, mut lowest) = (0.0, vec![e.a], edge.nodes.first().ok_or(MOVE)?.p);
    if mitred(w) {
        let deep = w.get("hem");
        let h = hem()?;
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
        let beside = h.sides()[0].and_then(|i| if flared { e.from.get(i).copied().flatten() } else { Some(i) });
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
            fold.push(drawn(Line::polyline([e.a, corner]), FOLD, Look::Fold));
            foot = vec![turned, e.a];
            if doubled {
                lowest = meet((turned, on - turned), (corner, top - corner)).ok_or(MOVE)?;
                bits.push(bit(Line::polyline([turned, lowest]), None));
            } else {
                bits.push(bit(Line::polyline([turned, on]), None));
                bits.push(bit(Line::polyline([on, corner]), None));
            }
        }
    } else if !folds && cut_off {
        // The slanted corner goes on over the cloth that lies under the other piece.
        let h = hem()?;
        begin = w.get("corner");
        if begin > h.length - 1.0 || begin > long - slant - 1.0 {
            return Err("There is no room for a corner this big".into());
        }
        let (from, on, first) = (h.at(h.length - begin).0, e.at(begin).0, lowest);
        lowest = meet((on, on - from), (first, top - first)).filter(|p| (top - *p).dot(up) > 0.5).ok_or("There is no room for a corner this big")?;
        e.point(from)?;
        bits.push(bit(Line::polyline([from, lowest]), low));
        edge = Line::polyline([lowest, top]);
        foot = vec![on];
    } else if let Some(first) = edge.nodes.first() {
        bits.push(bit(Line::polyline([e.a, first.p]), low));
    }
    e.point(stop)?;
    if doubled {
        // Once more, mirrored at the outer edge, which becomes a fold.
        let mirror = Affine::reflect(lowest, top - lowest);
        let ends = Line::polyline(std::iter::once(lowest).chain(foot.iter().map(|p| mirror * *p)));
        bits.push(bit(ends, None));
        bits.push(bit(e.stretch(begin, long)?.turned(mirror), own));
        bits.push(bit(Line::polyline([mirror * stop, top]), None));
        fold.push(super::draw::fold(lowest, top));
    } else {
        bits.push(bit(edge, own));
    }
    bits.push(bit(Line::polyline([top, stop]), None));
    e.replace(way(bits))?;
    let mut change = if begin > SAME { super::fronts::changed(w, t, &e)? } else { e.change(t.piece) };
    change.lines = fold;
    change.lines.extend(more);
    if folds {
        change.lines.push(drawn(seam, FOLD, Look::Fold));
        // Where the slanted end lies once it is folded in, it is stitched down.
        if slant > SAME {
            let there = e.at(long - slant);
            let inside = there.0 + mirrored(top - there.0, there.1);
            change.lines.push(stitch(Line::polyline([stop, inside])));
        }
    } else {
        change.lines.push(drawn(if begin > SAME { e.stretch(begin, long)? } else { seam }, "Nahtlinie", Look::Plain));
    }
    change.notches.push(stop);
    out.say(label, e.length - long, Unit::Cm);
    out.changes.push(change);
    Ok(())
}

/// Where two lines meet, each given by a place on it and its direction.
fn meet((p, u): (Point, Vec2), (q, v): (Point, Vec2)) -> Option<Point> {
    let cross = u.cross(v);
    (cross.abs() > 1e-3 * u.hypot() * v.hypot()).then(|| p + u * ((q - p).cross(v) / cross))
}

/// The buttons on the under piece, or their holes on the upper one, which lie on them.
fn buttons(w: &Work<'_>, e: &Edge, (long, holes): (f64, bool), out: &mut Outcome) -> Res<Vec<Drawn>> {
    let (count, beside) = (w.count("buttons"), w.get("beside"));
    // The slanted corner goes on rising beyond the seam.
    let corner = if mitred(w) || w.get("corner") <= SAME { 0.0 } else { w.get("corner") + beside };
    let (low, high) = (corner + w.get("lowest"), long - w.get("highest"));
    if high < low || beside > w.get("width") - 0.2 {
        return Err("There is no room for these buttons".into());
    }
    let mut lines = vec![];
    for d in spaced(high, low, count) {
        let (p, along) = e.at(d);
        let off = e.out(along);
        if holes {
            lines.push(hole(p - off * beside, off, w.get("hole")));
        } else {
            lines.extend(button(p + off * beside, along));
        }
    }
    if holes && count > 1 {
        out.say("From button to button", (high - low) / (count - 1) as f64, Unit::Cm);
    }
    Ok(lines)
}

/// The facing of the upper piece as a strip of its own, and where its inner edge lies on the piece.
fn strip(e: &Edge, (long, wide, slant): (f64, f64, f64), piece: usize) -> Res<(Part, Line)> {
    let inner = e.inset(0.0, long - slant, wide)?;
    let (from, to) = (inner.nodes.first().ok_or(MOVE)?.p, inner.nodes.last().ok_or(MOVE)?.p);
    let stop = e.at(long).0;
    let own = e.sides()[1];
    let mut whole = e.clone();
    whole.point(from)?;
    let hem = whole.run(from, e.a)?;
    let (outline, seams) =
        around(vec![hem, bit(e.stretch(0.0, long)?, own), bit(Line::polyline([stop, to]), None), reversed(bit(inner.clone(), None))]);
    let mut part = Part::new("Beleg Schlitz", outline);
    part.from = Some((piece, seams));
    Ok((cut(part, 1, e.chord()), chain(&[inner, Line::polyline([to, stop])])))
}
