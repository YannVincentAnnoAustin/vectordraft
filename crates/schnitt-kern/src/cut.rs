//! Cutting a piece from its edge to a point of its edge, and turning one of the two parts around
//! that point. This is how a dart is moved: the cut runs to the dart's tip, and turning a part
//! closes the old dart and opens a new one where the cut starts.
//!
//! The outline stays one closed line throughout. Seen along it, the tip `T` comes up once (or once
//! for every dart that ends there), and the cut starts at `s`: `T, …A…, s, …B…, T, …rest…`. Turning
//! part A about `T` gives `T, …A'…, s', T, s, …B…, T, …rest…`, and the same for B.

use std::f64::consts::{PI, TAU};

use kurbo::{Affine, BezPath, Line as Straight, ParamCurve, Point, Shape, Vec2};

use crate::measure::directions;
use crate::meet::{hits, winding};
use crate::shape::{Line, Node, Piece, SAME, STRAIGHT, bend, inside};

mod drawn;
pub use drawn::{DrawnError, dart_tips, drawn_cut};

/// The widest opening at the tip that still counts as a dart, not as an ordinary corner.
const WIDEST_DART: f64 = 75.0 * PI / 180.0;
/// The narrowest one.
const NARROWEST_DART: f64 = 0.01 * PI / 180.0;
/// Two dart legs whose lengths differ by less than this are equally long (cm).
const EQUAL_LEGS: f64 = 1e-4;
/// Legs that differ by up to this were meant to be equally long (cm): a drawing measures no finer.
/// Once closed, they meet halfway, so that the seam runs on without a step.
pub const EVENED: f64 = 0.05;
/// The turn that counts as "exactly closed" (radians).
const CLOSED: f64 = 1e-9;
/// How near something must be to the cut to touch it (cm).
const TOUCH: f64 = 1e-4;
/// Where a line inside the piece is looked at to tell which part it lies on, per segment.
const LOOKS: usize = 7;

/// Why a cut can't be made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CutError {
    #[error("The piece has no closed outline")]
    NoOutline,
    #[error("The line must start on the edge of the piece")]
    StartOffEdge,
    #[error("The line must end at a dart tip or on the edge of the piece")]
    TipInside,
    #[error("The line is too short")]
    TooShort,
    #[error("The line runs along the edge of the piece")]
    AlongEdge,
    #[error("The line crosses the outline")]
    Crosses,
    #[error("The line runs outside the piece")]
    Outside,
    #[error("There is no dart at the end of the line")]
    NoDart,
    #[error("The opening is wider than the line allows")]
    TooWide,
}

/// One of the two parts a cut makes: A follows the tip along the outline, B leads up to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    A,
    B,
}

impl Side {
    pub fn other(self) -> Self {
        match self {
            Side::A => Side::B,
            Side::B => Side::A,
        }
    }
}

/// How far to turn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Amount {
    /// Percent of the old dart: 100 closes it.
    Percent(f64),
    /// The opening of the new dart at the edge, measured straight across.
    Cm(f64),
    /// Degrees; positive opens the cut.
    Degrees(f64),
}

/// The dart that turning a part closes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dart {
    /// How far the part turns to close it (radians).
    pub angle: f64,
    /// The length of its leg on the part that turns, and of the other one.
    pub legs: (f64, f64),
    /// Both legs are straight, so that closing the dart can join them.
    pub straight: bool,
}

/// A line inside a turned piece.
#[derive(Clone, Debug, PartialEq)]
pub struct InnerPart {
    pub line: Line,
    /// The inner line it comes from; `None` for the line the closed dart leaves.
    pub from: Option<usize>,
    /// It is only a part of that line, which the cut divided.
    pub divided: bool,
    /// It turned along.
    pub moved: bool,
}

