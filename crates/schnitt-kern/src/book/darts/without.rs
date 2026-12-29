//! The back without its waist dart: its width is laid over from the armhole to the waist, or taken off at the side.

use kurbo::{Affine, ParamCurve, ParamCurveNearest, Point, Vec2};

use super::super::{Ask, Change, Field, Inner, Kind, NO_ROOM, Outcome, Pick, Unit, Work};
use super::shared::{Base, REACH, Res, centre, dart_near, origins, said};
use crate::closed::{OpenDart, open_darts};
use crate::lay_on::run::{at, between, far_along, solve};
use crate::measure::{directions, length, seam_line, seams};
use crate::shape::{Line, Node, Piece, crosses_itself, inside};
use crate::split::{crossings, meetings, moved};
use crate::spread::{Opening, SpreadLine, spread};

pub const KEY: &str = "noWaistDart";

const FROM: &[(&str, &str)] = &[("straight", "Straight Up to the Armhole"), ("slanted", "Slanted, from Where the Dart Was")];
const WAIST: &str = "Click the dart at the waist of the back first";
const ARMHOLE: &str = "Click the armhole as the second place";
const SHORT: &str = "The waist has no room below this place: choose the slanted way";

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Back without a Waist Dart",
        chapter: super::MOVES,
        about: "For a back that ends at the waist: its dart is closed from the waist up to the armhole, or taken off at the side; the waist stays as wide.",
        asks: vec![Ask::one(Pick::Edge, "Waist dart"), Ask::one(Pick::Edge, "Notch or place at the armhole")],
        fields: vec![Field::choice("way", "Close It", FROM), Field::number("share", "Closed to the Armhole", Unit::Percent, 100.0, 0.0, 100.0)],
    }
}

/// The outline with cloth in the dart, and the corners that count on it.
struct Filled {
    line: Line,
    /// The waist at the centre and at the side, and the upper end of the side seam.
    corners: [Point; 3],
}

fn node_at(line: &Line, p: Point) -> Option<usize> {
    let far = |i: &usize| line.nodes.get(*i).map_or(f64::INFINITY, |n| n.p.distance(p));
    (0..line.nodes.len()).min_by(|a, b| far(a).total_cmp(&far(b))).filter(|i| far(i) < 1e-3)
}

fn filled(outline: &Line, dart: &OpenDart, others: &[OpenDart]) -> Option<Filled> {
    let n = outline.nodes.len();
    let (a, b, t) = (node_at(outline, dart.ends[0])?, node_at(outline, dart.ends[1])?, node_at(outline, dart.tip)?);
    // Along the outline the tip lies between the ends of the mouth.
    let (a, b) = if (t + n - a) % n < (b + n - a) % n { (a, b) } else { (b, a) };
    let mut line = outline.clone();
    line.start_at(b);
    line.nodes.truncate((a + n - b) % n + 1);
    line.nodes.last_mut().into_iter().for_each(|n| *n = n.without_out());
    line.nodes.first_mut().into_iter().for_each(|n| *n = n.without_in());
    let all = seams(&line);
    // The ends and tips of darts are no corners of the waist.
    let own: Vec<Point> = others.iter().chain([dart]).flat_map(|d| [d.ends[0], d.tip, d.ends[1]]).collect();
    let corner = |i: &usize| {
        let p = line.nodes.get(*i).map(|n| n.p).unwrap_or_default();
        own.iter().all(|q| q.distance(p) > 1e-4) && all.iter().any(|s| s.from == *i)
    };
    let count = line.nodes.len();
    let (after, before) = ((1..count).find(corner)?, (1..count).rev().find(corner)?);
    let (beyond, ahead) = (all.iter().find(|s| s.from == after)?, all.iter().find(|s| s.to == before)?);
    // One of the two seams beside the waist is the centre.
    let (mid, _) = centre(&line)?;
    let far = |s| seam_line(&line, s).nearest(mid).map_or(f64::INFINITY, |n| n.distance);
    let corners = if far(beyond) < far(ahead) { [beyond.start, ahead.end, ahead.start] } else { [ahead.end, beyond.start, beyond.end] };
    Some(Filled { line, corners })
}

/// The points from `a` to `b` the way that does not pass `not`, by their numbers, and whether that is along the outline.
fn way(outline: &Line, a: Point, b: Point, not: Point) -> Option<(usize, usize, bool)> {
    let (i, k, x) = (node_at(outline, a)?, node_at(outline, b)?, node_at(outline, not)?);
    let n = outline.nodes.len();
    let on = (x + n - i) % n > (k + n - i) % n;
    Some(if on { (i, k, true) } else { (k, i, false) })
}

