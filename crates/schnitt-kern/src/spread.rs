//! Opening a piece along lines that run over it from edge to edge, or letting its parts overlap
//! there. Every line gets an amount at each of its ends; no amount at an end makes it the point the
//! parts turn around. All lines are opened at once, and the part that is held stays where it is.
//!
//! No part changes its shape. Between two parts the edge of the piece runs straight across the gap,
//! or as a curve that leaves each part in its own direction. Where parts overlap, the edges meet
//! halfway.

use std::f64::consts::TAU;

use kurbo::{Affine, BezPath, ParamCurve, Point, Vec2};

use crate::cut::{CutError, check_inside, divide_at, place};
use crate::measure::directions;
use crate::shape::{Line, Node, Piece, SAME, inside};
use crate::split::meet;

/// How near something must be to a line to touch it (cm).
const TOUCH: f64 = 1e-4;
/// How many places of a line are looked at, per segment.
const LOOKS: usize = 7;
/// The edge bends less than this at a point that isn't a corner (radians).
const FLAT: f64 = 0.03;

/// A line to open, and how far.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opening {
    pub start: Point,
    pub end: Point,
    /// How far the parts are apart at each end afterwards (cm, straight across); less than 0 overlaps.
    pub at_start: f64,
    pub at_end: f64,
}

/// Why a piece can't be opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SpreadError {
    #[error("There is no line to open")]
    NoLine,
    #[error("The line must run from edge to edge")]
    EndInside,
    #[error("Two lines cross")]
    LinesCross,
    #[error("The amount is larger than the line allows")]
    TooFar,
    #[error(transparent)]
    Line(#[from] CutError),
}

/// A line inside the opened piece.
#[derive(Clone, Debug, PartialEq)]
pub struct SpreadLine {
    pub line: Line,
    /// The inner line it comes from.
    pub from: usize,
    /// It is only a part of that line.
    pub divided: bool,
    /// The part of the piece it lies on.
    pub part: usize,
}

/// A piece opened along lines.
#[derive(Clone, Debug, PartialEq)]
pub struct Spread {
    pub outline: Line,
    pub inner: Vec<SpreadLine>,
    /// The parts between the lines as they were, and how each one moved.
    pub parts: Vec<(Line, Affine)>,
    /// For each segment of the outline, the segment of the old one that it was or that it carries on.
    pub from: Vec<usize>,
}

impl Spread {
    pub fn into_piece(self) -> Piece {
        Piece { outline: self.outline, inner: self.inner.into_iter().map(|i| i.line).collect() }
    }

    /// The part that place `p` of the piece as it was lies on.
    pub fn part_at(&self, p: Point) -> Option<usize> {
        self.parts.iter().position(|(l, _)| inside(&l.to_path(), p))
    }
}

/// `count` lines spread evenly from `first` to `last`, both included. Their ends lie evenly along
/// the edge of the piece between the ends of the two lines, on the side that doesn't pass the others.
pub fn between(outline: &Line, first: (Point, Point), last: (Point, Point), count: usize, reach: f64) -> Vec<(Point, Point)> {
    let starts = along(outline, first.0, last.0, (first.1, last.1), count, reach);
    let ends = along(outline, first.1, last.1, (first.0, last.0), count, reach);
    starts.into_iter().zip(ends).collect()
}

/// `count` places on the edge from `a` to `b`, evenly by length, on the way round that passes
/// neither of `not`.
fn along(outline: &Line, a: Point, b: Point, not: (Point, Point), count: usize, reach: f64) -> Vec<Point> {
    use kurbo::ParamCurveArclen;
    let steps = count.saturating_sub(1).max(1) as f64;
    let straight = |k: usize| a.lerp(b, k as f64 / steps);
    let mut line = outline.clone();
    let marks = [a, b, not.0, not.1].map(|p| place(&mut line, p, reach).and_then(|i| line.nodes.get(i)).map(|n| n.p));
    let index = |p: Option<Point>| p.and_then(|p| line.nodes.iter().position(|n| n.p.distance(p) < SAME));
    let (Some(from), Some(to), c, d) = (index(marks[0]), index(marks[1]), index(marks[2]), index(marks[3])) else {
        return (0..count).map(straight).collect();
    };
    if from == to {
        return vec![a; count];
    }
    let n = line.nodes.len();
    let ahead = (to + n - from) % n;
    let passes = |i: Option<usize>| i.is_some_and(|i| (i + n - from) % n < ahead && i != from);
    let (begin, len, forward) = if passes(c) || passes(d) { (to, n - ahead, false) } else { (from, ahead, true) };
    let run: Vec<_> = (0..len).filter_map(|k| line.segment((begin + k) % n)).collect();
    let lengths: Vec<f64> = run.iter().map(|s| s.arclen(1e-6)).collect();
    let whole: f64 = lengths.iter().sum();
    let mut out: Vec<Point> = (0..count)
        .map(|k| {
            let mut left = whole * k as f64 / steps;
            for (s, l) in run.iter().zip(&lengths) {
                if left <= *l {
                    return s.eval(s.inv_arclen(left.max(0.0), 1e-6));
                }
                left -= l;
            }
            run.last().map_or(b, |s| s.p3)
        })
        .collect();
    if !forward {
        out.reverse();
    }
    out
}

