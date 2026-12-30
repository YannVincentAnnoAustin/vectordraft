//! Facings along seams, over the shoulder, and all in one for neck and armhole.

use kurbo::{Affine, ParamCurve, Point, Vec2};

use super::{length_from, notches_on, on_piece, piece_of, seam_at, segments_of};
use crate::book::details::draw::rounded;
use crate::book::details::edge::{Edge, bit, reversed};
use crate::book::{Drawn, Look, NO_ROOM, Outcome, Part, Unit, Work};
use crate::closed::{Join, Side, joined};
use crate::facing::{Facing, FacingError, comes_from, facing, part_with, run_through};
use crate::made::curve::chain;
use crate::made::lining::{beside_line, between, longer, meeting};
use crate::measure::{Seam, length, place_on, seam_line, seams};
use crate::over::Seams;
use crate::shape::{Line, Node, Piece, crosses_itself, inside};
use crate::split::{crossings, split};

const DART: &str = "A dart is in the way. Close it or move it away first";

/// The seams `of` in the order in which they follow each other.
fn run_of(of: &[usize], n: usize) -> Result<Vec<usize>, String> {
    let mut of = of.to_vec();
    of.sort_unstable();
    of.dedup();
    let apart = "These seams must follow each other";
    let start = of.iter().find(|s| !of.contains(&((**s + n - 1) % n))).ok_or("Leave at least one seam without a facing")?;
    let run: Vec<usize> = (0..of.len()).map(|k| (start + k) % n).collect();
    if run.iter().all(|i| of.contains(i)) { Ok(run) } else { Err(apart.into()) }
}

const REACHES: &str = "The part for the pocket does not fit on the facing here";

/// One facing `width` wide along the seams `of`, which follow each other.
pub(super) fn strip_of(piece: &Piece, of: &[usize], width: f64) -> Result<Facing, String> {
    let outline = &piece.outline;
    let all = seams(outline);
    let run = run_of(of, all.len().max(1))?;
    if let [one] = run.as_slice() {
        return facing(piece, *one, width).map_err(|e| e.to_string());
    }
    let wide = || FacingError::TooWide.to_string();
    let chain: Vec<Seam> = run.iter().filter_map(|i| all.get(*i).copied()).collect();
    let sense = outline.signed_area().signum();
    let lines: Vec<Line> = chain.iter().map(|s| beside_line(&seam_line(outline, s), -width * sense)).collect::<Option<_>>().ok_or_else(wide)?;
    let meets: Vec<Option<Point>> =
        lines.windows(2).zip(&chain).map(|(l, s)| l.first().zip(l.get(1)).and_then(|(a, b)| meeting(a, b, s.end))).collect();
    let mut nodes: Vec<Node> = vec![];
    for (i, line) in lines.iter().enumerate() {
        let from = i.checked_sub(1).and_then(|k| meets.get(k).copied().flatten());
        let part = between(line, from, meets.get(i).copied().flatten()).ok_or_else(wide)?;
        let mut rest = part.nodes.as_slice();
        if let (Some(last), Some(first)) = (nodes.last_mut(), rest.first())
            && last.p.distance(first.p) < 1e-3
        {
            last.h_out = if first.h_out == first.p { last.p } else { first.h_out };
            rest = rest.get(1..).unwrap_or(&[]);
        }
        nodes.extend_from_slice(rest);
    }
    let edge = Line { nodes, closed: false };
    let path = outline.to_path();
    let on = edge.iter_segments().map(|c| c.eval(0.5)).find(|p| inside(&path, *p)).ok_or_else(wide)?;
    let trimmed = run_through(outline, &longer(&edge), on).ok_or_else(wide)?;
    let first = chain.first().ok_or_else(wide)?;
    let made = part_with(piece, &trimmed, place_on(outline, first, 0.5 * first.length)).map_err(|e| e.to_string())?;
    let own: Vec<usize> = chain.iter().flat_map(|s| segments_of(outline, s)).collect();
    let long: f64 = chain.iter().map(|s| s.length).sum();
    if (length_from(&made.piece.outline, &made.segments, &own) - long).abs() > 1e-3 || crosses_itself(&made.piece.outline) {
        return Err(wide());
    }
    if has_leg(outline, &made.segments) {
        return Err(DART.into());
    }
    Ok(made)
}

