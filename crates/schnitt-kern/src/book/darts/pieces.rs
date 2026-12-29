//! Two pieces laid together at a seam: as one, to draw on, or to give one of them a strip of the other.

use kurbo::{Affine, ParamCurve, Point, Vec2};

use super::super::clicks::seam_of;
use super::super::{Change, Drawn, Look, Outcome, Unit, Work};
use super::draw::lines;
use super::help::ways;
use super::shared::{Base, REACH, Res, kept, length_on, replaced_segments, said, stays};
use super::strip::{Slant, evened, slid};
use crate::closed::{Join, Joined, Side, joined};
use crate::measure::{Seam, length, place_on, seam_line};
use crate::shape::{Line, Node, Piece, backwards, crosses_itself, inside};
use crate::split::{moved, split, trimmed};

/// Seams that differ by more than this don't fit (cm).
const FITS: f64 = 0.1;

/// The two clicked seams with their pieces.
struct Pair<'a> {
    bases: [Base<'a>; 2],
    seams: [Seam; 2],
}

fn pair<'a>(w: &Work<'a>) -> Res<Pair<'a>> {
    let one = |i: usize| {
        let (t, given) = w.taken(i).ok_or(super::super::NO_ROOM)?;
        let s = seam_of(t, given).ok_or(super::super::NO_ROOM)?;
        Ok::<_, String>((Base::new(w, t.piece, &[])?, s))
    };
    let ((a, s), (b, t)) = (one(0)?, one(1)?);
    if a.index == b.index {
        return Err("Click a seam on each of two pieces".into());
    }
    Ok(Pair { bases: [a, b], seams: [s, t] })
}

impl Pair<'_> {
    /// The ends of both seams, those that meet in the same order: upper on upper, and with level seams so that
    /// neither piece has to be turned over. `other` takes them the other way.
    fn joins(&self, other: bool, slide: f64) -> Join {
        let [s, t] = self.seams;
        let level = |s: &Seam| (s.end.y - s.start.y).abs() < 0.2 * s.start.distance(s.end);
        let upper = |s: &Seam| if s.start.y <= s.end.y { [s.start, s.end] } else { [s.end, s.start] };
        let turns = self.bases.each_ref().map(|b| b.piece.outline.signed_area() > 0.0);
        let (a, mut b) = if level(&s) && level(&t) {
            // Along both outlines the same way round, the seams run against each other.
            ([s.start, s.end], if turns[0] == turns[1] { [t.end, t.start] } else { [t.start, t.end] })
        } else {
            (upper(&s), upper(&t))
        };
        if other {
            b.swap(0, 1);
        }
        Join { a: Side { piece: 0, ends: a }, b: Side { piece: 1, ends: b }, slide }
    }

    fn laid(&self, w: &Work<'_>) -> Res<Joined> {
        let pieces = self.bases.each_ref().map(|b| b.piece.clone());
        joined(&pieces, &[self.joins(w.on("other"), w.get("slide"))], REACH).map_err(said)
    }

    fn told(&self, out: &mut Outcome, laid: &Joined) {
        out.say("Seam of the first piece", self.seams[0].length, Unit::Cm);
        out.say("Seam of the second piece", self.seams[1].length, Unit::Cm);
        if laid.pieces.iter().any(|p| p.longer.abs() > FITS) {
            out.notes.push("The two seams are not equally long: check what is eased in, or whether a dart lies in one of them");
        }
        if laid.pieces.iter().any(|p| p.apart > FITS) {
            out.notes.push("The two seams are curved differently: there is a gap between the pieces, or they lie on each other");
        }
    }
}

fn whole(laid: &Joined) -> Res<Piece> {
    let made = laid.whole().map_err(said)?;
    if crosses_itself(&made.outline) { Err("The pieces lie on each other like this".into()) } else { Ok(made) }
}

/// Two pieces as one.
pub fn together(w: &Work<'_>) -> Res<Outcome> {
    let pair = pair(w)?;
    let laid = pair.laid(w)?;
    let made = whole(&laid)?;
    let mut out = Outcome::default();
    pair.told(&mut out, &laid);
    let mut part = pair.bases[0].part("Teil zusammengelegt", made.outline, made.inner.into_iter().map(kept).collect(), &stays);
    if w.on("line") {
        let [s, _] = pair.seams;
        part.lines.push(Drawn { line: seam_line(&pair.bases[0].given.piece.outline, &s), name: "Naht zusammengelegt", look: Look::Help });
    }
    out.parts.push(part);
    Ok(out)
}