/// A line to open, as a chord between two points of the outline.
#[derive(Clone, Copy)]
struct Chord {
    ends: [usize; 2],
    opening: Opening,
}

/// A part of the piece: the outline's segments on its edge, and its edge as a line.
struct Part {
    segments: Vec<usize>,
    /// The chords it is bounded by, in the direction its edge runs.
    crossed: Vec<(usize, usize)>,
    edge: Line,
}

/// Open `piece` along `openings`, whose ends lie on the outline or no farther than `reach` from it.
/// The part that `hold` lies on stays; without one, the largest. With `round`, the edge runs across
/// a gap as a curve wherever it was no corner before.
pub fn spread(piece: &Piece, openings: &[Opening], hold: Option<Point>, round: bool, reach: f64) -> Result<Spread, SpreadError> {
    if openings.is_empty() {
        return Err(SpreadError::NoLine);
    }
    let mut outline = piece.outline.clone();
    if !outline.closed || outline.segments() < 2 {
        return Err(CutError::NoOutline.into());
    }
    let mut ends = vec![];
    for o in openings {
        if !(o.at_start.is_finite() && o.at_end.is_finite()) {
            return Err(SpreadError::TooFar);
        }
        let mut put = |p: Point| {
            let i = place(&mut outline, p, reach).ok_or(SpreadError::EndInside)?;
            Ok::<_, SpreadError>(outline.nodes.get(i).map_or(p, |n| n.p))
        };
        ends.push((put(o.start)?, put(o.end)?));
    }
    let mut chords = vec![];
    for (o, (a, b)) in openings.iter().zip(&ends) {
        if a.distance(*b) < 10.0 * SAME {
            return Err(CutError::TooShort.into());
        }
        check_inside(&outline, *a, *b)?;
        let at = |p: Point, towards: Vec2| {
            let i = outline.nodes.iter().position(|n| n.p.distance(p) < SAME)?;
            Some(crate::cut::visit_towards(&outline, i, towards))
        };
        let (Some(i), Some(k)) = (at(*a, *b - *a), at(*b, *a - *b)) else { return Err(SpreadError::EndInside) };
        chords.push(Chord { ends: [i, k], opening: Opening { start: *a, end: *b, ..*o } });
    }
    let n = outline.nodes.len();
    for (i, c) in chords.iter().enumerate() {
        for other in chords.iter().skip(i + 1) {
            let inside = |k: usize| !(k + n - c.ends[0]).is_multiple_of(n) && (k + n - c.ends[0]) % n < (c.ends[1] + n - c.ends[0]) % n;
            let shares = other.ends.iter().any(|k| c.ends.contains(k));
            let same = other.ends.iter().all(|k| c.ends.contains(k));
            if same || (!shares && inside(other.ends[0]) != inside(other.ends[1])) {
                return Err(SpreadError::LinesCross);
            }
        }
    }
    let parts = parts_of(&outline, &chords);
    let of_segment = |i: usize| parts.iter().position(|p| p.segments.contains(&i)).unwrap_or(0);
    let regions: Vec<BezPath> = parts.iter().map(|p| p.edge.to_path()).collect();
    let held = hold.and_then(|p| regions.iter().position(|r| inside(r, p))).unwrap_or_else(|| {
        let area = |i: &usize| parts.get(*i).map_or(0.0, |p| p.edge.signed_area().abs());
        (0..parts.len()).max_by(|a, b| area(a).total_cmp(&area(b))).unwrap_or(0)
    });
    let moves = motions(&chords, &regions, held)?;
    let motion = |i: usize| moves.get(i).copied().unwrap_or(Affine::IDENTITY);

    // The outline, part by part, with the gaps between them.
    let mut nodes: Vec<Node> = vec![];
    let mut origin: Vec<usize> = vec![];
    let was = |i: usize| outline.segment(i % n).and_then(|s| piece.outline.nearest(s.eval(0.5))).map_or(0, |at| at.seg);
    for (i, node) in outline.nodes.iter().enumerate() {
        let (before, after) = (of_segment((i + n - 1) % n), of_segment(i));
        // The parts that meet at this point, one after the other.
        let mut passed = vec![before];
        let mut here: Vec<usize> = chords.iter().filter_map(|c| (0..2).find(|k| c.ends[*k] == i).map(|k| c.ends[1 - k])).collect();
        here.sort_by_key(|k| std::cmp::Reverse((k + n - i) % n));
        // Whoever comes over a line to this point lies between it and the next one.
        passed.extend(here.iter().filter_map(|k| parts.iter().position(|p| p.crossed.contains(&(*k, i)))));
        let (first, last) = (motion(before), motion(after));
        if passed.iter().all(|p| (motion(*p) * node.p).distance(first * node.p) < SAME) {
            let (a, b) = (node.turned(first), node.turned(last));
            let h_out = if node.h_out == node.p { a.p } else { b.h_out + (a.p - b.p) };
            nodes.push(Node { p: a.p, h_in: a.h_in, h_out, smooth: node.smooth && before == after, divides: node.divides });
            origin.push(was(i));
            continue;
        }
        let (arrive, leave) = directions(&outline, i);
        let flat = arrive.zip(leave).is_some_and(|(a, b)| a.cross(b).atan2(a.dot(b)).abs() < FLAT);
        let turned = |m: Affine, v: Option<Vec2>| v.map_or(Vec2::ZERO, |v| (m * v.to_point() - m * Point::ZERO).normalize());
        let (into, out) = (turned(first, arrive), turned(last, leave));
        let (from, to) = (first * node.p, last * node.p);
        // Behind where it came from: the parts overlap here.
        if (to - from).dot(into + out) < 0.0 {
            let middle = from.midpoint(to);
            let shifted = |h: Point, p: Point, m: Affine| if h == p { middle } else { m * h + (middle - m * p) };
            nodes.push(Node::new(middle, shifted(node.h_in, node.p, first), shifted(node.h_out, node.p, last)));
            origin.push(was(i));
            continue;
        }
        let mut points: Vec<Point> = passed.iter().map(|p| motion(*p) * node.p).collect();
        points.dedup_by(|a, b| a.distance(*b) < SAME);
        let count = points.len();
        let third = from.distance(to) / 3.0;
        for (k, p) in points.into_iter().enumerate() {
            let mut new = Node::corner(p);
            if k == 0 {
                new.h_in = if node.h_in == node.p { p } else { first * node.h_in };
                if round && flat && count == 2 {
                    (new.h_out, new.smooth) = (p + into * third, node.h_in != node.p);
                }
            }
            if k + 1 == count {
                new.h_out = if node.h_out == node.p { p } else { last * node.h_out };
                if round && flat && count == 2 {
                    (new.h_in, new.smooth) = (p - out * third, node.h_out != node.p);
                }
                origin.push(was(i));
            } else {
                origin.push(was(i + n - 1));
            }
            nodes.push(new);
        }
    }
    let mut inner = vec![];
    for (from, line) in piece.inner.iter().enumerate() {
        let mut at = vec![];
        for s in line.iter_segments() {
            for c in &chords {
                let (a, b) = (c.opening.start, c.opening.end);
                let along = (s.p3 - s.p0).cross(b - a).abs() < 1e-9 * (b - a).hypot() && crate::shape::bend(&s) < TOUCH;
                if !along {
                    at.extend(meet(s, kurbo::CubicBez::new(a, a, b, b)));
                }
            }
        }
        let pieces = divide_at(line, &at);
        let divided = pieces.len() > 1;
        for part in pieces {
            let looks: Vec<Point> = part.iter_segments().flat_map(|s| (1..=LOOKS).map(move |k| s.eval(k as f64 / (LOOKS + 1) as f64))).collect();
            let on = |i: &usize| regions.get(*i).map_or(0, |r| looks.iter().filter(|p| inside(r, **p)).count());
            let lies = (0..regions.len()).max_by_key(on).filter(|i| on(i) > 0).unwrap_or(held);
            inner.push(SpreadLine { line: part.turned(motion(lies)), from, divided, part: lies });
        }
    }
    let parts = parts.into_iter().zip(moves).map(|(p, m)| (p.edge, m)).collect();
    Ok(Spread { outline: Line { nodes, closed: true }, inner, parts, from: origin })
}

