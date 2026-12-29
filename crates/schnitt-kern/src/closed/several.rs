//! One dart made several equal ones, side by side. The cloth between them is laid so that all of them
//! open equally wide at the edge and both legs of each are equally long; the edge keeps its length.

use kurbo::{Affine, Point, Vec2};

use super::ClosedError;
use super::star::{OpenDart, dart_at, find, sense};
use crate::cut::{EVENED, node};
use crate::points::place_from;
use crate::shape::{Line, Node, Piece, SAME};

/// How the new darts lie. The measures are in centimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Several {
    /// How many darts, 1 to 6. One dart only gets shorter.
    pub count: usize,
    /// How far their tips are from each other, 1 to 8: with two darts, half of it on either side of the
    /// old tip.
    pub tips: f64,
    /// How far they are from each other at the edge, 0.5 to 8, once closed. Two darts may start at the
    /// same point of the edge: 0.
    pub mouths: f64,
    /// How much farther down than the old tip they end, 0 to 5.
    pub short: f64,
}

impl Default for Several {
    fn default() -> Self {
        Self { count: 2, tips: 5.0, mouths: 0.0, short: 0.5 }
    }
}

/// A piece with several darts instead of one.
#[derive(Clone, Debug, PartialEq)]
pub struct SeveralDarts {
    /// Its lines are as they were.
    pub piece: Piece,
    /// The new darts, in the order of the outline.
    pub darts: Vec<OpenDart>,
}

/// The darts while they are worked out. Each has its tip where it will be; the lengths are those of the
/// closed piece.
struct Fan {
    tips: Vec<Point>,
    legs: Vec<f64>,
    /// How far it is from each dart to the next at the edge, straight, and on which side of the line from
    /// the dart's edge to the next tip the next dart's edge lies.
    steps: Vec<(f64, f64)>,
    /// Where the edge ends before the first dart, and goes on behind the last one.
    ends: [Point; 2],
    /// The sense in which a dart opens (1 or -1).
    way: f64,
}

impl Fan {
    /// Both edge points of every dart but its outer ends, when all open `wide`. None when that is impossible.
    fn laid(&self, wide: f64) -> Option<Vec<[Point; 2]>> {
        let mut out = vec![];
        let mut at = *self.ends.first()?;
        for (k, (step, side)) in self.steps.iter().enumerate() {
            let (tip, long) = (*self.tips.get(k)?, *self.legs.get(k)?);
            let half = 0.5 * wide / long;
            let a = (half.abs() < 1.0).then(|| Affine::rotate_about(self.way * 2.0 * half.asin(), tip) * at)?;
            let b = meet(a, *step, *self.tips.get(k + 1)?, *self.legs.get(k + 1)?, *side)?;
            out.push([a, b]);
            at = b;
        }
        Some(out)
    }

    /// How much wider the last dart is than the others.
    fn off(&self, wide: f64) -> Option<f64> {
        let last = self.laid(wide)?.last().map_or(self.ends[0], |s| s[1]);
        let tip = *self.tips.last()?;
        let sign = if self.way * (last - tip).cross(self.ends[1] - tip) < 0.0 { -1.0 } else { 1.0 };
        Some(sign * last.distance(self.ends[1]) - wide)
    }

    /// The darts all equally wide, or the last one as wide as `last`.
    fn solve(&self, last: Option<f64>) -> Option<Vec<[Point; 2]>> {
        let off = |w: f64| self.off(w).map(|o| last.map_or(o, |l| o + w - l));
        let most = self.ends[0].distance(self.ends[1]);
        let tries: Vec<(f64, f64)> = (0..=400).map(|k| 1.5 * most * f64::from(k) / 400.0).filter_map(|w| Some((w, off(w)?))).collect();
        let pair = tries.windows(2).find(|w| matches!(w, [a, b] if a.1 >= 0.0 && b.1 <= 0.0))?;
        let (mut lo, mut hi) = (pair.first()?.0, pair.last()?.0);
        for _ in 0..80 {
            let middle = 0.5 * (lo + hi);
            if off(middle)? > 0.0 { lo = middle } else { hi = middle }
        }
        self.laid(0.5 * (lo + hi))
    }
}

/// The point that is `r` from `a` and `s` from `b`, on the given side of the way from `a` to `b`.
fn meet(a: Point, r: f64, b: Point, s: f64, side: f64) -> Option<Point> {
    let v = b - a;
    let d = v.hypot();
    let x = (d * d + r * r - s * s) / (2.0 * d);
    let h = r * r - x * x;
    (h >= 0.0 && d > SAME).then(|| a + v / d * x + Vec2::new(-v.y, v.x) / d * h.sqrt() * side)
}

/// The motion that takes the way from `a` to `b` onto the one from `c` to `d`, equally long.
fn onto(a: Point, b: Point, c: Point, d: Point) -> Affine {
    let (v, w) = (b - a, d - c);
    let turn = if v.hypot() < SAME { 0.0 } else { v.cross(w).atan2(v.dot(w)) };
    Affine::translate(c - a) * Affine::rotate_about(turn, a)
}

