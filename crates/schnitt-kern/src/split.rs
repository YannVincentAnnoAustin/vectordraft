//! Dividing a piece along a line that runs over it from edge to edge.

use kurbo::{ParamCurve, ParamCurveArclen, PathSeg, Point};

use crate::cut::{divide_at, place, visit_towards};
use crate::measure::directions;
use crate::meet::hits;
use crate::seam::Stretch;
use crate::shape::{Line, Node, Piece, SAME, backwards, inside};

mod darts;
use darts::{Course, course};
pub use darts::{Dart, darts};

/// How near something must be to the line to touch it (cm).
const TOUCH: f64 = 1e-4;
/// A line drawn no farther than this from another one lies on it (cm).
const ON: f64 = 0.01;
/// How many places of a line are looked at, per segment.
const LOOKS: usize = 7;

/// Why a line doesn't divide a piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SplitError {
    #[error("The piece has no closed outline")]
    NoOutline,
    #[error("There is no line to divide the piece along")]
    NoLine,
    #[error("The line must run from edge to edge")]
    EndInside,
    #[error("The line runs along the edge of the piece")]
    AlongEdge,
    #[error("The line leaves the piece or crosses itself")]
    Crosses,
}

/// One of the two pieces a line makes.
#[derive(Clone, Debug, PartialEq)]
pub struct Half {
    pub piece: Piece,
    /// Which line of the piece that was divided each of its lines comes from.
    pub from: Vec<usize>,
    /// Which seam of the new outline runs along the line: the points it starts and ends at.
    pub seam: Stretch,
}

/// The part of a drawn `line` that runs over the piece from edge to edge: what sticks out beyond the
/// edge is left off. Its ends may stop short of the edge by `reach`. None when there is no such part,
/// or more than one.
pub fn trimmed(outline: &Line, line: &Line, reach: f64) -> Option<Line> {
    if line.closed {
        return None;
    }
    let region = outline.to_path();
    let near = |p: Point| outline.nearest(p).is_some_and(|n| n.distance <= reach.max(TOUCH));
    let over = |part: &Line| {
        let ends = part.nodes.first().zip(part.nodes.last()).is_some_and(|(a, b)| near(a.p) && near(b.p));
        let length: f64 = part.iter_segments().map(|s| s.arclen(1e-6)).sum();
        // The place halfway along each segment tells; a part too short to run over the piece doesn't count.
        ends && length > 2.0 * reach + 10.0 * SAME && part.iter_segments().all(|s| inside(&region, s.eval(0.5)))
    };
    let mut parts = divide_at(line, &crossings(line, outline)).into_iter().filter(over);
    let first = parts.next()?;
    parts.next().is_none().then_some(first)
}

/// Divide `piece` along `line`, whose ends lie on the outline or no farther than `reach` from it.
/// Both pieces get the line as a seam of the same shape and length; the lines drawn on the piece
/// are divided between them. The first piece follows the line's start along the outline.
pub fn split(piece: &Piece, line: &Line, reach: f64) -> Result<[Half; 2], SplitError> {
    split_at_darts(piece, line, reach, &[], 0.0)
}

/// The course of `line` through the tips of those of `darts` it comes nearer to than `near`.
pub fn through_tips(piece: &Piece, line: &Line, darts: &[Dart], near: f64) -> Line {
    course(line, darts, &piece.outline, near).middle
}

/// Divide `piece` as [`split`] does. Where the line runs through one of `darts`, no farther than `near`
/// from its tips, each piece gets the leg on its side as its edge, and the cloth between the legs falls
/// away with the lines of the dart.
pub fn split_at_darts(piece: &Piece, line: &Line, reach: f64, darts: &[Dart], near: f64) -> Result<[Half; 2], SplitError> {
    let mut outline = piece.outline.clone();
    if !outline.closed || outline.segments() < 2 {
        return Err(SplitError::NoOutline);
    }
    if line.closed || line.nodes.len() < 2 || line.iter_segments().map(|s| s.arclen(1e-6)).sum::<f64>() < 10.0 * SAME {
        return Err(SplitError::NoLine);
    }
    let Course { middle, sides, cloth } = course(line, darts, &outline, near);
    let middle = on_edge(&mut outline, middle, reach)?;
    let [one, two] = sides;
    let (one, two) =
        if cloth.is_empty() { (middle.clone(), middle.clone()) } else { (on_edge(&mut outline, one, reach)?, on_edge(&mut outline, two, reach)?) };
    check(&outline, &middle)?;
    let region = half(&outline, &middle, true).ok_or(SplitError::NoLine)?.piece.outline.to_path();
    // The first piece has the leg that lies on it.
    let swap = !cloth.is_empty() && !lies_on(&region, &one, &middle);
    let (one, two) = if swap { (two, one) } else { (one, two) };
    if !cloth.is_empty() {
        check(&outline, &one)?;
        check(&outline, &two)?;
    }
    let first = half(&outline, &one, true).ok_or(SplitError::NoLine)?;
    let mut halves = [first, half(&outline, &two, false).ok_or(SplitError::NoLine)?];
    for (i, inner) in piece.inner.iter().enumerate() {
        let mut at = meetings(inner, &one);
        if !cloth.is_empty() {
            at.extend(meetings(inner, &two));
        }
        for part in divide_at(inner, &at) {
            let places = looks(&part);
            // A line on the new seam is its edge now, and one on the cloth that falls away goes with it.
            let gone = [&one, &two].into_iter().any(|seam| places.iter().all(|p| touches(seam, *p)))
                || cloth.iter().any(|c| 2 * places.iter().filter(|p| inside(c, **p)).count() > places.len());
            if gone {
                continue;
            }
            let on = places.iter().map(|p| if inside(&region, *p) { 1i64 } else { -1 }).sum::<i64>();
            let [a, b] = &mut halves;
            let half = if on > 0 { a } else { b };
            half.piece.inner.push(part);
            half.from.push(i);
        }
    }
    Ok(halves)
}

