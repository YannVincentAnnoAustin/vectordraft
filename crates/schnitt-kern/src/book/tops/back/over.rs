//! A slanted seam that is not sewn shut: the upper part lies loose over the lower one, which goes on below it.

use kurbo::{Affine, Point, Vec2};

use super::cloth::{FACING, clipped, drawn, from_base, no_room};
use crate::book::darts::shared::{Base, ONE_TIP, Res, dart_near, kept, on_cloth, said};
use crate::book::details::draw::{STITCH, kind, same_piece};
use crate::book::{Ask, Field, Kind, Look, Outcome, Part, Pick, Unit, Work};
use crate::closed::open_darts;
use crate::collar::curve::ring;
use crate::cut::{Cut, Side};
use crate::lay_on::run::{between, bow_to, chain, cut, far_along, straight};
use crate::measure::length;
use crate::shape::{Line, Node, Piece, SAME, backwards};
use crate::split::{crossings, split};

const NO_EDGE: &str = "Click two places on the edge of one piece; the second one can be the point of a dart";
const WIDE: &str = "The cloth below the edge or the facing is too wide here";
/// A click this near to the point of a dart means it (cm).
const AT_TIP: f64 = 1.5;

pub fn kind_of() -> Kind {
    kind(
        ("overlapSeam", "Seam That Lies Over"),
        super::OVERLAID,
        "A straight seam divides the piece; one part lies loose on top like a flat fold, with a facing, and the other one goes on below it.",
        vec![
            Ask::one(Pick::Edge, "Where the seam begins on the edge"),
            Ask::one(Pick::Edge, "Where it ends: on the edge or at the point of a dart"),
            Ask::maybe(Pick::Edge, "Edge up to which the lower part goes on, for example on the shoulder"),
        ],
        vec![
            Field::cm("below", "Lower Part Goes On under the Edge by", 4.0, 0.5, 12.0),
            super::cloth::facing(3.0),
            Field::cm("roundEnd", "Both Run Out Round at the End over", 3.0, 0.5, 12.0),
            Field::cm("stitch", "Stitching beside the Edge, 0 for None", 2.0, 0.0, 10.0),
            Field::tick("swap", "The Other Part Lies on Top", false),
        ],
    )
}

/// One of the two parts: its outline from the end of the seam on to its start, and how it moved.
struct Half {
    rest: Line,
    by: Affine,
    inner: Vec<Line>,
}

/// The edge of a part from the end of the seam `s` to `e` on to its start again.
fn rest(outline: &Line, s: Point, e: Point) -> Res<Line> {
    let at = |p: Point| outline.nodes.iter().position(|n| n.p.distance(p) < 100.0 * SAME).ok_or(NO_EDGE);
    let (i, k, n) = (at(s)?, at(e)?, outline.nodes.len());
    if (i + 1) % n == k { Ok(between(outline, k, i)) } else { Ok(backwards(&between(outline, i, k))) }
}

/// The parts of an outline that passes the point `t` twice.
fn lobes(outline: &Line, t: Point) -> Option<[Line; 2]> {
    let at: Vec<usize> = (0..outline.nodes.len()).filter(|i| outline.nodes.get(*i).is_some_and(|n| n.p.distance(t) < 1e-6)).collect();
    let [a, b] = at.as_slice() else { return None };
    let part = |i: usize, k: usize| {
        let open = between(outline, i, k);
        crate::lay_on::run::close(&[&open])
    };
    Some([part(*a, *b), part(*b, *a)])
}