fn has_leg(outline: &Line, segments: &[Option<usize>]) -> bool {
    let at = Seams::of(outline);
    let legs: Vec<usize> = at.all.iter().enumerate().filter(|(i, _)| at.is_leg(*i)).flat_map(|(_, s)| segments_of(outline, s)).collect();
    segments.iter().flatten().any(|s| legs.contains(s))
}

/// The facing as a new part, with the seams `own` of the piece measured on both.
fn finished(w: &Work<'_>, piece: usize, made: Facing, own: &[usize], name: &str) -> Result<Outcome, String> {
    let given = piece_of(w, piece)?;
    let mut old = vec![];
    let mut long = 0.0;
    for i in own {
        let s = seam_at(&given.piece, *i)?;
        old.extend(segments_of(&given.piece.outline, &s));
        long += s.length;
    }
    let mut out = Outcome::default();
    out.say("Seams on the piece", long, Unit::Cm);
    out.say("The same seams on the facing", length_from(&made.piece.outline, &made.segments, &old), Unit::Cm);
    let mut part = Part::new(name, made.piece.outline);
    part.lines = made.piece.inner.into_iter().map(|line| Drawn { line, name: "Hilfslinie", look: Look::Plain }).collect();
    part.notches = notches_on(&given.notches, &part.outline);
    part.from = Some((piece, made.segments));
    out.parts.push(part.upright());
    Ok(out)
}

pub(super) fn along(w: &Work<'_>) -> Result<Outcome, String> {
    let piece = w.all(0).first().ok_or(NO_ROOM)?.piece;
    let of = on_piece(w, 0, piece)?;
    let fold = on_piece(w, 1, piece)?.first().copied();
    let given = piece_of(w, piece)?;
    let mut made = strip_of(&given.piece, &of, w.get("width"))?;
    if w.on("pocket") {
        made = with_pocket(w, &given.piece, &of, made)?;
    }
    let mut out = finished(w, piece, made, &of, "Beleg")?;
    if let (Some(i), Some(part)) = (fold, out.parts.first_mut()) {
        let s = seam_at(&given.piece, i)?;
        let on = segments_of(&given.piece.outline, &s);
        if !part.from.as_ref().is_some_and(|f| f.1.iter().flatten().any(|k| on.contains(k))) {
            return Err("The fold does not reach the facing".into());
        }
        part.fold = true;
        part.grain = part.grain.map(|(p, _)| (p, (s.end - s.start).normalize()));
    }
    if w.on("pocket") {
        out.notes.push("Cut the lining away where the facing gets wider. Both edges must fit");
    }
    Ok(out)
}

