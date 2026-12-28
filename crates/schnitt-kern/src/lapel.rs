//! The lapel collar: the front goes on past its centre front into a lapel, and the collar is drawn on
//! at the roll line, as long along its seam as the necks of front and back. The collar's upper layer
//! and the facing are cut a little larger, so that they roll over the lower ones.

use kurbo::{CubicBez, ParamCurveArclen, Point, Vec2};

use crate::facing::{Facing, part_with, run_through};
use crate::measure::{Seam, directions, place_on, seams};
use crate::placket::{buttons, facing_edge, shoulder_of};
use crate::seam;
use crate::shape::{Line, Node, Piece, STRAIGHT, backwards, bend, crosses_itself};

/// How far down the new neckline from the shoulder the collar begins to bend (cm). The seam between
/// collar and lapel begins no higher.
pub const TURNS: f64 = 4.0;
/// What the stand is higher at the centre back than at the shoulder (cm).
const HIGHER: f64 = 0.5;
/// How far below the lapel's start the first button is (cm).
const FIRST: f64 = 0.5;
/// How much of the centre front has to stay below the lapel's start (cm).
const LEAST: f64 = 1.0;
/// The neck's ends count as equally high below this: it is a whole back neck, not half of one (cm).
const LEVEL: f64 = 0.3;
/// How far lines are drawn on to be cut off at the edge (cm).
const BEYOND: f64 = 200.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shape {
    /// The lapel's upper edge goes on along the seam of the collar and falls.
    #[default]
    Notched,
    /// The lapel's corner points up beside the collar.
    Peaked,
}

impl Shape {
    pub const ALL: [Self; 2] = [Self::Notched, Self::Peaked];

    pub fn key(self) -> &'static str {
        match self {
            Self::Notched => "notched",
            Self::Peaked => "peaked",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.key() == key)
    }

    /// The directions of the collar's seam, of the lapel's upper edge and of the collar's front edge:
    /// degrees up from square to the roll line.
    fn slopes(self) -> [f64; 3] {
        match self {
            Self::Notched => [-30.0, -30.0, 15.0],
            Self::Peaked => [-37.0, 25.0, 34.0],
        }
    }
}

/// The measures (cm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measures {
    pub shape: Shape,
    /// How far the front goes on past the centre front; 0 for one that has its overlap.
    pub overlap: f64,
    /// How much wider the neck gets at the shoulder, on front and back.
    pub wider: f64,
    /// The stand's height at the shoulder.
    pub stand: f64,
    /// The collar's height at the centre back from the roll line to its edge.
    pub collar: f64,
    /// What the collar is swung out by beyond its height: more makes its outer edge longer.
    pub spring: f64,
    /// The lapel's width, square to the roll line.
    pub width: f64,
    /// How far down the neckline from the shoulder the collar's seam turns off into the lapel.
    pub gorge: f64,
    /// The length of the lapel's upper edge beside the collar, and of the collar's front edge.
    pub notch: f64,
    pub front: f64,
    /// How far before and behind the corners of lapel and collar their rounding begins; 0 for none.
    pub round: f64,
    /// What the upper collar and the facing are larger at their outer edges.
    pub roll: f64,
    /// The facing's width from the centre front, 0 for none, and what it takes of the shoulder.
    pub facing: f64,
    pub shoulder: f64,
    pub buttons: usize,
    pub spacing: f64,
    pub hole: f64,
}

impl Default for Measures {
    fn default() -> Self {
        Self {
            shape: Shape::Notched,
            overlap: 2.0,
            wider: 0.0,
            stand: 2.0,
            collar: 4.0,
            spring: 0.5,
            width: 7.0,
            gorge: 5.0,
            notch: 3.5,
            front: 3.5,
            round: 0.0,
            roll: 0.5,
            facing: 7.0,
            shoulder: 3.0,
            buttons: 3,
            spacing: 8.0,
            hole: 2.0,
        }
    }
}