/// The two parts, and where the seam begins on each. Where several darts end at the seam's end, the one that
/// goes on from it divides the parts, the other one is closed.
fn divided(piece: &Piece, s: Point, e: Point) -> Res<[Half; 2]> {
    let darts: Vec<_> = open_darts(&piece.outline).into_iter().filter(|d| d.tip.distance(e) < ONE_TIP).collect();
    if darts.len() < 2 {
        let halves = split(piece, &straight(s, e), 0.05).map_err(said)?;
        let one = |h: &crate::split::Half| {
            Ok::<_, String>(Half { rest: rest(&h.piece.outline, s, e)?, by: Affine::IDENTITY, inner: h.piece.inner.clone() })
        };
        return Ok([one(&halves[0])?, one(&halves[1])?]);
    }
    if darts.len() > 2 {
        return Err("Three darts end at this point: close one of them first".into());
    }
    let plan = Cut::plan(piece, s, e, 0.05).map_err(said)?;
    let on = |d: &crate::closed::OpenDart| (d.ends[0].midpoint(d.ends[1]) - e).normalize().dot((e - s).normalize());
    let away = darts.iter().min_by(|a, b| on(a).total_cmp(&on(b))).ok_or(NO_EDGE)?;
    // The side whose turning closes that dart.
    let shut = |side: Side| {
        let angle = plan.dart(side)?.angle;
        let moved = plan.motion(side, angle);
        let close = |a: usize, b: usize| Some((moved * *away.ends.get(a)?).distance(*away.ends.get(b)?) < 0.06);
        (close(0, 1)? || close(1, 0)?).then_some((side, angle))
    };
    let (side, angle) = shut(Side::A).or_else(|| shut(Side::B)).ok_or("The second dart at this point can't be closed: close it first")?;
    let made = plan.turn(side, angle);
    let by = made.by;
    let there = by * s;
    let parts = lobes(&made.outline, e).ok_or(NO_EDGE)?;
    let inner: Vec<Line> = made.inner.iter().filter(|l| l.from.is_some()).map(|l| l.line.clone()).collect();
    let one = |l: &Line| {
        let moved = l.nodes.iter().any(|n| n.p.distance(there) < 1e-6);
        let start = if moved { there } else { s };
        let by = if moved { by } else { Affine::IDENTITY };
        Ok::<_, String>(Half { rest: rest(l, start, e)?, by, inner: inner.iter().flat_map(|i| on_cloth(i, l)).collect() })
    };
    Ok([one(&parts[0])?, one(&parts[1])?])
}

/// A line `wide` beside the seam from `s` to `e`, to the side of `n`, that runs out round to its end. It begins on
/// `on`, which leads away from `s`: that way, and the line from there on.
fn beside(on: &Line, (s, e): (Point, Point), n: Vec2, wide: f64, round: f64) -> Res<(Line, Line)> {
    const HANDLE: f64 = 0.552_284_75;
    let d = (e - s).normalize();
    let round = round.min(0.7 * s.distance(e));
    let q = e - d * round + n * wide;
    let end = Line { nodes: vec![Node::new(q, q, q + d * (HANDLE * round)), Node::new(e, e + n * (HANDLE * wide), e)], closed: false };
    let line = chain(&[&straight(q - d * (s.distance(e) + 40.0), q), &end]);
    let first = crossings(on, &line).into_iter().filter(|p| p.distance(e) > 0.01).map(|p| far_along(on, p)).min_by(f64::total_cmp).ok_or(WIDE)?;
    from_place(on, first, &line)
}