/// Make `dart` of `piece` several darts as `how` says.
pub fn several(piece: &Piece, dart: &OpenDart, how: &Several) -> Result<SeveralDarts, ClosedError> {
    unlike(piece, dart, how, None)
}

/// The same with two darts of which one, the first in the order of the outline or the last, is as `wide` as said;
/// the other takes the rest.
pub fn unlike(piece: &Piece, dart: &OpenDart, how: &Several, wide: Option<(f64, bool)>) -> Result<SeveralDarts, ClosedError> {
    let good = (1..=6).contains(&how.count) && (1.0..=8.0).contains(&how.tips) && (0.0..=5.0).contains(&how.short);
    let fork = how.count == 2 && how.mouths == 0.0;
    if wide.is_some() && (how.count != 2 || fork) {
        return Err(ClosedError::Measure);
    }
    if !good || !(how.count == 1 || fork || (0.5..=8.0).contains(&how.mouths)) {
        return Err(ClosedError::Measure);
    }
    let mut line = piece.outline.clone();
    let (visit, dart) = find(&line, dart).ok_or(ClosedError::NoDart)?;
    let legs = dart.ends.map(|p| p.distance(dart.tip));
    if (legs[0] - legs[1]).abs() > EVENED
        || super::star::leg_line(&line, visit, true)
            .iter_segments()
            .chain(super::star::leg_line(&line, visit, false).iter_segments())
            .any(|s| crate::shape::bend(&s) > crate::shape::STRAIGHT)
    {
        return Err(ClosedError::NotAlike);
    }
    line.start_at(visit);
    // Closing turns what follows the dart back onto what leads up to it.
    let shut = Affine::rotate_about(-dart.angle * sense(&line), dart.tip);
    let way = sense(&line);
    let open = |part: f64| Affine::rotate_about(way * dart.angle * part, dart.tip);

    // The edge from the first dart to the last, with the dart closed, and what is left of the outline.
    let reach = 0.5 * how.mouths * (how.count - 1) as f64;
    let (before, after) = beside(&mut line, dart.ends, reach)?;
    let edge = closed_edge(&line, before, after, shut);
    let marks = marks(&edge, how)?;
    let down = (dart.ends[0] - dart.tip).normalize();
    // Seen along the outline, towards what follows the dart.
    let across = Vec2::new(-down.y, down.x) * way;
    let last = how.count - 1;
    let shift = |i: usize| i as f64 - 0.5 * last as f64;
    let tips: Vec<Point> = (0..how.count).map(|i| dart.tip + across * (shift(i) * how.tips) + down * how.short).collect();
    let long = (0..how.count).map(|i| marks.get(i).zip(tips.get(i)).map_or(0.0, |(m, t)| m.p.distance(*t))).collect::<Vec<_>>();
    if long.iter().any(|l| *l < 1.0) {
        return Err(ClosedError::Measure);
    }
    let steps = marks.windows(2).zip(tips.iter().skip(1)).map(|(m, t)| {
        let (a, b) = (m.first().map_or(*t, |k| k.p), m.last().map_or(*t, |k| k.p));
        (a.distance(b), if (*t - a).cross(b - a) < 0.0 { -1.0 } else { 1.0 })
    });
    let part = |i: usize| if last == 0 { 0.5 } else { i as f64 / last as f64 };
    let fan = Fan {
        steps: steps.collect(),
        tips: tips.iter().enumerate().map(|(i, t)| open(part(i)) * *t).collect(),
        legs: long,
        ends: [node(&line, before).p, node(&line, after).p],
        way,
    };
    let laid = match wide {
        Some((wide, false)) => fan.laid(wide).filter(|_| fan.off(wide).is_some_and(|o| o + wide > 0.1)),
        Some((wide, true)) => fan.solve(Some(wide)),
        None if fork => point_of(&fan, down),
        None => fan.solve(None),
    };
    let laid = laid.ok_or(ClosedError::Measure)?;
    let mut nodes: Vec<Node> = (after..=before).map(|i| node(&line, i)).collect();
    if let Some(k) = nodes.first_mut() {
        *k = k.without_in();
    }
    if let Some(k) = nodes.last_mut() {
        *k = k.without_out();
    }
    for (i, tip) in fan.tips.iter().enumerate() {
        nodes.push(Node::corner(*tip));
        let Some([a, b]) = laid.get(i) else { continue };
        nodes.extend(strip(&edge, &marks, i, *a, *b));
    }
    let outline = Line { nodes, closed: true };
    let darts: Vec<OpenDart> =
        (0..outline.nodes.len()).filter(|i| fan.tips.contains(&node(&outline, *i).p)).filter_map(|i| dart_at(&outline, i)).collect();
    if darts.len() != how.count {
        return Err(ClosedError::Measure);
    }
    Ok(SeveralDarts { piece: Piece { outline, inner: piece.inner.clone() }, darts })
}