/// A piece after a part of it was turned.
#[derive(Clone, Debug, PartialEq)]
pub struct Turned {
    pub outline: Line,
    pub inner: Vec<InnerPart>,
    /// The turn the part made.
    pub by: Affine,
    /// The old dart is closed and its two legs are one line now.
    pub joined: bool,
    /// The step that stays at the seam (cm), when the joined legs differ by more than [`EVENED`].
    pub step: f64,
    /// By how much the joined legs differed (cm), when that was evened out: half on each side.
    pub evened: f64,
}

impl Turned {
    /// Where a place of the new outline was on the outline `old` before the turn. Ends that were evened
    /// out are a little beside it, so the nearer of the two places counts.
    pub fn back(&self, old: &Line, p: Point) -> Point {
        let far = |q: Point| old.nearest(q).map_or(f64::INFINITY, |n| n.distance);
        let turned = self.by.inverse() * p;
        if far(p) <= far(turned) { p } else { turned }
    }

    pub fn into_piece(self) -> Piece {
        Piece { outline: self.outline, inner: self.inner.into_iter().map(|i| i.line).collect() }
    }
}

/// A cut from the edge of a piece to its tip.
#[derive(Clone, Debug)]
pub struct Cut {
    /// The outline with points at both ends of the cut, starting at the tip.
    outline: Line,
    inner: Vec<Line>,
    /// Where the cut starts among the outline's points.
    start: usize,
    /// Where part B ends at the tip: the number of points when that is point 0 again.
    end: usize,
    /// 1 when the outline turns from x to y, otherwise -1.
    sense: f64,
    regions: [BezPath; 2],
}

impl Cut {
    /// A cut of `piece` from `start` to `tip`, which both lie on the outline or no farther than
    /// `reach` from it.
    pub fn plan(piece: &Piece, start: Point, tip: Point, reach: f64) -> Result<Self, CutError> {
        let mut outline = piece.outline.clone();
        if !outline.closed || outline.segments() < 2 || !outline.nodes.iter().all(|n| n.p.is_finite() && n.h_in.is_finite() && n.h_out.is_finite()) {
            return Err(CutError::NoOutline);
        }
        let tip_at = place(&mut outline, tip, reach).ok_or(CutError::TipInside)?;
        let t = node(&outline, tip_at).p;
        let start_at = place(&mut outline, start, reach).ok_or(CutError::StartOffEdge)?;
        let s = node(&outline, start_at).p;
        if s.distance(t) < 10.0 * SAME {
            return Err(CutError::TooShort);
        }
        check_inside(&outline, s, t)?;
        let start_at = visit_towards(&outline, start_at, t - s);
        // Start the outline at the last visit of the tip before the cut's start.
        let n = outline.nodes.len();
        let is_tip = |i: usize| node(&outline, i % n).p.distance(t) < SAME;
        let back = (1..n).find(|k| is_tip(start_at + n - k)).ok_or(CutError::TipInside)?;
        let ahead = (1..n).find(|k| is_tip(start_at + k)).ok_or(CutError::TipInside)?;
        outline.start_at((start_at + n - back) % n);
        let sense = if outline.signed_area() < 0.0 { -1.0 } else { 1.0 };
        let part = |nodes: &[Node]| {
            let mut nodes = nodes.to_vec();
            if let Some(last) = nodes.last_mut() {
                *last = last.without_out();
            }
            if let Some(first) = nodes.first_mut() {
                *first = first.without_in();
            }
            Line { nodes, closed: true }.to_path()
        };
        let mut round = outline.nodes.clone();
        round.extend(outline.nodes.first().copied());
        let regions = [part(round.get(..=back).unwrap_or(&[])), part(round.get(back..=back + ahead).unwrap_or(&[]))];
        Ok(Self { outline, inner: piece.inner.clone(), start: back, end: back + ahead, sense, regions })
    }

    pub fn tip(&self) -> Point {
        node(&self.outline, 0).p
    }

    pub fn start(&self) -> Point {
        node(&self.outline, self.start).p
    }

    /// The length of the cut: of both legs of the new dart.
    pub fn length(&self) -> f64 {
        self.start().distance(self.tip())
    }