fn from_place(on: &Line, cm: f64, line: &Line) -> Res<(Line, Line)> {
    let [head, _] = cut(on, cm).ok_or(WIDE)?;
    let p = crate::lay_on::run::end(&head);
    let [_, own] = cut(line, far_along(line, p)).ok_or(WIDE)?;
    Ok((head, own))
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let (Some((a, _)), Some((b, _))) = (w.taken(0), w.taken(1)) else { return Err(no_room()) };
    same_piece(a, b).map_err(|_| NO_EDGE)?;
    let base = Base::new(w, a.piece, &[])?;
    let outline = &base.piece.outline;
    let tip = |p: Point| dart_near(&base.piece, p).ok().map(|d| d.tip).filter(|t| t.distance(p) < AT_TIP);
    let edge = |p: Point| outline.nearest(p).map(|n| n.p).ok_or(NO_EDGE);
    // Clicked from the dart to the edge it is the same seam.
    let (s, e) = match (tip(a.at), tip(b.at)) {
        (_, Some(t)) => (edge(a.at)?, t),
        (Some(t), None) => (edge(b.at)?, t),
        _ => (edge(a.at)?, edge(b.at)?),
    };
    if s.distance(e) < 4.0 {
        return Err("The seam is too short: click two places farther apart".into());
    }
    let [one, two] = divided(&base.piece, s, e)?;
    let up = base.given.up.unwrap_or(Vec2::new(0.0, -1.0));
    // Where they came from: the part that turned may lie higher only because of that.
    let high = |x: &Half| x.rest.nodes.iter().map(|n| (x.by.inverse() * n.p).to_vec2().dot(up)).fold(f64::NEG_INFINITY, f64::max);
    let (top, low) = if (high(&one) > high(&two)) == w.on("swap") { (two, one) } else { (one, two) };
    let d = (e - s).normalize();
    let side = Vec2::new(-d.y, d.x);
    // To the side where the upper part lies, as the piece was.
    let area = |r: &Line| crate::lay_on::run::close(&[r]).signed_area();
    let n = if area(&top.rest) > 0.0 { side } else { -side };
    let away = backwards(&top.rest.turned(top.by.inverse()));
    let round = w.get("roundEnd");
    let (first, under) = match w.taken(2) {
        Some((c, _)) => {
            same_piece(a, c).map_err(|_| NO_EDGE)?;
            let cm = far_along(&away, away.nearest(c.at).ok_or(NO_EDGE)?.p);
            let [head, _] = cut(&away, cm).filter(|_| cm > 0.5).ok_or("Click the part that lies on top, beside the start of the seam")?;
            let p = crate::lay_on::run::end(&head);
            let bow = 0.04 * p.distance(e) * if n.dot(side) > 0.0 { 1.0 } else { -1.0 };
            (head, bow_to(p, e, (e - p).normalize() - 0.3 * n, bow))
        }
        None => beside(&away, (s, e), n, w.get("below"), round)?,
    };
    let seam = straight(s, e);
    let mut out = Outcome::default();
    let back = [low.by.inverse(), top.by.inverse(), Affine::IDENTITY];
    let grain = -up;
    let turn = |by: Affine, v: Vec2| by * v.to_point() - by * Point::ZERO;
    // The upper part ends at the seam.
    let own = seam.turned(top.by);
    let upper = ring(&[&own, &top.rest]);
    let mut p = from_base(&base, "Obere Lage", upper.clone(), top.inner.iter().cloned().map(kept).collect(), &back[1..], grain);
    p.notches.push(e);
    out.parts.push(p);
    let lower = ring(&[&first.turned(low.by), &under.turned(low.by), &low.rest]);
    let mut lines: Vec<_> = low.inner.iter().cloned().map(kept).collect();
    lines.extend(on_cloth(&seam.turned(low.by), &lower).into_iter().map(|l| drawn(l, "Anlegelinie", Look::Plain)));
    let by = w.get("stitch");
    if by > SAME && (w.taken(2).is_some() || by < w.get("below") - 0.1) {
        let line = straight(s - d * 40.0 + n * by, e + d * 40.0 + n * by).turned(low.by);
        lines.extend(clipped_near(&lower, &line, low.by * s.midpoint(e)).map(|l| drawn(l, STITCH, Look::Help)));
    }
    let mut p = from_base(&base, "Untere Lage", lower, lines, &[back[0], Affine::IDENTITY], grain);
    p.notches.extend([low.by * s, e]);
    out.parts.push(p);
    let wide = w.get("facing");
    if wide > SAME {
        let away = backwards(&top.rest);
        let (head, inner) = beside(&away, (top.by * s, e), turn(top.by, n), wide, round)?;
        let line = ring(&[&head, &inner, &backwards(&own)]);
        out.parts.push(facing(&base, line, &back[1..], grain));
        out.say("Edge of the facing", length(&own), Unit::Cm);
    }
    out.say("Edge of the part on top", length(&own), Unit::Cm);
    out.say("The same edge as marked on the part below", length(&seam), Unit::Cm);
    out.notes.push("Face the edge of the part on top, lay it on the marked line and sew both parts together only at the ends");
    out.notes.push("Smooth the neighbouring seam where the seam ends, with both parts laid on each other");
    Ok(out)
}

fn facing(base: &Base<'_>, line: Line, back: &[Affine], grain: Vec2) -> Part {
    from_base(base, FACING, line, vec![], back, grain)
}

/// The part of `line` on the piece that is nearest to `p`.
fn clipped_near(outline: &Line, line: &Line, p: Point) -> Option<Line> {
    let whole = length(line);
    // Clipping looks around the middle of the line: move that to the place.
    let at = far_along(line, p);
    let reach = at.min(whole - at);
    clipped(outline, &crate::lay_on::run::part(line, at - reach, at + reach)?)
}
