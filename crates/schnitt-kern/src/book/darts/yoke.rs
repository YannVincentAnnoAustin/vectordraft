//! Yokes at the waist: the darts that run through the yoke close, those above and below stay.

use kurbo::{Affine, ParamCurve, Point};

use super::super::{Outcome, Part, Unit, Work};
use super::draw::{lines, opened_wedges};
use super::shared::{Base, REACH, Res, centre, kept, length_on, on_cloth, said, stays};
use crate::closed::{Join, Side, joined};
use crate::shape::{Line, Piece, crosses_itself};
use crate::smooth::{ROUNDNESS, Way, one_line};
use crate::split::{Dart, darts, split, trimmed};

/// A part of a yoke, and how it moved.
struct Part2 {
    piece: Piece,
    by: Affine,
}

/// `outline` with one curve in place of the two edges that meet at `p`, or at a step there up to `gap` wide.
pub fn evened(outline: &Line, p: Point, gap: f64) -> Line {
    let n = outline.nodes.len();
    let near = (0..n).min_by(|a, b| {
        let far = |i: &usize| outline.nodes.get(*i).map_or(f64::INFINITY, |k| k.p.distance(p));
        far(a).total_cmp(&far(b))
    });
    let Some(i) = near else { return outline.clone() };
    // Over a step the edge beyond it is meant.
    let step = |i: usize| outline.segment(i % n).is_some_and(|s| s.p0.distance(s.p3) < gap);
    let before = if step(i + n - 1) { i + n - 2 } else { i + n - 1 };
    let after = if step(i) { i + 1 } else { i };
    let made = one_line(outline, before % n, after % n, Some(Way::Along), ROUNDNESS);
    made.ok().filter(|m| !crosses_itself(&m.line)).map_or_else(|| outline.clone(), |m| m.line)
}

/// The yoke between two lines, with the darts drawn through it closed.
pub fn waist(w: &Work<'_>) -> Res<Outcome> {
    let (t, _) = w.taken(0).ok_or(super::super::NO_ROOM)?;
    let drawn = lines(w, 1);
    let base = Base::new(w, t.piece, &drawn)?;
    let mut parts = vec![base.piece.outline.clone()];
    for line in &drawn {
        let found = parts.iter().enumerate().find_map(|(i, p)| trimmed(p, line, REACH).map(|l| (i, l)));
        let (i, line) = found.ok_or("The lines must run over the piece from edge to edge")?;
        let piece = Piece { outline: parts.swap_remove(i), inner: vec![] };
        parts.extend(split(&piece, &line, REACH).map_err(said)?.map(|h| h.piece.outline));
    }
    // The yoke is the part both lines bound; with one line it is the part through which a dart runs.
    let on = |p: &Line, l: &Line| l.iter_segments().filter(|s| p.nearest(s.eval(0.5)).is_some_and(|n| n.distance < REACH)).count() > 0;
    let all: Vec<Dart> = darts(&base.piece);
    let crossed = |p: &Line| all.iter().filter(|d| halves_of(p, d).is_some()).count();
    let yoke = parts.iter().position(|p| drawn.len() > 1 && drawn.iter().all(|l| on(p, l)) && crossed(p) > 0);
    let yoke = yoke.or_else(|| parts.iter().position(|p| crossed(p) > 0));
    let outline = parts.swap_remove(yoke.ok_or("No drawn dart runs through the yoke from edge to edge")?);
    let before: f64 = drawn.iter().map(|l| length_on(&outline, l, &stays)).sum();
    let mut out = Outcome::default();
    let (made, taken) = closed_yoke(&base, &outline, &all, w.on("round"))?;
    let mut part = Part::new("Passe", made.outline).upright();
    part.lines = made.inner.into_iter().map(kept).collect();
    part.count = 0;
    out.parts.push(part);
    for p in parts {
        let (p, _) = opened_wedges(&base, &p);
        let up = super::shared::middle(&p).y < super::shared::middle(&outline).y;
        let lines = base.lines_on(&p);
        out.parts.push(base.part(if up { "Teil oben" } else { "Teil unten" }, p, lines, &stays));
    }
    out.say("Edges of the yoke before", before, Unit::Cm);
    out.say("Taken out by the darts", taken, Unit::Cm);
    out.say("Darts closed", crossed(&outline) as f64, Unit::Count);
    out.notes.push("Lay the yoke at the parts above and below: its edges are evened out where the darts were");
    Ok(out)
}

