//! One rounded line in place of two. Lines that follow each other, as the two parts of an armhole do after
//! it was cut open and width was turned away, become one curve from the outer end of the one to the outer
//! end of the other, without the kink, the step or the gap between them. Lines that lie beside each other
//! become the line in the middle.

mod middle;
mod sweep;

use kurbo::{Point, Vec2};

use crate::measure::{Seam, directions, length, seam_line, seams, segment_length};
use crate::seam::turn;
use crate::shape::{Line, Node, SAME, backwards, crosses_itself};

/// The roundness to begin with, from 0 (near the old lines) to 100 (as round as can be).
pub const ROUNDNESS: f64 = 50.0;
/// The least a line turns at a point that two clicks on one edge can be told apart by (radians).
const KINK: f64 = 0.01;
/// How much of the lines' own length may lie between them.
const APART: f64 = 0.5;

/// How two lines lie to each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// One goes on where the other ends.
    Along,
    /// They run beside each other.
    Between,
}

/// Why two lines can't become one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SmoothError {
    #[error("Choose two lines, or two parts of an edge with a kink between them")]
    SameLine,
    #[error("This line has no ends")]
    NoEnds,
    #[error("The two lines are too far apart to become one")]
    TooFar,
    #[error("These two edges of the piece run back to back. Only edges that follow each other can become one")]
    BackToBack,
    #[error("The rounded line would cross the edge of the piece")]
    Crosses,
}

/// Two lines made one.
#[derive(Clone, Debug, PartialEq)]
pub struct Smoothed {
    /// The whole line that takes the place of the old one or ones: an outline stays closed.
    pub line: Line,
    /// The new curve in it.
    pub curve: Line,
    /// For each segment of `line` the one of the first old line it was; the curve counts as the first stretch.
    pub from: Vec<usize>,
    pub way: Way,
    /// How long both stretches were, in the order they were given (cm), and how long the curve is.
    pub before: [f64; 2],
    pub after: f64,
}

/// The stretch of `line` that segment `seg` belongs to: from corner to corner.
pub fn stretch(line: &Line, seg: usize) -> Result<Seam, SmoothError> {
    let all = seams(line);
    let found = all.into_iter().find(|s| crate::allowance::keep::holds(line, s, seg)).ok_or(SmoothError::SameLine)?;
    if line.closed && found.from == found.to { Err(SmoothError::NoEnds) } else { Ok(found) }
}

/// The two stretches of one line that segments `a` and `b` belong to. When that is the same one, its
/// sharpest kink between them divides it.
pub fn stretches(line: &Line, a: usize, b: usize) -> Result<[Seam; 2], SmoothError> {
    let (first, second) = (stretch(line, a)?, stretch(line, b)?);
    if first.from != second.from {
        return Ok([first, second]);
    }
    let n = line.nodes.len();
    let order = |seg: usize| (seg + n - first.from) % n;
    let (low, high) = (order(a).min(order(b)), order(a).max(order(b)));
    let kink = (low + 1..=high).map(|k| (first.from + k) % n).max_by(|i, k| turn(line, *i).total_cmp(&turn(line, *k)));
    let kink = kink.filter(|i| turn(line, *i) > KINK).ok_or(SmoothError::SameLine)?;
    let part = |from: usize, to: usize| {
        let (start, end) = (line.nodes.get(from)?.p, line.nodes.get(to)?.p);
        let length = (0..(to + n - from) % n).map(|k| segment_length(line, (from + k) % n)).sum();
        Some(Seam { from, to, start, end, length })
    };
    let (Some(before), Some(after)) = (part(first.from, kink), part(kink, first.to)) else { return Err(SmoothError::SameLine) };
    Ok(if order(a) < order(b) { [before, after] } else { [after, before] })
}