/// Lines drawn on two pieces laid together, on each of the two.
pub fn lines_back(w: &Work<'_>) -> Res<Outcome> {
    let pair = pair(w)?;
    let laid = pair.laid(w)?;
    let (_, help) = w.taken(2).ok_or(super::super::NO_ROOM)?;
    let plan = whole(&laid)?.outline;
    let lies = ways(&plan, &help.piece.outline).into_iter().next().filter(|l| l.points >= 4);
    let back = lies.ok_or("This is not the piece that these two make. Lay them together with the same values")?.by.inverse();
    let drawn: Vec<Line> = lines(w, 3).iter().map(|l| l.turned(back)).collect();
    let mut out = Outcome::default();
    let mut long = 0.0;
    for (base, lines) in pair.bases.iter().zip(laid.open(&drawn)) {
        if lines.is_empty() {
            continue;
        }
        long += lines.iter().map(|d| length(&d.line)).sum::<f64>();
        let lines = lines.into_iter().map(|d| Drawn { line: d.line, name: "Linie", look: Look::Plain }).collect();
        out.changes.push(Change { piece: base.index, lines, ..Change::default() });
    }
    if out.changes.is_empty() {
        return Err("These lines lie on neither of the two pieces".into());
    }
    out.say("Lines as drawn", drawn.iter().map(length).sum(), Unit::Cm);
    out.say("Lines on both pieces", long, Unit::Cm);
    Ok(out)
}

/// A seam moved: one piece gives the other a strip.
pub fn side_seam(w: &Work<'_>) -> Res<Outcome> {
    let pair = pair(w)?;
    let slanted = w.on("slanted");
    let (top, low) = (w.get("by"), if slanted { w.get("low") } else { w.get("by") });
    let by = if top.abs() < 1e-6 { low } else { top };
    if by.abs() < 1e-6 {
        return Err("Set how far the seam moves".into());
    }
    if top * low < 0.0 {
        return Err("The seam has to move the same way at both ends".into());
    }
    // More than 0 the first piece gets wider.
    let (gets, gives) = if by > 0.0 { (0, 1) } else { (1, 0) };
    let join = pair.joins(false, 0.0);
    let (to, from) = if by > 0.0 { (join.a, join.b) } else { (join.b, join.a) };
    let [winner, loser] = [gets, gives].map(|i: usize| pair.bases.get(i));
    let (Some(winner), Some(loser), Some(seam)) = (winner, loser, pair.seams.get(gives)) else { return Err(super::super::NO_ROOM.into()) };
    let outline = &loser.piece.outline;
    let line = seam_line(outline, seam);
    let v = (seam.end - seam.start).normalize();
    let n = Vec2::new(-v.y, v.x);
    let n = if inside(&outline.to_path(), place_on(outline, seam, 0.5 * seam.length) + n * 0.1) { n } else { -n };
    let up = loser.given.up.unwrap_or(Vec2::new(0.0, -1.0));
    let cut = if slanted {
        slid(&line, &Slant { n, up, top: top.abs(), low: low.abs(), even: w.get("even") })
    } else {
        line.turned(Affine::translate(n * by.abs()))
    };
    // As far on as it takes to reach the armhole and the hem, but not over the armhole once more.
    let cut = (1..=30).find_map(|k| trimmed(outline, &longer(&cut, f64::from(k)), 1e-3)).ok_or("The seam can't be moved so far")?;
    let halves = split(&Piece { outline: outline.clone(), inner: vec![] }, &cut, 1e-3).map_err(said)?.map(|h| h.piece.outline);
    let has = |h: &Line| from.ends.iter().all(|e| h.nodes.iter().any(|n| n.p.distance(*e) < 1e-6));
    let [strip, rest] = if has(&halves[0]) {
        halves
    } else {
        let [a, b] = halves;
        [b, a]
    };
    let pieces = [Piece { outline: winner.piece.outline.clone(), inner: vec![] }, Piece { outline: strip, inner: vec![] }];
    let joins = [Join { a: Side { piece: 0, ends: to.ends }, b: Side { piece: 1, ends: from.ends }, slide: 0.0 }];
    let laid = joined(&pieces, &joins, REACH).map_err(said)?;
    let mut made = whole(&laid)?.outline;
    let [there, laid_by] = [0, 1].map(|i| laid.pieces.get(i).map_or(Affine::IDENTITY, |p| p.by));
    let mut edge = cut.turned(laid_by);
    let mut out = Outcome::default();
    // Shaped seams don't lie on each other: the new one takes the shape of the old seam there, not that of
    // the strip, which bends the other way.
    let own = pair.seams.get(gets).map(|s| seam_line(&winner.piece.outline, s).turned(there));
    let new = own.and_then(|own| shaped(&own, &edge, &line.turned(laid_by), slanted));
    if let Some((new, whole)) = new.and_then(|new| Some((exchanged(&made, &edge, &new)?, new))) {
        (made, edge) = (new, whole);
        out.say("Seam of the first piece", pair.seams[0].length, Unit::Cm);
        out.say("Seam of the second piece", pair.seams[1].length, Unit::Cm);
    } else {
        pair.told(&mut out, &laid);
    }
    if slanted {
        let up = winner.given.up.unwrap_or(Vec2::new(0.0, -1.0));
        evened(&mut made, &mut edge, up, length_on(&rest, &cut, &stays));
    }
    if crosses_itself(&made) {
        return Err("The seam can't be moved so far".into());
    }
    let new = [length_on(&made, &edge, &stays), length_on(&rest, &cut, &stays)];
    out.say("New seam of the piece that got wider", new[0], Unit::Cm);
    out.say("New seam of the other piece", new[1], Unit::Cm);
    if (new[0] - new[1]).abs() > FITS {
        out.notes.push("The new seams are not equally long: make them equal before you sew");
    }
    for (base, new) in [(winner, made), (loser, rest)] {
        out.changes.push(Change {
            piece: base.index,
            segments: replaced_segments(&new, &base.given.piece.outline),
            inner: Some(base.inner(&new)),
            outline: Some(new),
            ..Change::default()
        });
    }
    Ok(out)
}