/// The legs of `dart` over `yoke` from edge to edge, straightened, if it runs all through.
fn halves_of(yoke: &Line, dart: &Dart) -> Option<[Line; 2]> {
    let straight = |l: &Line| {
        let on = trimmed(yoke, l, 1e-3)?;
        let (a, b) = (on.nodes.first()?.p, on.nodes.last()?.p);
        (yoke.nearest(a)?.distance < 1e-2 && yoke.nearest(b)?.distance < 1e-2).then(|| Line::polyline([a, b]))
    };
    let [a, b] = &dart.legs;
    let (a, b) = (straight(a)?, straight(b)?);
    // Both from the same side of the yoke.
    let ends = |l: &Line| Some((l.nodes.first()?.p, l.nodes.last()?.p));
    let ((p, q), (r, s)) = (ends(&a)?, ends(&b)?);
    Some([a, if p.distance(r) + q.distance(s) <= p.distance(s) + q.distance(r) { b } else { crate::shape::backwards(&b) }])
}

/// The yoke without the cloth of the darts that run through it, and what they took of its edges.
fn closed_yoke(base: &Base<'_>, outline: &Line, all: &[Dart], round: bool) -> Res<(Piece, f64)> {
    let inner = base.piece.inner.iter().filter(|l| {
        // The legs themselves are gone.
        let leg = |d: &Dart| d.legs.iter().any(|g| l.iter_segments().all(|s| g.nearest(s.eval(0.5)).is_some_and(|n| n.distance < 0.02)));
        !all.iter().any(leg)
    });
    let whole = Piece { outline: outline.clone(), inner: inner.flat_map(|l| on_cloth(l, outline)).collect() };
    let stay = centre(&base.piece.outline).map(|(p, _)| p);
    let mut parts = vec![Part2 { piece: whole, by: Affine::IDENTITY }];
    let mut joins = vec![];
    let mut taken = 0.0;
    for d in all {
        let Some(legs) = halves_of(outline, d) else { continue };
        let on = |p: &Part2| {
            let mid = legs.each_ref().map(|l| l.segment(0).map_or(Point::ZERO, |s| s.p0.midpoint(s.p3)));
            mid.iter().all(|m| crate::shape::inside(&p.piece.outline.to_path(), *m))
        };
        let i = parts.iter().position(on).ok_or("The darts in the yoke cross each other")?;
        let part = parts.remove(i);
        let cut = |l: &Line| split(&part.piece, l, 1e-2).map_err(said);
        let (one, two) = (cut(&legs[0])?, cut(&legs[1])?);
        let other = |l: &Line| l.segment(0).map_or(Point::ZERO, |s| s.p0.midpoint(s.p3));
        let without =
            |halves: [crate::split::Half; 2], p: Point| halves.into_iter().map(|h| h.piece).find(|h| !crate::shape::inside(&h.outline.to_path(), p));
        let (a, b) = (without(one, other(&legs[1])), without(two, other(&legs[0])));
        let (Some(a), Some(b)) = (a, b) else { return Err(super::super::NO_ROOM.into()) };
        let ends = |l: &Line| [l.nodes.first(), l.nodes.last()].map(|n| n.map_or(Point::ZERO, |n| n.p));
        let (p, q) = (ends(&legs[0]), ends(&legs[1]));
        taken += p[0].distance(q[0]) + p[1].distance(q[1]);
        joins.push((p, q));
        parts.push(Part2 { piece: a, by: part.by });
        parts.push(Part2 { piece: b, by: part.by });
    }
    // The part at the centre stays, the others are laid at it one after the other.
    let near = |p: &Part2| stay.and_then(|s| p.piece.outline.nearest(s)).map_or(f64::INFINITY, |n| n.distance);
    parts.sort_by(|a, b| near(a).total_cmp(&near(b)));
    let pieces: Vec<Piece> = parts.into_iter().map(|p| p.piece).collect();
    let holds = |ends: &[Point; 2]| {
        let on = |p: &Piece| ends.iter().all(|e| p.outline.nodes.iter().any(|n| n.p.distance(*e) < 1e-2));
        pieces.iter().position(on).map(|piece| Side { piece, ends: *ends })
    };
    let joins: Vec<Join> = joins.iter().filter_map(|(p, q)| Some(Join { a: holds(p)?, b: holds(q)?, slide: 0.0 })).collect();
    let laid = joined(&pieces, &joins, 1e-2).map_err(said)?;
    let mut made = laid.whole().map_err(said)?;
    if round {
        for j in &joins {
            for e in j.a.ends {
                let at = laid.pieces.get(j.a.piece).map_or(e, |l| l.by * e);
                made.outline = evened(&made.outline, at, 1.0);
            }
        }
    }
    if crosses_itself(&made.outline) {
        return Err(super::super::NO_ROOM.into());
    }
    Ok((made, taken))
}