fn stretch(outline: &Line, a: Point, b: Point, not: Point) -> Res<Line> {
    way(outline, a, b, not).map(|(i, k, _)| between(outline, i, k)).ok_or_else(|| NO_ROOM.into())
}

/// The edge from `a` to `b` as one curve that keeps its directions at both ends.
fn one_curve(outline: &Line, a: Point, b: Point, not: Point) -> Option<Line> {
    let (i, k, _) = way(outline, a, b, not)?;
    let run = between(outline, i, k);
    let last = run.nodes.len().checked_sub(1)?;
    let (out, into) = (directions(&run, 0).1?, directions(&run, last).0?);
    let mut line = outline.clone();
    let steps = (k + line.nodes.len() - i) % line.nodes.len();
    line.start_at(i);
    line.nodes.drain(1..steps);
    let third = line.nodes.first()?.p.distance(line.nodes.get(1)?.p) / 3.0;
    line.nodes.first_mut().into_iter().for_each(|n| n.h_out = n.p + out.normalize() * third);
    line.nodes.get_mut(1).into_iter().for_each(|n| n.h_in = n.p - into.normalize() * third);
    Some(line)
}

/// The edge runs through its point at `p` without a bend.
fn without_kink(line: &mut Line, p: Point) {
    let Some(i) = node_at(line, p) else { return };
    let (Some(into), Some(out)) = directions(line, i) else { return };
    let n = line.nodes.len();
    let far = |k: usize| line.nodes.get(k % n).map_or(0.0, |q| q.p.distance(p) / 3.0);
    let (before, after) = (far(i + n - 1), far(i + 1));
    let v = (into.normalize() + out.normalize()).normalize();
    if let Some(k) = line.nodes.get_mut(i).filter(|_| v.is_finite()) {
        let long = |h: Point, or: f64| if h == k.p { or } else { h.distance(k.p) };
        let (one, two) = (long(k.h_in, before), long(k.h_out, after));
        *k = Node { h_in: k.p - v * one, h_out: k.p + v * two, smooth: true, ..*k };
    }
}

/// `line` with its side seam from `low` to `above` turned by `turn` about its upper end; the waist ends where it ends now.
fn side_turned(line: &Line, [c, low, above]: [Point; 3], turn: Affine) -> Option<Line> {
    let (i, k, _) = way(line, low, above, c)?;
    let n = line.nodes.len();
    let steps = (k + n - i) % n;
    let mut out = line.clone();
    for s in 0..=steps {
        let node = out.nodes.get_mut((i + s) % n)?;
        let (was, new) = (*node, node.turned(turn));
        // The handles beyond the ends belong to the waist and to the armhole.
        let shift = moved(was, new.p);
        *node = Node { h_in: if s == 0 { shift.h_in } else { new.h_in }, h_out: if s == steps { shift.h_out } else { new.h_out }, ..new };
    }
    Some(out)
}

/// The piece with `by` closed between the waist and the armhole, and `off` taken off at the side.
struct Made {
    outline: Line,
    waist: f64,
    armhole: f64,
    parts: Vec<(Line, Affine)>,
    inner: Vec<SpreadLine>,
    side: Affine,
}

struct Plan<'a> {
    f: &'a Filled,
    inner: Vec<Line>,
    /// Where it is closed: at the waist and at the armhole.
    ends: [Point; 2],
    hold: Point,
    /// The other end of the armhole.
    top: Point,
    /// The stretches of the waist that are drawn anew: that of the old dart and the one that is closed, from corner to corner.
    curves: Vec<[Point; 2]>,
}