/// The seam `own` moved out to where `edge` is, when it is bent otherwise than the seam `other` that lies on it.
fn shaped(own: &Line, edge: &Line, other: &Line, slanted: bool) -> Option<Line> {
    let ends = |l: &Line| Some((l.nodes.first()?.p, l.nodes.last()?.p));
    let bent = |p: Point| other.nearest(p).is_some_and(|n| n.distance > FITS);
    if !own.iter_segments().any(|s| bent(s.eval(0.5))) {
        return None;
    }
    let (a, b) = ends(edge)?;
    let (p, q) = ends(own)?;
    let own = if p.distance(a) + q.distance(b) <= p.distance(b) + q.distance(a) { own.clone() } else { backwards(own) };
    if slanted {
        // Every place as far as the ends say.
        let (whole, from, to) = (length(&own), a - p, b - q);
        let off = |p: Point| from.lerp(to, crate::lay_on::run::far_along(&own, p) / whole);
        let mut out = own.clone();
        for n in &mut out.nodes {
            let by = off(n.p);
            *n = moved(*n, n.p + by);
        }
        return Some(out);
    }
    let v = (b - a).normalize();
    let off = a.midpoint(b) - p.midpoint(q);
    let mut out = own.turned(Affine::translate(off - v * off.dot(v)));
    let last = out.nodes.len().checked_sub(1)?;
    for (i, to) in [(0, a), (last, b)] {
        let n = out.nodes.get_mut(i)?;
        *n = moved(*n, to);
    }
    Some(out)
}

/// `outline` with the stretch that `edge` runs along replaced by `new`, which has the same ends.
fn exchanged(outline: &Line, edge: &Line, new: &Line) -> Option<Line> {
    let n = outline.nodes.len();
    let index = |p: Point| (0..n).find(|i| outline.nodes.get(*i).is_some_and(|k| k.p.distance(p) < 1e-4));
    let (a, b) = (index(edge.nodes.first()?.p)?, index(edge.nodes.last()?.p)?);
    let along = |i: usize| outline.segment(i).and_then(|s| edge.nearest(s.eval(0.5))).is_some_and(|q| q.distance < 1e-3);
    let (a, b, new) = if along(a) { (a, b, new.clone()) } else { (b, a, backwards(new)) };
    if !along(a) {
        return None;
    }
    let mut nodes = new.nodes;
    nodes.first_mut()?.h_in = outline.nodes.get(a)?.h_in;
    nodes.last_mut()?.h_out = outline.nodes.get(b)?.h_out;
    nodes.extend((1..(a + n - b) % n).filter_map(|k| outline.nodes.get((b + k) % n)));
    Some(Line { nodes, closed: true })
}