/// Why there is no lapel collar.
#[derive(Clone, Copy, Debug, PartialEq, thiserror::Error)]
pub enum LapelError {
    #[error("The piece has no closed outline")]
    NoOutline,
    #[error("The front edge must be straight where the lapel begins")]
    NotStraight,
    #[error("The lapel begins too near to the end of the front edge")]
    NearEnd,
    #[error("The neck cannot be made wider by this much: the shoulder is too short")]
    ShortShoulder,
    #[error("Click the neck of half a back piece: a whole one cannot be made wider here")]
    WholeBack,
    #[error("The lapel has no room here: begin it lower or make it narrower")]
    NoRoom,
    #[error("The collar's seam is too short for this lapel: make the lapel wider or its upper edge shorter")]
    NoSeam,
    #[error("The facing does not fit on the piece")]
    NoFacing,
}

/// The back with its neck as wide as the front's, and how long half of the neck is.
#[derive(Clone, Debug, PartialEq)]
pub struct Back {
    pub outline: Line,
    /// For each segment of the outline, the piece's segment it lies on or takes the place of.
    pub segments: Vec<Option<usize>>,
    pub neck: f64,
}

/// Half of the collar, from its centre back to its front edge.
#[derive(Clone, Debug, PartialEq)]
pub struct Collar {
    pub outline: Line,
    /// Where it folds over.
    pub roll: Line,
    /// Where the shoulder seam meets it.
    pub at_shoulder: Point,
    /// A place in the middle of it, and the direction of its centre back.
    pub middle: Point,
    pub centre: Vec2,
}

/// A front with a lapel, and what belongs to it, all where it lies on the piece.
#[derive(Clone, Debug, PartialEq)]
pub struct Lapel {
    pub outline: Line,
    /// For each segment of the outline, the piece's segment it lies on or takes the place of.
    pub segments: Vec<Option<usize>>,
    pub centre: Line,
    pub roll: Line,
    /// The crosses of the buttons, two strokes each.
    pub crosses: Vec<Line>,
    pub holes: Vec<Line>,
    pub facing: Option<Facing>,
    pub under: Collar,
    pub upper: Collar,
    /// Where the lapel begins on the edge, and where the collar ends on it.
    pub begins: Point,
    pub ends: Point,
    /// The way down along the centre front.
    pub down: Vec2,
    /// How long the front's part of the collar's seam is (cm).
    pub neck: f64,
}

/// How many segments seam `s` of a closed line with `n` points has.
fn count(s: &Seam, n: usize) -> usize {
    if s.to > s.from { s.to - s.from } else { s.to + n - s.from }
}

/// `line` with its corner `i` rounded, still beginning at the same point.
fn round(line: &Line, i: usize, reach: f64) -> Result<Line, LapelError> {
    let mut made = seam::round(line, i, reach).map_err(|_| LapelError::NoRoom)?;
    let first = line.nodes.first().and_then(|f| made.nodes.iter().position(|n| n.p.distance(f.p) < STRAIGHT));
    made.start_at(first.ok_or(LapelError::NoRoom)?);
    Ok(made)
}

/// Is `s` a straight seam of `line`?
pub fn straight(line: &Line, s: &Seam) -> bool {
    let (n, along) = (line.nodes.len(), s.end - s.start);
    let off = |p: Point| along.cross(p - s.start) / along.hypot().max(STRAIGHT);
    along.hypot() >= 10.0 * STRAIGHT
        && (0..count(s, n)).filter_map(|k| line.segment((s.from + k) % n)).all(|c| bend(&c) <= STRAIGHT && off(c.p3).abs() <= STRAIGHT)
}

/// The points of a closed line from `first` round to `last`, both included, and what `from` says of the
/// segments between them.
fn stretch(line: &Line, from: &[Option<usize>], first: usize, last: usize) -> (Vec<Node>, Vec<Option<usize>>) {
    let n = line.nodes.len();
    let steps = (last + n - first) % n;
    let at = |k: usize| (first + k) % n;
    let mut nodes: Vec<Node> = (0..=steps).filter_map(|k| line.nodes.get(at(k)).copied()).collect();
    if let Some(n) = nodes.first_mut() {
        *n = n.without_in();
    }
    if let Some(n) = nodes.last_mut() {
        *n = n.without_out();
    }
    (nodes, (0..steps).map(|k| from.get(at(k)).copied().flatten()).collect())
}