    /// The part on `side`, bounded by the cut.
    pub fn region(&self, side: Side) -> &BezPath {
        match side {
            Side::A => &self.regions[0],
            Side::B => &self.regions[1],
        }
    }

    pub fn area(&self, side: Side) -> f64 {
        self.region(side).area().abs()
    }

    /// The smaller part, which turns unless the other one is chosen.
    pub fn smaller(&self) -> Side {
        if self.area(Side::B) < self.area(Side::A) { Side::B } else { Side::A }
    }

    pub fn contains(&self, side: Side, p: Point) -> bool {
        inside(self.region(side), p)
    }

    /// The dart that turning `side` closes, when there is one at the tip.
    pub fn dart(&self, side: Side) -> Option<Dart> {
        let n = self.outline.nodes.len();
        let visit = self.visit(side);
        let (before, after) = (leg(&self.outline, visit, true), leg(&self.outline, visit, false));
        let t = self.tip();
        let (back, out) = (before.end - t, after.end - t);
        // The opening outside the piece between the two legs.
        let open = if self.sense > 0.0 { turn_between(back, out) } else { turn_between(out, back) };
        // A dart that was turned past closed overlaps; it closes backwards.
        let angle = if open > TAU - WIDEST_DART && self.overlaps(before.end, after.end) { open - TAU } else { open };
        if n < 3 || !(NARROWEST_DART..=WIDEST_DART).contains(&angle.abs()) {
            return None;
        }
        let legs = (before.length, after.length);
        Some(Dart { angle, legs: if side == Side::A { (legs.1, legs.0) } else { legs }, straight: before.straight && after.straight })
    }

    /// Do two legs that end at `a` and `b` overlap, rather than bound a narrow strip of the piece?
    fn overlaps(&self, a: Point, b: Point) -> bool {
        let middle = self.tip().lerp(a.midpoint(b), 0.5);
        winding(&self.outline.to_path(), middle).abs() > 1
    }

    /// How far to turn `side` for `amount` (radians, positive opens the cut).
    pub fn angle_for(&self, amount: Amount, side: Side) -> Result<f64, CutError> {
        let angle = match amount {
            Amount::Percent(p) => self.dart(side).ok_or(CutError::NoDart)?.angle * p / 100.0,
            Amount::Degrees(d) => d.to_radians(),
            Amount::Cm(cm) => {
                let half = cm / (2.0 * self.length());
                if half.abs() > 1.0 {
                    return Err(CutError::TooWide);
                }
                2.0 * half.asin()
            }
        };
        if angle.is_finite() && angle.abs() <= PI { Ok(angle) } else { Err(CutError::TooWide) }
    }

    /// The opening at the edge that turning by `angle` makes (cm).
    pub fn opening(&self, angle: f64) -> f64 {
        2.0 * self.length() * (angle / 2.0).sin()
    }

    /// The turn of `side` by `angle`, positive opens the cut.
    pub fn motion(&self, side: Side, angle: f64) -> Affine {
        let way = match side {
            Side::A => -self.sense,
            Side::B => self.sense,
        };
        Affine::rotate_about(way * angle, self.tip())
    }

    /// How far a pointer that moves from `from` to `to` turns `side` (radians, positive opens).
    pub fn angle_between(&self, side: Side, from: Point, to: Point) -> f64 {
        let (a, b) = (from - self.tip(), to - self.tip());
        let way = if side == Side::A { -self.sense } else { self.sense };
        way * a.cross(b).atan2(a.dot(b))
    }

    fn visit(&self, side: Side) -> usize {
        match side {
            Side::A => 0,
            Side::B => self.end % self.outline.nodes.len(),
        }
    }