/// `line` led on straight at both ends.
fn longer(line: &Line, by: f64) -> Line {
    let mut out = line.clone();
    let last = out.nodes.len().saturating_sub(1);
    let (a, b) = (crate::measure::directions(line, 0).1, crate::measure::directions(line, last).0);
    if let (Some(a), Some(b), Some(first), Some(end)) = (a, b, line.nodes.first(), line.nodes.last()) {
        out.nodes.first_mut().into_iter().for_each(|n| *n = n.without_in());
        out.nodes.last_mut().into_iter().for_each(|n| *n = n.without_out());
        out.nodes.insert(0, Node::corner(first.p - a * by));
        out.nodes.push(Node::corner(end.p + b * by));
    }
    out
}

/// The outer part of a piece cut off along a straight line and moved along it.
pub fn shift(w: &Work<'_>) -> Res<Outcome> {
    let (t, _) = w.taken(0).ok_or(super::super::NO_ROOM)?;
    let drawn = lines(w, 1);
    let base = Base::new(w, t.piece, &drawn)?;
    let piece = Piece { outline: base.piece.outline.clone(), inner: base.inner(&base.piece.outline).into_iter().map(|i| i.line).collect() };
    let line = drawn.first().ok_or(super::super::NO_ROOM)?;
    let cut = trimmed(&piece.outline, line, REACH).ok_or("The line must run over the piece from edge to edge")?;
    let (Some(a), Some(b)) = (cut.nodes.first().map(|n| n.p), cut.nodes.last().map(|n| n.p)) else { return Err(super::super::NO_ROOM.into()) };
    if length(&cut) - a.distance(b) > 0.01 {
        return Err("Only along a straight line can the part be moved".into());
    }
    let cut = Line::polyline(if a.y > b.y { [b, a] } else { [a, b] });
    let (top, low) = if a.y > b.y { (b, a) } else { (a, b) };
    let up = (top - low).normalize() * w.get("by");
    let halves = split(&piece, &cut, REACH).map_err(said)?;
    let middle = super::shared::centre(&piece.outline).map(|(p, _)| p);
    let first_stays = middle.is_some_and(|p| inside(&halves[0].piece.outline.to_path(), p));
    let [one, two] = halves.map(|h| h.piece);
    let (stay, goes) = if first_stays { (one, two) } else { (two, one) };
    let ends = |h: &Piece| [top, low].map(|p| h.outline.nearest(p).map_or(p, |n| n.p));
    let join = Join { a: Side { piece: 0, ends: ends(&stay) }, b: Side { piece: 1, ends: ends(&goes) }, slide: -w.get("by") };
    let laid = joined(&[stay, goes.clone()], &[join], REACH).map_err(said)?;
    let mut made = whole(&laid)?.outline;
    if w.on("round") {
        for p in [top, low] {
            made = super::yoke::evened(&made, p + 0.5 * up, up.hypot() + 0.5);
        }
    }
    let by = Affine::translate(up);
    let mut out = Outcome::default();
    let segments = super::shared::origins(&made, &base.given.piece.outline, &|p| vec![p, p - up]);
    let line_on = |p: Point| inside(&goes.outline.to_path(), p);
    let mut inner = vec![];
    for i in base.inner(&base.piece.outline) {
        let parts = crate::cut::divide_at(&i.line, &crate::split::meetings(&i.line, &goes.outline));
        let divided = parts.len() > 1;
        for l in parts {
            let on = l.iter_segments().next().is_some_and(|s| line_on(kurbo::ParamCurve::eval(&s, 0.5)));
            inner.push(super::super::Inner { line: if on { l.turned(by) } else { l }, from: i.from, divided: i.divided || divided });
        }
    }
    out.changes.push(Change {
        piece: base.index,
        segments,
        inner: Some(inner),
        moved: vec![(goes.outline.turned(by), by)],
        outline: Some(made),
        ..Change::default()
    });
    out.notes.push("Do the same with the other piece, by the same measure");
    Ok(out)
}