/// The facing `made` with a part of its inner edge moved farther in, to carry an inner pocket.
fn with_pocket(w: &Work<'_>, piece: &Piece, of: &[usize], made: Facing) -> Result<Facing, String> {
    let outline = &piece.outline;
    let all = seams(outline);
    let long = of.iter().filter_map(|i| all.get(*i)).max_by(|a, b| a.length.total_cmp(&b.length)).ok_or(NO_ROOM)?;
    let e = Edge::of(outline, long, long.start.y <= long.end.y)?;
    let (begin, high) = (w.get("begin"), w.get("high"));
    if begin + high > e.length {
        return Err(REACHES.into());
    }
    let inner = |d: f64| {
        let (p, along) = e.at(d);
        (p - e.out(along) * w.get("width"), -e.out(along) * w.get("reach"))
    };
    let ((a, by), (b, by_b)) = (inner(begin), inner(begin + high));
    let (c, d) = (a + by, b + by_b);
    let region = outline.to_path();
    if w.count("shape") == 3 {
        return across(w, piece, made, inner, (begin, begin + high));
    }
    let mut b = b;
    let way = match w.count("shape") {
        4 => {
            // Below it, half as deep or so, a step.
            let low = begin + high + w.get("stepHigh");
            if low > e.length || w.get("stepReach") > w.get("reach") - 0.2 {
                return Err(REACHES.into());
            }
            let share = w.get("stepReach") / w.get("reach");
            let (foot, by_foot) = inner(low);
            let on = b + by_b * share;
            b = foot;
            Line::polyline([a, c, d, on, foot + by_foot * share, foot])
        }
        1 => Line::polyline([a, c.midpoint(d), b]),
        0 => Line::polyline([a, c, d, b]),
        _ => {
            // Two quarter circles, or a bow where it is lower than twice as deep.
            let bow = Vec2::new(0.55, 0.55);
            let tip = c.midpoint(d);
            let half = (d - c) * 0.5;
            Line {
                nodes: vec![
                    Node::new(a, a, a + by * bow.x),
                    Node::new(tip, tip - half * bow.y, tip + half * bow.y),
                    Node::new(b, b + by_b * bow.x, b),
                ],
                closed: false,
            }
        }
    };
    if way.nodes.iter().skip(1).take(way.nodes.len().saturating_sub(2)).any(|n| !inside(&region, n.p)) {
        return Err(REACHES.into());
    }
    let new = &made.piece.outline;
    let first = seams(new).into_iter().next().ok_or(NO_ROOM)?;
    let mut f = Edge::of(new, &first, true)?;
    f.from = made.segments.clone();
    f.point(a).and_then(|_| f.point(b)).map_err(|_| REACHES)?;
    let (forth, back) = (f.run(a, b)?.0, f.run(b, a)?.0);
    let way = bit(way, None);
    f.replace(if length(&forth) < length(&back) { way } else { reversed(way) })?;
    Ok(Facing { segments: f.from, piece: Piece { outline: f.line, inner: made.piece.inner }, from: made.from })
}

/// The facing with a part for the pocket that reaches as far as the piece itself, from `begin` to `end` along the
/// front. `inner` is the inner edge there and the way into the piece; below, the part runs out in a curve.
fn across(w: &Work<'_>, piece: &Piece, made: Facing, inner: impl Fn(f64) -> (Point, Vec2), (begin, end): (f64, f64)) -> Result<Facing, String> {
    const ARC: f64 = 0.55;
    let outline = &piece.outline;
    let bow = w.get("curve").max(0.01);
    let small = (0.3 * bow).min(begin);
    // From the inner edge, `off` farther along the front, into the way across to the edge of the piece.
    let side = |cm: f64, off: f64| -> Option<(Line, Point)> {
        let ((p, by), (from, _)) = (inner(cm), inner(cm + off));
        let to = by.normalize();
        let ray = Line::polyline([p, p + to * 300.0]);
        let hit = crossings(&ray, outline).into_iter().filter(|q| q.distance(p) > 0.5).min_by(|x, y| x.distance(p).total_cmp(&y.distance(p)))?;
        let turn = p + to * off.abs();
        if hit.distance(p) < off.abs() + 0.3 {
            return None;
        }
        let nodes = vec![
            Node::new(from, from, from.lerp(p, ARC)),
            Node { smooth: true, ..Node::new(turn, turn.lerp(p, ARC), turn) },
            Node::corner((hit.x, hit.y)),
        ];
        Some((Line { nodes, closed: false }, hit))
    };
    let ((up, p), (low, q)) = side(begin, -small).zip(side(end, bow)).ok_or(REACHES)?;
    let first = seams(outline).into_iter().next().ok_or(NO_ROOM)?;
    let mut old = Edge::of(outline, &first, true)?;
    old.point(p).and_then(|_| old.point(q)).map_err(|_| REACHES)?;
    let (forth, back) = (old.run(p, q)?, old.run(q, p)?);
    let edge = if length(&forth.0) < length(&back.0) { forth } else { reversed(back) };
    if has_leg(outline, &edge.1) {
        return Err(DART.into());
    }
    let ends = [&up, &low].map(|l| l.nodes.first().map_or(p, |n| n.p));
    let new = crate::book::details::edge::way(vec![bit(up, None), edge, reversed(bit(low, None))]);
    let fresh = &made.piece.outline;
    let first = seams(fresh).into_iter().next().ok_or(NO_ROOM)?;
    let mut f = Edge::of(fresh, &first, true)?;
    f.from = made.segments.clone();
    let [a, b] = ends;
    f.point(a).and_then(|_| f.point(b)).map_err(|_| REACHES)?;
    let (forth, back) = (f.run(a, b)?.0, f.run(b, a)?.0);
    f.replace(if length(&forth) < length(&back) { new } else { reversed(new) })?;
    if crosses_itself(&f.line) {
        return Err(REACHES.into());
    }
    Ok(Facing { segments: f.from, piece: Piece { outline: f.line, inner: made.piece.inner }, from: made.from })
}