/// The parts that the chords, which don't cross, divide the outline into.
fn parts_of(outline: &Line, chords: &[Chord]) -> Vec<Part> {
    let n = outline.nodes.len();
    let mut taken = vec![false; n];
    let mut parts = vec![];
    for first in 0..n {
        if taken.get(first).copied().unwrap_or(true) {
            continue;
        }
        let mut part = Part { segments: vec![], crossed: vec![], edge: Line { nodes: vec![], closed: true } };
        let mut at = first;
        // Each step follows one segment and then crosses over by the chords that lead back.
        for _ in 0..n {
            taken.iter_mut().skip(at).take(1).for_each(|t| *t = true);
            part.segments.push(at);
            let Some(s) = outline.segment(at) else { break };
            add(&mut part.edge, s.p0, Some(s.p1));
            let mut i = (at + 1) % n;
            add_in(&mut part.edge, s.p3, s.p2);
            // Coming along the edge, any chord may be taken; coming over one, only those before it.
            let mut below = n;
            loop {
                let others = chords.iter().filter_map(|c| (0..2).find(|k| c.ends[*k] == i).map(|k| c.ends[1 - k]));
                let Some(to) = others.filter(|k| (k + n - i) % n < below).max_by_key(|k| (k + n - i) % n) else { break };
                part.crossed.push((i, to));
                below = (i + n - to) % n;
                i = to;
                if let Some(node) = outline.nodes.get(i) {
                    add(&mut part.edge, node.p, None);
                }
            }
            at = i;
            if at == first {
                break;
            }
        }
        // The first point was reached again at the end.
        if part.edge.nodes.len() > 1
            && let Some(last) = part.edge.nodes.last().copied()
            && let Some(first) = part.edge.nodes.first_mut()
            && first.p == last.p
        {
            first.h_in = last.h_in;
            part.edge.nodes.pop();
        }
        parts.push(part);
    }
    parts
}