/// Put points `reach` beside the dart's mouth on either side, and return which they are. The tip is point 0.
fn beside(line: &mut Line, ends: [Point; 2], reach: f64) -> Result<(usize, usize), ClosedError> {
    let n = line.nodes.len();
    let index = |line: &Line, p: Point, back: bool| {
        let n = line.nodes.len();
        (1..n).map(|k| if back { n - k } else { k }).find(|i| node(line, *i).p == p).ok_or(ClosedError::NoDart)
    };
    if reach < SAME {
        return Ok((index(line, ends[0], true)?, index(line, ends[1], false)?));
    }
    let at = place_from(line, index(line, ends[0], true)?, false, reach).map_err(|_| ClosedError::Measure)?;
    let before = line.insert(at.seg, at.t).ok_or(ClosedError::Measure)?;
    let at = place_from(line, index(line, ends[1], false)?, true, reach).map_err(|_| ClosedError::Measure)?;
    let count = line.nodes.len();
    let after = line.insert(at.seg, at.t).ok_or(ClosedError::Measure)?;
    let before = before + line.nodes.len() - count;
    if n < 4 || after >= before { Err(ClosedError::Measure) } else { Ok((before, after)) }
}

/// The edge from point `before` to the dart and on behind it to point `after`, with the dart closed.
fn closed_edge(line: &Line, before: usize, after: usize, shut: Affine) -> Line {
    let n = line.nodes.len();
    let legs = [true, false].map(|b| crate::cut::leg(line, 0, b).points);
    let mut nodes: Vec<Node> = (before..=n - legs[0]).map(|i| node(line, i)).collect();
    let mut rest = (legs[1]..=after).map(|i| node(line, i).turned(shut));
    if let (Some(k), Some(next)) = (nodes.last_mut(), rest.next()) {
        // The legs meet halfway when they are not quite equally long.
        let middle = k.p.midpoint(next.p);
        let moved = |h: Point, p: Point| if h == p { middle } else { h + (middle - p) };
        *k = Node::new(middle, moved(k.h_in, k.p), moved(next.h_out, next.p));
    }
    nodes.extend(rest);
    Line { nodes, closed: false }
}

/// A dart's place on the closed edge.
#[derive(Clone, Copy)]
struct Mark {
    p: Point,
    seg: usize,
    t: f64,
}

/// Where the darts start on the closed `edge`: from its one end to the other, evenly along it.
fn marks(edge: &Line, how: &Several) -> Result<Vec<Mark>, ClosedError> {
    let whole = crate::measure::length(edge);
    let first = edge.nodes.first().ok_or(ClosedError::Measure)?;
    if how.count == 1 || whole < SAME {
        return Ok(vec![Mark { p: first.p, seg: 0, t: 0.0 }; how.count]);
    }
    let from = crate::shape::Place { seg: 0, t: 0.0, p: first.p, distance: 0.0 };
    let at = |i: usize| {
        crate::points::along(edge, &from, true, whole * i as f64 / (how.count - 1) as f64).map(|(a, _)| Mark { p: a.p, seg: a.seg, t: a.t })
    };
    (0..how.count).map(at).collect::<Result<_, _>>().map_err(|_| ClosedError::Measure)
}

/// The closed edge from dart `i` to the next one, laid from `a` to `b`.
fn strip(edge: &Line, marks: &[Mark], i: usize, a: Point, b: Point) -> Vec<Node> {
    let (Some(from), Some(to)) = (marks.get(i), marks.get(i + 1)) else { return vec![] };
    if from.p.distance(to.p) < SAME {
        return vec![Node::corner(a)];
    }
    let mut part = edge.clone();
    // The later place first, so that the earlier one stays where it is.
    let Some(last) = part.insert(to.seg, to.t) else { return vec![] };
    let count = part.nodes.len();
    let within = if from.seg == to.seg && to.t > SAME { from.t / to.t } else { from.t };
    let Some(first) = part.insert(from.seg, within) else { return vec![] };
    let last = last + part.nodes.len() - count;
    let by = onto(from.p, to.p, a, b);
    let mut nodes: Vec<Node> = part.nodes.get(first..=last).unwrap_or(&[]).iter().map(|k| k.turned(by)).collect();
    if let Some(k) = nodes.first_mut() {
        *k = Node { p: a, ..k.without_in() };
    }
    if let Some(k) = nodes.last_mut() {
        *k = Node { p: b, ..k.without_out() };
    }
    nodes
}

/// Two darts that start at the same point of the edge: the cloth between them ends in a point there.
fn point_of(fan: &Fan, down: Vec2) -> Option<Vec<[Point; 2]>> {
    let (&[s, t], &[a, b]) = (fan.tips.as_slice(), fan.legs.as_slice()) else { return None };
    let side = if (t - s).cross(down) < 0.0 { -1.0 } else { 1.0 };
    let p = meet(s, a, t, b, side)?;
    Some(vec![[p, p]])
}