/// `line` run the other way, with what `from` says of its segments.
pub(crate) fn turned_back(line: &Line, from: &[Option<usize>]) -> (Line, Vec<Option<usize>>) {
    let n = from.len();
    (backwards(line), (0..n).map(|j| from.get((2 * n - 2 - j) % n).copied().flatten()).collect())
}

/// Widen the neck of the back, its seam number `seam`, by `wider` at the shoulder and by half as much at
/// the centre back. The neck keeps its shape. Its shoulder is the end farther up on the page.
pub fn back(piece: &Piece, seam: usize, wider: f64) -> Result<Back, LapelError> {
    let old = &piece.outline;
    let own: Vec<Option<usize>> = (0..old.segments()).map(Some).collect();
    let s = *seams(old).get(seam).filter(|_| old.closed).ok_or(LapelError::NoOutline)?;
    let whole = (s.start.y - s.end.y).abs() < LEVEL;
    if wider <= 0.0 {
        return Ok(Back { outline: old.clone(), segments: own, neck: if whole { 0.5 * s.length } else { s.length } });
    }
    if whole {
        return Err(LapelError::WholeBack);
    }
    // The neck runs from the centre back up to the shoulder.
    if s.start.y < s.end.y {
        let (line, from) = turned_back(old, &own);
        let same = |t: &Seam| t.start.distance(s.end) < STRAIGHT && t.end.distance(s.start) < STRAIGHT;
        let seam = seams(&line).iter().position(same).ok_or(LapelError::NoOutline)?;
        let made = back(&Piece { outline: line, inner: vec![] }, seam, wider)?;
        let segments = made.segments.iter().map(|i| i.and_then(|i| from.get(i).copied().flatten())).collect::<Vec<_>>();
        let (outline, segments) = turned_back(&made.outline, &segments);
        return Ok(Back { outline, segments, neck: made.neck });
    }
    let all = seams(old);
    let shoulder = all.get((seam + 1) % all.len()).filter(|t| t.length > wider + LEAST).ok_or(LapelError::ShortShoulder)?;
    let to = place_on(old, shoulder, wider);
    let down = -directions(old, s.from).0.ok_or(LapelError::NoOutline)?.normalize();
    let across = Vec2::new(-down.y, down.x);
    let (n, by) = (old.nodes.len(), 0.5 * wider);
    // Every point of the neck by its share of the way across and up.
    let (was, now) = (s.end - s.start, to - s.start);
    let (wide, high) = (now.dot(across) / was.dot(across), (now.dot(down) - by) / was.dot(down));
    if !(wide.is_finite() && high.is_finite() && wide > 0.0 && high > 0.0) {
        return Err(LapelError::ShortShoulder);
    }
    let moved = |p: Point| {
        let v = p - s.start;
        s.start + wide * v.dot(across) * across + (by + high * v.dot(down)) * down
    };
    let (mut line, mut from) = (old.clone(), own);
    let steps = count(&s, n);
    let neck: Vec<Node> = (0..=steps).filter_map(|k| old.nodes.get((s.from + k) % n).copied()).collect();
    let new = |k: &Node| Node { p: moved(k.p), h_in: moved(k.h_in), h_out: moved(k.h_out), ..*k };
    // Divide the shoulder first: what is before the new place goes.
    let on = line.nearest(to).ok_or(LapelError::NoOutline)?;
    let at = line.insert(on.seg, on.t).ok_or(LapelError::ShortShoulder)?;
    let mut first = s.from;
    if line.nodes.len() > n {
        from.insert(at, from.get(on.seg).copied().flatten());
        first += usize::from(at <= first);
    }
    let (mut nodes, mut segments) = stretch(&line, &from, at, first);
    let neck: Vec<Node> = neck.iter().map(new).collect();
    let ([start, .., end], Some(a), Some(b)) = (neck.as_slice(), nodes.last().copied(), nodes.first().copied()) else {
        return Err(LapelError::NoOutline);
    };
    if let Some(k) = nodes.last_mut() {
        *k = Node { p: start.p, h_in: if a.h_in == a.p { start.p } else { a.h_in }, h_out: start.h_out, ..a };
    }
    if let Some(k) = nodes.first_mut() {
        *k = Node { h_in: end.h_in, ..b };
    }
    nodes.extend(neck.iter().skip(1).take(steps - 1));
    segments.extend((0..steps).map(|k| Some((s.from + k) % n)));
    let outline = Line { nodes, closed: true };
    if crosses_itself(&outline) {
        return Err(LapelError::ShortShoulder);
    }
    let last = segments.len();
    let neck = (last - steps..last).map(|i| crate::measure::segment_length(&outline, i)).sum();
    Ok(Back { outline, segments, neck })
}