/// Go on from `p`, by `h_out` when a segment starts there.
fn add(edge: &mut Line, p: Point, h_out: Option<Point>) {
    match edge.nodes.last_mut().filter(|l| l.p == p) {
        Some(last) => last.h_out = h_out.unwrap_or(last.h_out),
        None => edge.nodes.push(Node { h_out: h_out.unwrap_or(p), ..Node::corner(p) }),
    }
}

/// Arrive at `p` with handle `h_in`.
fn add_in(edge: &mut Line, p: Point, h_in: Point) {
    edge.nodes.push(Node { h_in, ..Node::corner(p) });
}

/// How each part moves when `held` stays: across every line, the part beyond it moves away from the
/// one before it.
fn motions(chords: &[Chord], regions: &[BezPath], held: usize) -> Result<Vec<Affine>, SpreadError> {
    let mut moves: Vec<Option<Affine>> = vec![None; regions.len()];
    moves.iter_mut().skip(held).take(1).for_each(|m| *m = Some(Affine::IDENTITY));
    // The part right beside a chord, on either side of it.
    let beside = |c: &Chord, way: f64| {
        let (a, b) = (c.opening.start, c.opening.end);
        let square = Vec2::new(-(b - a).y, (b - a).x).normalize() * way;
        let looks = [1e-3, 1e-4, 1e-2];
        looks.iter().find_map(|by| [0.5, 0.31, 0.77].iter().find_map(|t| regions.iter().position(|r| inside(r, a.lerp(b, *t) + square * *by))))
    };
    let sides: Vec<[Option<usize>; 2]> = chords.iter().map(|c| [beside(c, 1.0), beside(c, -1.0)]).collect();
    for _ in 0..chords.len() {
        for (c, side) in chords.iter().zip(&sides) {
            let [Some(left), Some(right)] = *side else { continue };
            let known = |i: usize| moves.get(i).copied().flatten();
            let (from, to, way) = match (known(left), known(right)) {
                (Some(m), None) => (m, right, -1.0),
                (None, Some(m)) => (m, left, 1.0),
                _ => continue,
            };
            let made = from * open(&c.opening, way)?;
            moves.iter_mut().skip(to).take(1).for_each(|m| *m = Some(made));
        }
    }
    Ok(moves.into_iter().map(|m| m.unwrap_or(Affine::IDENTITY)).collect())
}

/// The motion of the part beyond a line, which lies on its left (`way` 1) or right (-1) seen in the
/// direction from x to y. The gap is a trapezoid with two equally long sides, the line and its image.
pub(crate) fn open(o: &Opening, way: f64) -> Result<Affine, SpreadError> {
    let length = o.start.distance(o.end);
    let slant = (o.at_start - o.at_end) / (2.0 * length);
    if slant.abs() > 0.9 || o.at_start.abs().max(o.at_end.abs()) > 1_000.0 {
        return Err(SpreadError::TooFar);
    }
    let d = (o.end - o.start) / length;
    let square = Vec2::new(-d.y, d.x) * way;
    let across = d * slant + square * (1.0 - slant * slant).sqrt();
    let (a, b) = (o.start + across * o.at_start, o.end + across * o.at_end);
    let turn = d.cross(b - a).atan2(d.dot(b - a)).rem_euclid(TAU);
    Ok(Affine::translate(a - o.start) * Affine::rotate_about(turn, o.start))
}