/// One line in place of the stretches of `line` that segments `a` and `b` belong to, and of what lies
/// between them. `way` is found out unless it is given.
pub fn one_line(line: &Line, a: usize, b: usize, way: Option<Way>, roundness: f64) -> Result<Smoothed, SmoothError> {
    let [a, b] = stretches(line, a, b)?;
    let n = line.nodes.len();
    let between = |x: &Seam, y: &Seam| (0..(y.from + n - x.to) % n).map(|k| segment_length(line, (x.to + k) % n)).sum::<f64>();
    // Which of the two comes first: the one whose end is nearer to the other's start.
    let gaps = [(a.end.distance(b.start), between(&a, &b)), (b.end.distance(a.start), between(&b, &a))];
    let a_first = if line.closed { gaps[0].0 + 0.01 * gaps[0].1 <= gaps[1].0 + 0.01 * gaps[1].1 } else { a.from < b.from };
    let (first, last, gap) = if a_first { (a, b, gaps[0].0) } else { (b, a, gaps[1].0) };
    let (one, two) = (seam_line(line, &first), seam_line(line, &last));
    let same_way = first.start.distance(last.start) + first.end.distance(last.end) < first.start.distance(last.end) + first.end.distance(last.start);
    let way = way.unwrap_or_else(|| guess(&one, &two));
    let curve = match way {
        Way::Along => sweep::along(&one, &two, near(gap, a.length + b.length)?, roundness),
        Way::Between if !same_way => return Err(SmoothError::BackToBack),
        Way::Between => middle::between(&one, &two).ok_or(SmoothError::TooFar)?,
    };
    // What stays: from the end of the last stretch on to the start of the first.
    let rest = if line.closed { (first.from + n - last.to) % n } else { 0 };
    let mut nodes = curve.nodes.clone();
    let mut from = vec![first.from; nodes.len().saturating_sub(1)];
    let old = |i: usize| line.nodes.get(i % n).copied();
    // The edges beside a line in the middle go to its ends.
    let moved = |h: Point, was: Point, now: Point| if h == was { now } else { h + (now - was) };
    if let (Some(start), Some(node)) = (old(first.from), nodes.first_mut()) {
        node.h_in = moved(start.h_in, start.p, node.p);
        node.smooth = start.smooth && way == Way::Along;
    }
    if let (Some(end), Some(node)) = (old(last.to), nodes.last_mut()) {
        node.h_out = moved(end.h_out, end.p, node.p);
        node.smooth = end.smooth && way == Way::Along;
    }
    let made = if line.closed {
        for k in 0..rest {
            from.push((last.to + k) % n);
            if k > 0 {
                nodes.extend(old(last.to + k));
            }
        }
        if rest == 0
            && let Some(end) = nodes.pop()
            && let Some(start) = nodes.first_mut()
        {
            start.h_in = end.h_in;
        }
        Line { nodes, closed: true }
    } else {
        let before = line.nodes.iter().take(first.from).copied();
        let after = line.nodes.iter().skip(last.to + 1).copied();
        let from_all = (0..first.from).chain(from).chain(last.to..line.segments()).collect();
        from = from_all;
        Line { nodes: before.chain(nodes).chain(after).collect(), closed: false }
    };
    if line.closed && crosses_itself(&made) && !crosses_itself(line) {
        return Err(SmoothError::Crosses);
    }
    Ok(Smoothed { after: length(&curve), line: made, curve, from, way, before: [a.length, b.length] })
}

/// One open line in place of the open lines `a` and `b`; segments `at` of them tell which stretch counts,
/// where a line has corners. What a line has beyond the outer end of its stretch stays with it.
pub fn two_lines(a: &Line, b: &Line, at: [usize; 2], way: Option<Way>, roundness: f64) -> Result<Smoothed, SmoothError> {
    let (one, two) = (stretch(a, at[0])?, stretch(b, at[1])?);
    if a.closed || b.closed {
        return Err(SmoothError::NoEnds);
    }
    let parts = [seam_line(a, &one), seam_line(b, &two)];
    let way = way.unwrap_or_else(|| guess(&parts[0], &parts[1]));
    if way == Way::Between {
        let curve = middle::between(a, b).ok_or(SmoothError::TooFar)?;
        let from = vec![0; curve.segments()];
        return Ok(Smoothed { after: length(&curve), line: curve.clone(), curve, from, way, before: [length(a), length(b)] });
    }
    let (turn_a, turn_b, gap) = near_ends(&parts[0], &parts[1]);
    // Both run from the outer end of the first to the outer end of the second then.
    let run = |line: &Line, s: &Seam, back: bool| {
        let last = line.nodes.len() - 1;
        if back { (backwards(line), last - s.to, last - s.from) } else { (line.clone(), s.from, s.to) }
    };
    let ((la, from_a, to_a), (lb, from_b, to_b)) = (run(a, &one, turn_a), run(b, &two, turn_b));
    let dropped = |line: &Line, segs: std::ops::Range<usize>| segs.map(|i| segment_length(line, i)).sum::<f64>();
    let between = dropped(&la, to_a..la.segments()).max(dropped(&lb, 0..from_b)).max(gap);
    let turned = |line: &Line, back: bool| if back { backwards(line) } else { line.clone() };
    let near = near(between, one.length + two.length)?;
    let curve = sweep::along(&turned(&parts[0], turn_a), &turned(&parts[1], turn_b), near.min(gap), roundness);
    let mut middle = curve.nodes.clone();
    if let (Some(node), Some(old)) = (middle.first_mut(), la.nodes.get(from_a)) {
        (node.h_in, node.smooth) = (old.h_in, old.smooth);
    }
    if let (Some(node), Some(old)) = (middle.last_mut(), lb.nodes.get(to_b)) {
        (node.h_out, node.smooth) = (old.h_out, old.smooth);
    }
    let all = la.nodes.iter().take(from_a).copied().chain(middle).chain(lb.nodes.iter().skip(to_b + 1).copied());
    let line = Line { nodes: all.collect(), closed: false };
    // It runs the way the first line ran.
    let line = turned(&line, turn_a);
    let from = vec![0; line.segments()];
    Ok(Smoothed { after: length(&curve), line, curve, from, way, before: [one.length, two.length] })
}