/// The places and directions the lapel and its collar are drawn from.
struct Plan {
    /// The neck's new end at the shoulder.
    a: Point,
    /// Along the roll line upwards, and square to it off the piece.
    up: Vec2,
    square: Vec2,
    /// Where the collar's seam turns off the neckline, crosses the roll line and ends.
    gorge: Point,
    crosses: Point,
    ends: Point,
    shape: Shape,
}

impl Plan {
    fn new(m: &Measures, a: Point, along_shoulder: Vec2, begins: Point, out: Vec2) -> Result<Self, LapelError> {
        let over = a - m.stand * along_shoulder;
        let up = (over - begins).normalize();
        let square = Vec2::new(-up.y, up.x);
        let square = if square.dot(out) < 0.0 { -square } else { square };
        // The new neckline runs beside the roll line, that far from it.
        let beside = (over - a).dot(square);
        let gorge = a - m.gorge.max(TURNS) * up;
        let plan = Self { a, up, square, gorge, crosses: gorge, ends: gorge, shape: m.shape };
        let [seam, edge, _] = m.shape.slopes();
        let reach = |slope: f64, far: f64| far / slope.to_radians().cos();
        let crosses = gorge + reach(seam, beside) * plan.way(seam);
        let ends = gorge + reach(seam, beside + m.width - m.notch * edge.to_radians().cos()) * plan.way(seam);
        if !(up.is_finite() && beside > 0.0) || (ends - crosses).dot(square) < 0.5 {
            return Err(LapelError::NoSeam);
        }
        let plan = Self { crosses, ends, ..plan };
        let low = (plan.corner(m.notch) - begins).dot(up).min((crosses - begins).dot(up));
        if low < LEAST { Err(LapelError::NoRoom) } else { Ok(plan) }
    }

    /// The direction `degrees` up from square to the roll line.
    fn way(&self, degrees: f64) -> Vec2 {
        let (sin, cos) = degrees.to_radians().sin_cos();
        cos * self.square + sin * self.up
    }

    /// The lapel's corner, `far` from where the collar ends.
    fn corner(&self, far: f64) -> Point {
        self.ends + far * self.way(self.shape.slopes()[1])
    }