    /// Turn `side` by `angle` (radians, positive opens the cut).
    pub fn turn(&self, side: Side, angle: f64) -> Turned {
        let by = self.motion(side, angle);
        if angle.abs() < CLOSED {
            let inner = self.inner.iter().enumerate();
            return Turned {
                outline: self.outline.clone(),
                inner: inner.map(|(i, line)| InnerPart { line: line.clone(), from: Some(i), divided: false, moved: false }).collect(),
                by,
                joined: false,
                step: 0.0,
                evened: 0.0,
            };
        }
        let (mut nodes, visit) = self.turned_nodes(side, by);
        let mut inner = self.turned_inner(side, by);
        let mut joined = false;
        let (mut step, mut evened) = (0.0, 0.0);
        if let Some(d) = self.dart(side).filter(|d| d.straight && (d.angle - angle).abs() < CLOSED)
            && let Some(old) = join_legs(&mut nodes, visit)
        {
            inner.push(InnerPart { line: old, from: None, divided: false, moved: false });
            joined = true;
            let differ = (d.legs.0 - d.legs.1).abs();
            if differ > EVENED {
                step = differ;
            } else if differ >= EQUAL_LEGS {
                evened = differ;
            }
        }
        Turned { outline: Line { nodes, closed: true }, inner, by, joined, step, evened }
    }

    /// The outline's points after the turn, and where the visit of the tip is whose dart it closed.
    fn turned_nodes(&self, side: Side, by: Affine) -> (Vec<Node>, usize) {
        let n = self.outline.nodes.len();
        let mut nodes = Vec::with_capacity(n + 3);
        let moves = |i: usize| match side {
            Side::A => i > 0 && i < self.start,
            Side::B => i > self.start && i < self.end,
        };
        let turned_handle = |h: Point, p: Point| if h == p { p } else { by * h };
        for (i, node) in self.outline.nodes.iter().enumerate() {
            let mut k = *node;
            if i == 0 {
                if side == Side::A {
                    k.h_out = turned_handle(k.h_out, k.p);
                    k.smooth = false;
                }
                if side == Side::B && self.end == n {
                    k.h_in = turned_handle(k.h_in, k.p);
                    k.smooth = false;
                }
            } else if i == self.end {
                if side == Side::B {
                    k.h_in = turned_handle(k.h_in, k.p);
                    k.smooth = false;
                }
            } else if i == self.start {
                let (first, second) = (k.without_out(), k.without_in());
                let (first, second) = if side == Side::A { (first.turned(by), second) } else { (first, second.turned(by)) };
                nodes.extend([first, Node::corner(self.tip()), second]);
                continue;
            } else if moves(i) {
                k = k.turned(by);
            }
            nodes.push(k);
        }
        // The cut added two points before the visit that ends part B.
        let visit = if side == Side::A || self.end == n { 0 } else { self.end + 2 };
        (nodes, visit)
    }

    fn turned_inner(&self, side: Side, by: Affine) -> Vec<InnerPart> {
        let mut out = vec![];
        for (i, line) in self.inner.iter().enumerate() {
            let parts = divide(line, self.start(), self.tip());
            let divided = parts.len() > 1;
            for part in parts {
                let moved = self.lies_on(&part, side);
                let line = if moved { part.turned(by) } else { part };
                out.push(InnerPart { line, from: Some(i), divided, moved });
            }
        }
        out
    }

    /// Does most of `line` lie on part `side`?
    fn lies_on(&self, line: &Line, side: Side) -> bool {
        let region = self.region(side);
        let mut on = 0usize;
        let mut all = 0usize;
        for s in line.iter_segments() {
            for k in 1..=LOOKS {
                all += 1;
                on += usize::from(inside(region, s.eval(k as f64 / (LOOKS + 1) as f64)));
            }
        }
        2 * on > all
    }
}

fn node(line: &Line, i: usize) -> Node {
    line.nodes.get(i).copied().unwrap_or(Node::corner(Point::ZERO))
}