/// The place `cm` along seam `s` of `outline`, counted from its end at `corner`, and the way square into the piece.
fn down(outline: &Line, s: &Seam, corner: Point, cm: f64) -> Result<(Point, Vec2), String> {
    if cm >= s.length - 0.1 {
        return Err(FacingError::TooWide.to_string());
    }
    let from_start = s.start.distance(corner) < s.end.distance(corner);
    let at = |d: f64| place_on(outline, s, if from_start { d } else { s.length - d });
    let p = at(cm);
    let way = (at(cm + 0.05) - at(cm - 0.05)).normalize();
    let square = Vec2::new(-way.y, way.x);
    let path = outline.to_path();
    Ok((p, if inside(&path, p + square * 0.05) { square } else { -square }))
}

pub(super) fn all_in_one(w: &Work<'_>) -> Result<Outcome, String> {
    let (neck, given) = w.taken(0).ok_or(NO_ROOM)?;
    let armhole = w.all(1).first().ok_or(NO_ROOM)?;
    if armhole.piece != neck.piece {
        return Err("Neck and armhole must be on the same piece".into());
    }
    let outline = &given.piece.outline;
    let all = seams(outline);
    let n = all.len().max(1);
    // The shoulder lies between them.
    let step = [1, n - 1].into_iter().find(|d| (neck.seam + 2 * d) % n == armhole.seam && n > 4);
    let step = step.ok_or(if crate::closed::open_darts(outline).is_empty() {
        "Between neck and armhole there must be exactly the shoulder seam"
    } else {
        "A dart lies in the shoulder. Move it to another place first"
    })?;
    let at = |i: usize| all.get(i % n).copied().ok_or_else(|| NO_ROOM.to_owned());
    let (neck_seam, shoulder, arm) = (at(neck.seam)?, at(neck.seam + step)?, at(armhole.seam)?);
    let (centre, side) = (at(neck.seam + n - step)?, at(armhole.seam + step)?);
    let shared = |a: &Seam, b: &Seam| if a.start.distance(b.start) < 1e-6 || a.start.distance(b.end) < 1e-6 { a.start } else { a.end };
    let own = [neck.seam, armhole.seam, (neck.seam + step) % n];
    if w.count("form") == 1 {
        let made = even(&given.piece, [&neck_seam, &shoulder, &arm], (w.get("even"), w.get("round")))?;
        if has_leg(outline, &made.segments) {
            return Err(DART.into());
        }
        let mut out = finished(w, neck.piece, made, &own, "Beleg Halsloch und Armloch")?;
        if let Some(p) = out.parts.first_mut() {
            p.grain = p.grain.map(|(at, _)| (at, (centre.end - centre.start).normalize()));
        }
        return Ok(out);
    }
    let (a, into_a) = down(outline, &centre, shared(&centre, &neck_seam), w.get("centreDepth"))?;
    let (b, into_b) = down(outline, &side, shared(&side, &arm), w.get("sideDepth"))?;
    let chord = a.distance(b);
    let line = Line { nodes: vec![Node::new(a, a, a + into_a * (0.5 * chord)), Node::new(b, b + into_b * (0.3 * chord), b)], closed: false };
    let halves = split(&given.piece, &line, 0.01).map_err(|_| "The facing's edge leaves the piece. Change the depths")?;
    let middle = place_on(outline, &shoulder, 0.5 * shoulder.length);
    let half = halves.into_iter().find(|h| h.piece.outline.nearest(middle).is_some_and(|p| p.distance < 1e-3)).ok_or(NO_ROOM)?;
    let segments = comes_from(&half.piece.outline, outline);
    if has_leg(outline, &segments) {
        return Err(DART.into());
    }
    let made = Facing { piece: half.piece, from: half.from, segments };
    let mut out = finished(w, neck.piece, made, &own, "Beleg Halsloch und Armloch")?;
    // The centre gives the grain.
    if let Some(p) = out.parts.first_mut() {
        p.grain = p.grain.map(|(at, _)| (at, (centre.end - centre.start).normalize()));
    }
    out.notes.push("If the centre is a fold, cut the facing on the fold too.");
    Ok(out)
}