    /// The collar for a back neck `neck` long, its outer edges `more` farther out than typed.
    fn collar(&self, m: &Measures, neck: f64, more: f64) -> Result<Collar, LapelError> {
        let pivot = self.a - TURNS * self.up;
        let beside = (self.crosses - self.gorge).dot(self.square);
        // The back neck up from the shoulder to the roll line, then swung away from it.
        let rise = (neck * neck - beside * beside).max(0.0).sqrt();
        let top = self.a + beside * self.square + rise * self.up;
        let radius = top.distance(pivot);
        let swing = 2.0 * ((m.collar + m.spring) / (2.0 * radius)).min(0.7).asin();
        let lean = (top - pivot).dot(self.square).atan2((top - pivot).dot(self.up));
        // Leaning off the roll line towards the piece.
        let at = |angle: f64| angle.cos() * self.up - angle.sin() * self.square;
        let angle = swing - lean;
        let (chord, end) = (at(angle), at(2.0 * angle));
        let reach = radius / (3.0 * angle.cos().max(0.3));
        let seam = CubicBez::new(pivot, pivot + reach * self.up, pivot + radius * chord - reach * end, pivot + radius * chord);
        // As long as the neck exactly: about the point where it begins it only grows.
        let grow = (neck + TURNS) / seam.arclen(1e-9);
        let far = |p: Point| pivot + grow * (p - pivot);
        let (h_out, h_in, back) = (far(seam.p1), far(seam.p2), far(seam.p3));

        // Along the centre back, away from the seam.
        let centre = Vec2::new(-end.y, end.x);
        let centre = if centre.dot(self.square) < 0.0 { -centre } else { centre };
        let fold = back + (m.stand + HIGHER) * centre;
        let edge = back + (m.stand + HIGHER + m.collar + more) * centre;
        let tip = self.ends + (m.front + more) * self.way(self.shape.slopes()[2]);
        let outer = edge.distance(tip) / 3.0;
        if (edge - tip).dot(end) < LEAST {
            return Err(LapelError::NoRoom);
        }
        let mut nodes = vec![
            Node::new(pivot, pivot, h_out),
            Node::new(back, h_in, back),
            Node::new(edge, edge, edge - outer * end),
            Node::new(tip, tip + outer * (edge - outer * end - tip).normalize(), tip),
            Node::corner(self.ends),
        ];
        if self.gorge.distance(pivot) > 1e-6 {
            nodes.push(Node::corner(self.gorge));
        }
        let mut outline = Line { nodes, closed: true };
        if m.round > 0.0 {
            outline = round(&outline, 3, m.round)?;
        }
        if crosses_itself(&outline) {
            return Err(LapelError::NoRoom);
        }
        let bow = fold.distance(self.crosses) / 3.0;
        let roll = Line {
            nodes: vec![Node::new(self.crosses, self.crosses, self.crosses + bow * self.up), Node::new(fold, fold - bow * end, fold)],
            closed: false,
        };
        let seam = Line { nodes: outline.nodes.iter().take(2).copied().collect(), closed: false };
        let at_shoulder = seams(&seam).first().map(|s| place_on(&seam, s, TURNS)).ok_or(LapelError::NoRoom)?;
        let middle = place_on(&roll, seams(&roll).first().ok_or(LapelError::NoRoom)?, 0.5 * fold.distance(self.crosses)) + 0.3 * m.collar * centre;
        Ok(Collar { outline, roll, at_shoulder, middle, centre })
    }
}