/// The point of `outline` at `p`: one that is there, or a new one on the nearest segment.
pub(crate) fn place(outline: &mut Line, p: Point, reach: f64) -> Option<usize> {
    let near = |q: Point| q.distance(p);
    let nearest = (0..outline.nodes.len()).min_by(|a, b| near(node(outline, *a).p).total_cmp(&near(node(outline, *b).p)))?;
    if near(node(outline, nearest).p) <= SAME.max(reach.min(TOUCH)) {
        return Some(nearest);
    }
    let at = outline.nearest(p)?;
    if at.distance > reach.max(SAME) {
        return None;
    }
    outline.insert(at.seg, at.t)
}

/// Of the times the outline passes through point `i`, the one whose inside `towards` points into.
pub(crate) fn visit_towards(outline: &Line, i: usize, towards: Vec2) -> usize {
    let p = node(outline, i).p;
    let sense = if outline.signed_area() < 0.0 { -1.0 } else { 1.0 };
    let visits: Vec<usize> = (0..outline.nodes.len()).filter(|k| node(outline, *k).p.distance(p) < SAME).collect();
    let into = |k: &usize| match directions(outline, *k) {
        (Some(arrive), Some(leave)) => {
            let (out, back) = (leave, -arrive);
            if sense > 0.0 { turn_between(out, towards) < turn_between(out, back) } else { turn_between(back, towards) < turn_between(back, out) }
        }
        _ => false,
    };
    visits.into_iter().find(into).unwrap_or(i)
}

/// The angle from `a` to `b` in the direction from x to y, 0 to 2π.
fn turn_between(a: Vec2, b: Vec2) -> f64 {
    a.cross(b).atan2(a.dot(b)).rem_euclid(TAU)
}

pub(crate) fn check_inside(outline: &Line, s: Point, t: Point) -> Result<(), CutError> {
    let middle = s.midpoint(t);
    if outline.nearest(middle).is_none_or(|n| n.distance < TOUCH) {
        return Err(CutError::AlongEdge);
    }
    let v = t - s;
    let len = v.hypot();
    let along = |p: Point| (p - s).dot(v) / len;
    let between = |p: Point| along(p) > TOUCH && along(p) < len - TOUCH;
    let touches = |p: Point| ((p - s).cross(v) / len).abs() < TOUCH && between(p) && p.distance(s) > TOUCH && p.distance(t) > TOUCH;
    if outline.nodes.iter().any(|n| touches(n.p)) {
        return Err(CutError::Crosses);
    }
    let cut = Straight::new(s, t);
    for seg in outline.iter_segments() {
        if hits(&seg, cut).iter().any(|h| between(cut.eval(h.on_line))) {
            return Err(CutError::Crosses);
        }
    }
    if inside(&outline.to_path(), middle) { Ok(()) } else { Err(CutError::Outside) }
}

struct Leg {
    end: Point,
    length: f64,
    straight: bool,
    /// How many points it has after the tip.
    points: usize,
}

/// The leg of the dart at point `visit`: the straight run of segments that leads up to it
/// (`before`) or away from it, or the one curve there.
fn leg(line: &Line, visit: usize, before: bool) -> Leg {
    let n = line.nodes.len();
    let step = |k: usize| if before { (visit + n - k % n) % n } else { (visit + k) % n };
    let segment = |k: usize| line.segment(if before { step(k + 1) } else { step(k) });
    let t = node(line, visit).p;
    let first = node(line, step(1)).p;
    let straight = segment(0).is_some_and(|s| bend(&s) <= STRAIGHT);
    let mut leg = Leg { end: first, length: first.distance(t), straight, points: 1 };
    if !straight || leg.length < SAME {
        return leg;
    }
    let v = (first - t) / leg.length;
    for k in 1..n.saturating_sub(1) {
        let p = node(line, step(k + 1)).p;
        let farther = (p - t).dot(v) > leg.length;
        if !farther || (p - t).cross(v).abs() > STRAIGHT || segment(k).is_none_or(|s| bend(&s) > STRAIGHT) {
            break;
        }
        leg = Leg { end: p, length: p.distance(t), straight, points: k + 1 };
    }
    leg
}