/// Places along every segment of a line.
fn looks(line: &Line) -> Vec<Point> {
    line.iter_segments().flat_map(|s| (1..=LOOKS).map(move |k| s.eval(k as f64 / (LOOKS + 1) as f64))).collect()
}

fn touches(line: &Line, p: Point) -> bool {
    line.nearest(p).is_some_and(|n| n.distance < ON)
}

/// Where `line` is to be divided by `seam`: where they meet, and where a stretch begins and ends that
/// lies on it.
pub(crate) fn meetings(line: &Line, seam: &Line) -> Vec<Point> {
    let mut out = crossings(line, seam);
    // A corner of the seam on the line is where they meet, however the crossing beside it is rounded.
    out.extend(seam.nodes.iter().map(|n| n.p).filter(|p| line.nearest(*p).is_some_and(|n| n.distance < TOUCH)));
    let lies = |s: &kurbo::CubicBez| [0.2, 0.5, 0.8].iter().any(|t| touches(seam, s.eval(*t)) && touches(seam, s.eval(t + 0.01)));
    let along: Vec<_> = line.iter_segments().filter(lies).collect();
    if !along.is_empty() {
        out.extend(seam.nodes.iter().map(|n| n.p).filter(|p| touches(line, *p)));
        out.extend(along.iter().flat_map(|s| [s.p0, s.p3]).filter(|p| touches(seam, *p)));
    }
    out
}

/// Is `region` on the side of `line` where it leaves `middle`?
fn lies_on(region: &kurbo::BezPath, line: &Line, middle: &Line) -> bool {
    let off = |p: &Point| middle.nearest(*p).map_or(0.0, |n| n.distance);
    looks(line).into_iter().max_by(|a, b| off(a).total_cmp(&off(b))).is_some_and(|p| inside(region, p))
}

/// `line` with its ends moved exactly onto the outline, which gets a point at each.
fn on_edge(outline: &mut Line, mut line: Line, reach: f64) -> Result<Line, SplitError> {
    let mut put = |n: Option<&mut Node>, last: bool| {
        let n = n?;
        let i = place(outline, n.p, reach)?;
        let p = outline.nodes.get(i)?.p;
        *n = if last { moved(*n, p).without_out() } else { moved(*n, p).without_in() };
        Some(p)
    };
    let end = put(line.nodes.last_mut(), true).ok_or(SplitError::EndInside)?;
    let start = put(line.nodes.first_mut(), false).ok_or(SplitError::EndInside)?;
    if start == end { Err(SplitError::NoLine) } else { Ok(line) }
}

/// One of the pieces that `seam` makes, which has points of the outline at its ends: the one with the
/// outline from the seam's start on to its end, or the other one.
fn half(outline: &Line, seam: &Line, first: bool) -> Option<Half> {
    // Where the outline comes by twice, at the tip of two darts, the line tells which time is meant.
    let at = |line: &Line| {
        let p = line.nodes.first()?.p;
        let i = outline.nodes.iter().position(|n| n.p == p)?;
        Some(visit_towards(outline, i, directions(line, 0).1?))
    };
    let (start, end) = (at(seam)?, at(&backwards(seam))?);
    let n = outline.nodes.len();
    let run = |from: usize, to: usize| -> Vec<Node> {
        let steps = (to + n - from) % n;
        (0..=steps).filter_map(|k| outline.nodes.get((from + k) % n).copied()).collect()
    };
    // Along the outline, and back along the line.
    let (edge, seam) = if first { (run(start, end), backwards(seam).nodes) } else { (run(end, start), seam.nodes.clone()) };
    let from = edge.len().checked_sub(1)?;
    let outline = joined(edge, &seam);
    Some(Half { seam: Stretch { from, to: outline.nodes.len() }, piece: Piece { outline, inner: vec![] }, from: vec![] })
}

/// A node moved to `p` with its handles.
pub(crate) fn moved(n: Node, p: Point) -> Node {
    let by = p - n.p;
    let handle = |h: Point| if h == n.p { p } else { h + by };
    Node { p, h_in: handle(n.h_in), h_out: handle(n.h_out), ..n }
}