fn near(gap: f64, both: f64) -> Result<f64, SmoothError> {
    if gap <= APART * both { Ok(gap) } else { Err(SmoothError::TooFar) }
}

/// Whether `a` and `b` have to be turned round so that the nearest of their ends follow each other, and
/// how far those are apart.
fn near_ends(a: &Line, b: &Line) -> (bool, bool, f64) {
    let ends = |l: &Line| [l.nodes.first(), l.nodes.last()].map(|n| n.map_or(Point::ZERO, |n| n.p));
    let (a, b) = (ends(a), ends(b));
    let all = [(1, 0), (0, 1), (0, 0), (1, 1)].map(|(i, k): (usize, usize)| (i == 0, k == 1, a[i].distance(b[k])));
    all.into_iter().min_by(|x, y| x.2.total_cmp(&y.2)).unwrap_or((false, false, 0.0))
}

/// How the lines lie to each other: seen from the ends that are nearest, the lines go off to opposite
/// sides, or to the same one.
pub fn guess(a: &Line, b: &Line) -> Way {
    let (turn_a, turn_b, _) = near_ends(a, b);
    let away = |l: &Line, from_end: bool| {
        let run = Run::of(l, 16);
        let at = |t: f64| run.at(if from_end { 1.0 - t } else { t });
        at(0.4) - at(0.0)
    };
    // `a` is met at its end unless it is turned, `b` at its start.
    if away(a, !turn_a).dot(away(b, turn_b)) > 0.0 { Way::Between } else { Way::Along }
}

/// A line as a row of points with how far along each one is.
struct Run {
    points: Vec<(f64, Point)>,
}

impl Run {
    /// Every curve in `steps` steps.
    fn of(line: &Line, steps: u32) -> Self {
        use kurbo::ParamCurve;
        let mut points: Vec<(f64, Point)> = line.nodes.first().map(|n| (0.0, n.p)).into_iter().collect();
        for s in line.iter_segments() {
            let steps = if s.p1 == s.p0 && s.p2 == s.p3 { 1 } else { steps };
            for k in 1..=steps {
                let p = s.eval(f64::from(k) / f64::from(steps));
                if let Some((far, last)) = points.last().copied() {
                    points.push((far + last.distance(p), p));
                }
            }
        }
        Self { points }
    }

    fn length(&self) -> f64 {
        self.points.last().map_or(0.0, |p| p.0)
    }

    /// The place at `t` of the length, from 0 to 1.
    fn at(&self, t: f64) -> Point {
        let far = t.clamp(0.0, 1.0) * self.length();
        let i = self.points.partition_point(|p| p.0 < far).clamp(1, self.points.len().saturating_sub(1).max(1));
        let (Some(a), Some(b)) = (self.points.get(i - 1), self.points.get(i)) else { return self.points.first().map_or(Point::ZERO, |p| p.1) };
        a.1.lerp(b.1, if b.0 - a.0 > 0.0 { (far - a.0) / (b.0 - a.0) } else { 0.0 })
    }
}

/// The direction a line leaves its first point in, and the one it arrives at its last point in.
fn outer_directions(first: &Line, last: &Line) -> Option<(Vec2, Vec2)> {
    Some((directions(first, 0).1?, directions(last, last.nodes.len().checked_sub(1)?).0?))
}

/// A line through curves that follow each other, without handles where it is straight.
fn through(curves: &[kurbo::CubicBez], smooth: impl Fn(usize) -> bool) -> Line {
    let straight = |c: &kurbo::CubicBez| crate::shape::bend(c) < 10.0 * SAME;
    let mut nodes: Vec<Node> = curves.first().map(|c| Node::corner(c.p0)).into_iter().collect();
    for (i, c) in curves.iter().enumerate() {
        let (out, back) = if straight(c) { (c.p0, c.p3) } else { (c.p1, c.p2) };
        if let Some(last) = nodes.last_mut() {
            last.h_out = out;
            last.smooth = i > 0 && smooth(i) && last.h_in != last.p && out != last.p;
        }
        nodes.push(Node { p: c.p3, h_in: back, h_out: c.p3, smooth: false });
    }
    Line { nodes, closed: false }
}