/// Take the closed dart at point `visit` out of the outline: its legs become one line inside the
/// piece, which is returned.
fn join_legs(nodes: &mut Vec<Node>, visit: usize) -> Option<Line> {
    let mut line = Line { nodes: std::mem::take(nodes), closed: true };
    line.start_at(visit);
    let (before, after) = (leg(&line, 0, true), leg(&line, 0, false));
    let n = line.nodes.len();
    if before.points + after.points + 1 >= n {
        *nodes = line.nodes;
        return None;
    }
    let t = node(&line, 0).p;
    let (last, first) = (node(&line, n - before.points), node(&line, after.points));
    let even = last.p.distance(first.p) <= EVENED;
    let end = if even { last.p.midpoint(first.p) } else { [first.p, last.p][usize::from(before.length > after.length)] };
    let old = Line::polyline([end, t]);
    let kept = line.nodes.get(after.points + 1..n - before.points).unwrap_or(&[]).to_vec();
    if even {
        // The handles move with their points, so that the seam keeps its shape.
        let moved = |h: Point, p: Point| if h == p { end } else { h + (end - p) };
        nodes.push(Node { p: end, h_in: moved(last.h_in, last.p), h_out: moved(first.h_out, first.p), smooth: false });
    } else {
        nodes.extend([last.without_out(), first.without_in()]);
    }
    nodes.extend(kept);
    Some(old)
}

/// The parts of `line` that the cut from `s` to `t` divides it into: itself when they don't meet.
fn divide(line: &Line, s: Point, t: Point) -> Vec<Line> {
    let cut = Straight::new(s, t);
    let mut at: Vec<Point> = vec![];
    for seg in line.iter_segments() {
        if bend(&seg) < TOUCH && (seg.p3 - seg.p0).cross(t - s).abs() < 1e-9 * (t - s).hypot() {
            continue; // Parallel to the cut: it lies on it or never meets it.
        }
        at.extend(hits(&seg, cut).iter().map(|h| cut.eval(h.on_line)));
    }
    // A line through an end of the cut meets it there, however the crossing is rounded.
    for end in [s, t] {
        if line.nearest(end).is_some_and(|n| n.distance < TOUCH) {
            at.push(end);
        }
    }
    divide_at(line, &at)
}

/// The parts of `line` between the places `at` on it: itself when none of them divides it.
pub(crate) fn divide_at(line: &Line, at: &[Point]) -> Vec<Line> {
    let whole = line;
    let mut line = whole.clone();
    let mut places: Vec<usize> = vec![];
    for p in at {
        let Some(near) = line.nearest(*p) else { continue };
        let count = line.nodes.len();
        let Some(i) = line.insert(near.seg, near.t) else { continue };
        if line.nodes.len() > count {
            places.iter_mut().filter(|k| **k >= i).for_each(|k| *k += 1);
        }
        places.push(i);
    }
    places.sort_unstable();
    places.dedup();
    if line.closed {
        if places.len() < 2 {
            return vec![whole.clone()];
        }
        let first = places.first().copied().unwrap_or(0);
        line.start_at(first);
        let begin = line.nodes.first().copied();
        line.nodes.extend(begin);
        line.closed = false;
        places.iter_mut().for_each(|k| *k -= first);
    }
    let last = line.nodes.len().saturating_sub(1);
    places.retain(|k| *k > 0 && *k < last);
    if places.is_empty() && !whole.closed {
        return vec![whole.clone()];
    }
    let mut parts = vec![];
    let mut from = 0;
    for to in places.into_iter().chain([last]) {
        let mut nodes = line.nodes.get(from..=to).unwrap_or(&[]).to_vec();
        if let Some(n) = nodes.first_mut() {
            *n = n.without_in();
        }
        if let Some(n) = nodes.last_mut() {
            *n = n.without_out();
        }
        parts.push(Line { nodes, closed: false });
        from = to;
    }
    parts
}