/// The closed line that runs through `a` and then through `b`, which starts where `a` ends and ends
/// where `a` starts.
fn joined(mut a: Vec<Node>, b: &[Node]) -> Line {
    let n = b.len();
    if let (Some(last), Some(first)) = (a.last_mut(), b.first()) {
        *last = Node { h_out: first.h_out, smooth: false, ..*last };
    }
    if let (Some(first), Some(last)) = (a.first_mut(), b.last()) {
        *first = Node { h_in: last.h_in, smooth: false, ..*first };
    }
    a.extend(b.get(1..n.saturating_sub(1)).unwrap_or(&[]));
    Line { nodes: a, closed: true }
}

/// Places where the lines `a` and `b` meet.
pub(crate) fn crossings(a: &Line, b: &Line) -> Vec<Point> {
    let mut out = vec![];
    for s in a.iter_segments() {
        for t in b.iter_segments() {
            out.extend(meet(s, t));
        }
    }
    // A line that ends on the other one meets it there, however the crossing is rounded.
    for end in [b.nodes.first(), b.nodes.last()].into_iter().flatten() {
        if a.nearest(end.p).is_some_and(|n| n.distance < TOUCH) {
            out.push(end.p);
        }
    }
    out
}

/// Where two segments meet. A straight one is met exactly; two curves are divided until they are.
pub(crate) fn meet(a: kurbo::CubicBez, b: kurbo::CubicBez) -> Vec<Point> {
    let straight = |s: &kurbo::CubicBez| s.p1 == s.p0 && s.p2 == s.p3;
    let with_line = |curve: kurbo::CubicBez, line: kurbo::CubicBez| {
        let line = kurbo::Line::new(line.p0, line.p3);
        hits(&curve, line).iter().map(|h| line.eval(h.on_line)).collect::<Vec<_>>()
    };
    match (straight(&a), straight(&b)) {
        (_, true) => with_line(a, b),
        (true, false) => with_line(b, a),
        _ => {
            let mut out = vec![];
            curves_meet(a, b, 0, &mut out);
            out
        }
    }
}

fn curves_meet(a: kurbo::CubicBez, b: kurbo::CubicBez, depth: usize, out: &mut Vec<Point>) {
    let (ra, rb) = (hull(&a), hull(&b));
    if ra.x0 > rb.x1 || rb.x0 > ra.x1 || ra.y0 > rb.y1 || rb.y0 > ra.y1 {
        return;
    }
    let flat = |s: &kurbo::CubicBez| crate::shape::bend(s) < 1e-7;
    if depth > 40 || (flat(&a) && flat(&b)) {
        let (la, lb) = (kurbo::Line::new(a.p0, a.p3), kurbo::Line::new(b.p0, b.p3));
        out.extend(PathSeg::Line(la).intersect_line(lb).iter().map(|h| lb.eval(h.line_t)));
        return;
    }
    let halves = |s: &kurbo::CubicBez| if flat(s) { vec![*s] } else { vec![s.subsegment(0.0..0.5), s.subsegment(0.5..1.0)] };
    for x in halves(&a) {
        for y in halves(&b) {
            curves_meet(x, y, depth + 1, out);
        }
    }
}

pub(crate) fn hull(s: &kurbo::CubicBez) -> kurbo::Rect {
    kurbo::Rect::from_points(s.p0, s.p3).union_pt(s.p1).union_pt(s.p2)
}

/// The line stays inside the outline between its ends and doesn't cross itself.
pub(crate) fn check(outline: &Line, seam: &Line) -> Result<(), SplitError> {
    let (Some(s), Some(e)) = (seam.nodes.first().map(|n| n.p), seam.nodes.last().map(|n| n.p)) else { return Err(SplitError::NoLine) };
    let at_end = |p: Point| p.distance(s) < 10.0 * TOUCH || p.distance(e) < 10.0 * TOUCH;
    let region = outline.to_path();
    let places: Vec<Point> = seam.iter_segments().flat_map(|c| (1..=LOOKS).map(move |k| c.eval(k as f64 / (LOOKS + 1) as f64))).collect();
    let middle = places.iter().filter(|p| !at_end(**p));
    let on_edge = middle.clone().filter(|p| outline.nearest(**p).is_none_or(|n| n.distance < TOUCH)).count();
    if on_edge == places.len() {
        return Err(SplitError::AlongEdge);
    }
    let crosses = on_edge > 0
        || middle.clone().any(|p| !inside(&region, *p))
        || crossings(outline, seam).into_iter().any(|p| !at_end(p))
        || crosses_itself(seam)
        || seam.nodes.iter().any(|n| !at_end(n.p) && outline.nearest(n.p).is_none_or(|o| o.distance < TOUCH));
    if crosses { Err(SplitError::Crosses) } else { Ok(()) }
}

fn crosses_itself(line: &Line) -> bool {
    let segments: Vec<_> = line.iter_segments().collect();
    segments.iter().enumerate().any(|(i, a)| {
        segments.iter().enumerate().skip(i + 1).any(|(k, b)| {
            // Neighbours share a point.
            let shared = (k == i + 1).then_some(a.p3);
            meet(*a, *b).into_iter().any(|p| shared.is_none_or(|q| p.distance(q) > TOUCH))
        })
    })
}