impl Plan<'_> {
    fn made(&self, by: f64, off: f64) -> Res<Made> {
        let [c, s, u] = self.f.corners;
        let v = s - u;
        let inwards = (c - s).dot(Vec2::new(-v.y, v.x)).signum();
        let side = Affine::rotate_about(inwards * 2.0 * (0.5 * off / v.hypot()).clamp(-0.5, 0.5).asin(), u);
        let outline = side_turned(&self.f.line, self.f.corners, side).ok_or(NO_ROOM)?;
        let [from, to] = self.ends;
        let piece = Piece { outline, inner: self.inner.clone() };
        let (mut outline, parts, inner) = if by.abs() > 1e-6 {
            let made =
                spread(&piece, &[Opening { start: from, end: to, at_start: -by, at_end: 0.0 }], Some(self.hold), false, REACH).map_err(said)?;
            (made.outline, made.parts, made.inner)
        } else {
            let all = piece.inner.iter().enumerate().map(|(from, l)| SpreadLine { line: l.clone(), from, divided: false, part: 0 }).collect();
            (piece.outline.clone(), vec![(piece.outline.clone(), Affine::IDENTITY)], all)
        };
        let go = |p: Point| {
            let far = |l: &Line| l.nearest(p).map_or(f64::INFINITY, |n| n.distance);
            parts.iter().min_by(|a, b| far(&a.0).total_cmp(&far(&b.0))).map_or(p, |(_, m)| *m * p)
        };
        let [c, s, u] = [c, side * s, u].map(go);
        for ends in &self.curves {
            // The side seam was turned before.
            let [a, b] = ends.map(|p| if p == self.f.corners[1] { s } else { go(p) });
            outline = one_curve(&outline, a, b, u).ok_or(NO_ROOM)?;
        }
        if by.abs() > 1e-6 && to.distance(self.f.corners[2]) > 0.1 {
            without_kink(&mut outline, go(to));
        }
        let (waist, armhole) = (length(&stretch(&outline, c, s, u)?), length(&stretch(&outline, u, go(self.top), s)?));
        Ok(Made { outline, waist, armhole, parts, inner, side })
    }
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let ((t, _), (e, given)) = w.taken(0).zip(w.taken(1)).ok_or(NO_ROOM)?;
    let base = Base::new(w, t.piece, &[])?;
    if e.piece != base.index {
        return Err("Click two places on the same piece".into());
    }
    let old = &base.piece.outline;
    let dart = dart_near(&base.piece, t.at)?;
    let others: Vec<OpenDart> = open_darts(old).into_iter().filter(|d| *d != dart).collect();
    let f = filled(old, &dart, &others).ok_or(WAIST)?;
    let [c, s, u] = f.corners;
    let to = f.line.nearest(e.at).ok_or(NO_ROOM)?.p;
    let to = f.line.nodes.iter().map(|n| n.p).find(|p| p.distance(to) < 0.1).unwrap_or(to);
    // The armhole begins where the side seam ends.
    let all = seams(&f.line);
    let hole = all.iter().filter(|x| x.start.distance(u).min(x.end.distance(u)) < 1e-6 && x.start.distance(s).min(x.end.distance(s)) > 1e-6);
    let hole = hole.map(|x| seam_line(&f.line, x)).find(|l| l.nearest(to).is_some_and(|n| n.distance < 0.1)).ok_or(ARMHOLE)?;
    let ends = [hole.nodes.first(), hole.nodes.last()].map(|n| n.map(|n| n.p).unwrap_or_default());
    let top = if ends[0].distance(u) < 1e-6 { ends[1] } else { ends[0] };
    if to.distance(top) < 1.0 {
        return Err(ARMHOLE.into());
    }
    let waist = stretch(&f.line, c, s, u)?;
    let from = if w.count("way") == 1 {
        dart.ends[0].midpoint(dart.ends[1])
    } else {
        let down = given.up.map(|up| -up).or_else(|| centre(old).map(|c| c.1)).ok_or(NO_ROOM)?.normalize();
        crossings(&Line::polyline([to - down * 200.0, to + down * 200.0]), &waist).first().copied().ok_or(SHORT)?
    };
    if from.distance(s).min(from.distance(c)) < 0.5 {
        return Err(SHORT.into());
    }
    let (mouth, share) = (dart.mouth(), 0.01 * w.get("share"));
    let own: Vec<Inner> = base.inner(old);
    let from = at(&waist, far_along(&waist, from)).unwrap_or(from);
    // The waist is drawn anew up to its ends or to the next dart.
    let mut marks: Vec<Point> = others.iter().flat_map(|d| d.ends).filter(|p| waist.nearest(*p).is_some_and(|n| n.distance < 1e-3)).collect();
    marks.extend([c, s]);
    let around = |p: Point| {
        let x = far_along(&waist, p);
        let off = |q: &Point| far_along(&waist, *q) - x;
        let nearest = |sign: f64| marks.iter().copied().filter(|q| sign * off(q) > 0.0).min_by(|a, b| off(a).abs().total_cmp(&off(b).abs()));
        Some([nearest(-1.0)?, nearest(1.0)?])
    };
    let mut curves: Vec<[Point; 2]> = [dart.ends[0].midpoint(dart.ends[1]), from].into_iter().filter_map(around).collect();
    curves.dedup();
    let plan =
        Plan { f: &f, inner: own.iter().map(|i| i.line.clone()).collect(), ends: [from, to], hold: centre(old).ok_or(NO_ROOM)?.0, top, curves };
    // Evening out makes the waist a little longer or shorter; what is taken makes that good.
    let aim = length(&waist) - mouth;
    let made = |more: f64| plan.made(share * (mouth + more), (1.0 - share) * (mouth + more));
    let more = solve(|k| made(k).ok().map(|m| m.waist - aim), 0.0, 0.1, [-0.5 * mouth, 1.5]).ok_or(NO_ROOM)?;
    let m = made(more)?;
    if crosses_itself(&m.outline) {
        return Err(NO_ROOM.into());
    }
    let legs: f64 = others
        .iter()
        .filter(|d| waist.nearest(d.tip).is_some_and(|n| n.distance < 0.1))
        .map(|d| d.tip.distance(d.ends[0]) + d.tip.distance(d.ends[1]))
        .sum();
    let mut out = Outcome::default();
    for (label, value) in [
        ("Width of the old dart", mouth),
        ("Closed to the armhole", share * (mouth + more)),
        ("Taken off at the side", (1.0 - share) * (mouth + more)),
        ("Waist before, with the dart sewn", aim - legs),
        ("Waist", m.waist - legs),
        ("Armhole before", length(&hole)),
        ("Armhole", m.armhole),
    ] {
        out.say(label, value, Unit::Cm);
    }
    out.changes.push(changed(&base, &dart, &m, &own));
    out.notes.push("Compare the side seam with that of the front, and even out the waist across it");
    if mouth > 3.0 && share > 0.5 {
        out.notes.push("The dart is deep: close only a part of it to the armhole and take the rest off at the side");
    }
    Ok(out)
}