/// Give the front `piece` a lapel that begins `at` below the upper end of its straight front edge, the
/// seam number `seam`, and draw the collar for a back neck of which half is `neck` long. The upper end
/// is the one farther up on the page (y points down). The lines drawn on the piece stay as they are.
pub fn lapel(piece: &Piece, seam: usize, at: f64, neck: f64, m: &Measures) -> Result<Lapel, LapelError> {
    let old = &piece.outline;
    let all = seams(old);
    let s = *all.get(seam).filter(|_| old.closed && all.len() > 2).ok_or(LapelError::NoOutline)?;
    if !straight(old, &s) {
        return Err(LapelError::NotStraight);
    }
    // The front edge runs upwards, to the neck and on to the shoulder.
    if s.start.y <= s.end.y {
        let own: Vec<Option<usize>> = (0..old.segments()).map(Some).collect();
        let (line, from) = turned_back(old, &own);
        let same = |t: &Seam| t.start.distance(s.end) < STRAIGHT && t.end.distance(s.start) < STRAIGHT;
        let seam = seams(&line).iter().position(same).ok_or(LapelError::NoOutline)?;
        let mut made = lapel(&Piece { outline: line, inner: piece.inner.clone() }, seam, at, neck, m)?;
        let named = |i: &Option<usize>| i.and_then(|i| from.get(i).copied().flatten());
        let segments: Vec<_> = made.segments.iter().map(named).collect();
        (made.outline, made.segments) = turned_back(&made.outline, &segments);
        if let Some(f) = &mut made.facing {
            let segments: Vec<_> = f.segments.iter().map(named).collect();
            (f.piece.outline, f.segments) = turned_back(&f.piece.outline, &segments);
        }
        return Ok(made);
    }
    if !(0.0..=s.length - LEAST).contains(&at) {
        return Err(LapelError::NearEnd);
    }
    let down = (s.start - s.end).normalize();
    let out = Vec2::new(-down.y, down.x);
    let out = if old.signed_area() > 0.0 { -out } else { out };
    // Off the piece: the outline runs up here.
    let out = if crate::shape::inside(&old.to_path(), s.start.midpoint(s.end) + 0.01 * out) { -out } else { out };

    let shoulder = shoulder_of(&all, seam, false).filter(|t| t.length > m.wider + LEAST).ok_or(LapelError::ShortShoulder)?;
    let a = place_on(old, shoulder, m.wider);
    let along = (place_on(old, shoulder, m.wider + 0.5) - a).normalize();
    let begins = s.end + at * down + m.overlap * out;
    let plan = Plan::new(m, a, along, begins, out)?;

    // The outline from the shoulder round to the front edge's lower end, then the new edge and the lapel.
    let n = old.nodes.len();
    let (mut line, mut from) = (old.clone(), (0..n).map(Some).collect::<Vec<_>>());
    let on = line.nearest(a).ok_or(LapelError::NoOutline)?;
    let first = line.insert(on.seg, on.t).ok_or(LapelError::ShortShoulder)?;
    let mut last = s.from;
    if line.nodes.len() > n {
        from.insert(first, from.get(on.seg).copied().flatten());
        last += usize::from(first <= last);
    }
    let kept = stretch(&line, &from, first, last);
    let front = |more: f64| -> Result<(Line, Vec<Option<usize>>), LapelError> {
        let (mut nodes, mut segments) = kept.clone();
        let (edge, neck) = (Some(s.from), Some(s.to % n));
        if m.overlap > 0.0 {
            segments.push(segments.last().copied().flatten());
            nodes.push(Node::corner(s.start + m.overlap * out));
        }
        nodes.push(Node::corner(begins));
        let corner = nodes.len();
        nodes.extend([Node::corner(plan.corner(m.notch + more)), Node { divides: true, ..Node::corner(plan.ends) }, Node::corner(plan.gorge)]);
        segments.extend([edge, edge, neck, neck, neck]);
        let mut outline = Line { nodes, closed: true };
        if m.round > 0.0 {
            outline = round(&outline, corner, m.round)?;
            while segments.len() < outline.segments() {
                segments.insert(corner, edge);
            }
        }
        if crosses_itself(&outline) { Err(LapelError::NoRoom) } else { Ok((outline, segments)) }
    };
    let (outline, segments) = front(0.0)?;

    let facing = if m.facing > 0.0 {
        let (wide, from) = front(m.roll)?;
        let there = (m.shoulder > 0.0).then(|| place_on(old, shoulder, (m.wider + m.shoulder).min(0.9 * shoulder.length)));
        let edge = facing_edge(&wide, (s.end, down, s.length), out, m.facing, there).ok_or(LapelError::NoFacing)?;
        if there.is_some_and(|p| edge.nodes.iter().all(|n| n.p.distance(p) > 1e-3)) {
            return Err(LapelError::NoFacing);
        }
        let middle = begins.midpoint(s.start + m.overlap * out);
        let mut made = part_with(&Piece { outline: wide, inner: piece.inner.clone() }, &edge, middle).map_err(|_| LapelError::NoFacing)?;
        for i in &mut made.segments {
            *i = i.and_then(|i| from.get(i).copied().flatten());
        }
        Some(made)
    } else {
        None
    };

    let on_centre = s.start.midpoint(s.end + at * down);
    let centre = if m.overlap > 0.0 {
        run_through(&outline, &Line::polyline([s.start + BEYOND * down, s.end - BEYOND * down]), on_centre).ok_or(LapelError::NoRoom)?
    } else {
        Line::polyline([begins, s.start])
    };
    let places = (0..m.buttons).map(|k| at + FIRST + k as f64 * m.spacing.max(0.1)).take_while(|d| *d <= s.length - LEAST);
    let places: Vec<Point> = places.map(|d| s.end + d * down).collect();
    let (crosses, holes) = buttons(&places, (out, down), m.overlap, m.hole);
    Ok(Lapel {
        centre,
        roll: Line::polyline([begins, plan.crosses]),
        crosses,
        holes,
        facing,
        under: plan.collar(m, neck, 0.0)?,
        upper: plan.collar(m, neck, m.roll)?,
        begins,
        ends: plan.ends,
        down,
        neck: a.distance(plan.gorge) + plan.gorge.distance(plan.ends),
        outline,
        segments,
    })
}