/// The facing that is `wide` all along the neck and the armhole, both edges joined in a bow below the shoulder.
fn even(piece: &Piece, [neck, shoulder, arm]: [&Seam; 3], (wide, bow): (f64, f64)) -> Result<Facing, String> {
    let outline = &piece.outline;
    let sense = outline.signed_area().signum();
    let too_wide = || FacingError::TooWide.to_string();
    let edge = |s: &Seam| beside_line(&seam_line(outline, s), -wide * sense).map(|l| longer(&l)).ok_or_else(too_wide);
    let (a, b) = (edge(neck)?, edge(arm)?);
    let top = place_on(outline, shoulder, 0.5 * shoulder.length);
    let path = outline.to_path();
    let meet = crossings(&a, &b).into_iter().filter(|p| inside(&path, *p)).max_by(|p, q| p.distance(top).total_cmp(&q.distance(top)));
    let meet = meet.ok_or("The shoulder is too wide for this. Take a facing along each edge")?;
    // Each edge from the side away from the shoulder up to where they meet.
    let half = |line: &Line, s: &Seam| -> Option<Line> {
        let mut line = line.clone();
        let at = line.nearest(meet)?;
        let i = line.insert(at.seg, at.t)?;
        let starts_at_shoulder = s.start.distance(top) < s.end.distance(top);
        let nodes = if starts_at_shoulder {
            line.nodes.get(i..)?.iter().rev().map(|n| Node { h_in: n.h_out, h_out: n.h_in, ..*n }).collect()
        } else {
            line.nodes.get(..=i)?.to_vec()
        };
        Some(Line { nodes, closed: false })
    };
    let (one, two) = half(&a, neck).zip(half(&b, arm)).ok_or_else(too_wide)?;
    let whole = chain(&[one, crate::shape::backwards(&two)]);
    let on = run_through(outline, &whole, meet).ok_or_else(too_wide)?;
    let made = part_with(piece, &on, top).map_err(|e| e.to_string())?;
    let (line, segments) = if bow > 0.01 { rounded((made.piece.outline, made.segments), &[meet], bow)? } else { (made.piece.outline, made.segments) };
    Ok(Facing { piece: Piece { outline: line, inner: made.piece.inner }, segments, from: made.from })
}

/// The shoulder beside the neck: the shorter of the two seams next to it. Also the seam on the other side.
fn shoulder_of(piece: &Piece, neck: usize) -> Result<(Seam, Seam, Seam), String> {
    let all = seams(&piece.outline);
    let n = all.len().max(1);
    let at = |i: usize| all.get(i % n).copied().ok_or_else(|| NO_ROOM.to_owned());
    let (before, after) = (at(neck + n - 1)?, at(neck + 1)?);
    let (shoulder, centre) = if before.length < after.length { (before, after) } else { (after, before) };
    Ok((at(neck)?, shoulder, centre))
}

/// The facing of one neck, with the two ends of its shoulder edge: at the neck, and inside.
struct Half {
    facing: Facing,
    ends: [Point; 2],
    neck: Line,
    centre: Vec2,
    shoulder: f64,
}