fn changed(base: &Base<'_>, dart: &OpenDart, m: &Made, own: &[Inner]) -> Change {
    let ways: Vec<Affine> = m.parts.iter().map(|(_, by)| by.inverse()).collect();
    let back = |p: Point| ways.iter().flat_map(|by| [*by * p, m.side.inverse() * (*by * p)]).collect::<Vec<_>>();
    let edge = &base.given.piece.outline;
    let mut segments = origins(&m.outline, edge, &back);
    // What was drawn anew takes the place of the nearest edge that is no leg of the dart.
    let leg = |p: Point| {
        let on = |e: Point| p.distance(e) + p.distance(dart.tip) < e.distance(dart.tip) + 0.02 && p.distance(e) > 0.1;
        dart.ends.into_iter().any(on)
    };
    let free: Vec<_> = (0..edge.segments()).filter_map(|i| Some((i, edge.segment(i)?))).filter(|(_, s)| !leg(s.eval(0.5))).collect();
    for (i, to) in segments.iter_mut().enumerate().filter(|(_, s)| s.is_none()) {
        let middle = back(m.outline.segment(i).map_or(Point::ZERO, |s| s.eval(0.5)));
        let far = |s: &kurbo::CubicBez| middle.iter().map(|p| s.nearest(*p, 1e-6).distance_sq).fold(f64::INFINITY, f64::min);
        *to = free.iter().min_by(|a, b| far(&a.1).total_cmp(&far(&b.1))).map(|f| f.0);
    }
    // What was taken off at the side is cut off the lines, too.
    let area = m.outline.to_path();
    let kept = |l: &SpreadLine| {
        let from = own.get(l.from)?;
        let parts = crate::cut::divide_at(&l.line, &meetings(&l.line, &m.outline));
        let divided = from.divided || l.divided || parts.len() > 1;
        let on = |p: &Line| at(p, 0.5 * length(p)).is_some_and(|q| inside(&area, q) || m.outline.nearest(q).is_some_and(|n| n.distance < 0.02));
        Some(parts.into_iter().filter(on).map(|line| Inner { line, from: from.from, divided }).collect::<Vec<_>>())
    };
    Change {
        piece: base.index,
        segments,
        inner: Some(m.inner.iter().filter_map(kept).flatten().collect()),
        moved: m.parts.iter().filter(|(_, by)| *by != Affine::IDENTITY).map(|(l, by)| (l.turned(*by), *by)).collect(),
        outline: Some(m.outline.clone()),
        ..Change::default()
    }
}