fn half(w: &Work<'_>, ask: usize) -> Result<(usize, Half), String> {
    let (t, given) = w.taken(ask).ok_or(NO_ROOM)?;
    let (neck, shoulder, centre) = shoulder_of(&given.piece, t.seam)?;
    let made = facing(&given.piece, t.seam, w.get("width")).map_err(|e| e.to_string())?;
    let outline = &given.piece.outline;
    let shared = if neck.start.distance(shoulder.start) < 1e-6 || neck.start.distance(shoulder.end) < 1e-6 { neck.start } else { neck.end };
    let on = segments_of(outline, &shoulder);
    let new = &made.piece.outline;
    let mine = made.segments.iter().enumerate().filter(|(_, s)| s.is_some_and(|s| on.contains(&s)));
    let points = mine.clone().filter_map(|(i, _)| new.segment(i)).flat_map(|c| [c.p0, c.p3]);
    let inner = points.max_by(|a, b| a.distance(shared).total_cmp(&b.distance(shared))).ok_or_else(|| FacingError::TooWide.to_string())?;
    let long = mine.map(|(i, _)| crate::measure::segment_length(new, i)).sum();
    let way = (centre.end - centre.start).normalize();
    Ok((t.piece, Half { ends: [shared, inner], neck: seam_line(outline, &neck), centre: way, shoulder: long, facing: made }))
}

pub(super) fn shoulder(w: &Work<'_>) -> Result<Outcome, String> {
    let (front, one) = half(w, 0)?;
    let (back, two) = half(w, 1)?;
    if front == back {
        return Err("Front and back must be two pieces".into());
    }
    let join = Join { a: Side { piece: 0, ends: two.ends }, b: Side { piece: 1, ends: one.ends }, slide: 0.0 };
    // The back stays as it lies, and the front is laid to it.
    let laid = joined(&[two.facing.piece.clone(), one.facing.piece.clone()], &[join], 0.05).map_err(|e| e.to_string())?;
    let whole = laid.whole().map_err(|e| e.to_string())?;
    if crosses_itself(&whole.outline) {
        return Err(NO_ROOM.into());
    }
    let by = |i: usize| laid.pieces.get(i).map_or(Affine::IDENTITY, |p| p.by);
    let necks = [two.neck.turned(by(0)), one.neck.turned(by(1))];
    let outline = &whole.outline;
    let on_neck = |i: usize| {
        outline
            .segment(i)
            .is_some_and(|c| necks.iter().any(|n| [0.2, 0.5, 0.8].iter().all(|t| n.nearest(c.eval(*t)).is_some_and(|p| p.distance < 0.06))))
    };
    let long: f64 = (0..outline.segments()).filter(|i| on_neck(*i)).map(|i| crate::measure::segment_length(outline, i)).sum();
    let mut out = Outcome::default();
    out.say("Neck of front and back", length(&one.neck) + length(&two.neck), Unit::Cm);
    out.say("Neck edge of the facing", long, Unit::Cm);
    out.say("Shoulder of the front facing", one.shoulder, Unit::Cm);
    out.say("Shoulder of the back facing", two.shoulder, Unit::Cm);
    if (one.shoulder - two.shoulder).abs() > 0.1 {
        out.notes.push("The inner edge has a small step at the shoulder: smooth it by hand.");
    }
    let mut part = Part::new("Halsbeleg", whole.outline);
    let [a, b] = two.ends;
    part.lines.push(Drawn { line: Line::polyline([a, b]), name: "Schulterlinie", look: Look::Help });
    for (i, ask) in [(0, 1), (1, 0)] {
        let notches = w.taken(ask).map(|(_, g)| g.notches.iter().map(|p| by(i) * *p).collect::<Vec<_>>()).unwrap_or_default();
        part.notches.extend(notches_on(&notches, &part.outline));
    }
    let mut part = part.upright();
    part.grain = part.grain.map(|(p, _)| (p, two.centre));
    (part.fold, part.count) = (true, 1);
    out.parts.push(part);
    out.notes.push("Cut it on the fold at the centre back.");
    Ok(out)
}
