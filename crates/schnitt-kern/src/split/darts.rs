//! Darts that are drawn on a piece as lines: a diamond between two tips, as at the waist of a dress, or
//! a wedge from the edge to a tip. A dividing line that runs through one takes its legs as edges, and
//! the cloth between the legs falls away.

use std::f64::consts::FRAC_PI_3;

use kurbo::{BezPath, CubicBez, ParamCurve, Point, Vec2};

use super::moved;
use crate::shape::{Line, Node, Piece, backwards, inside};

/// Ends of lines nearer than this are one point (cm).
const JOIN: f64 = 0.01;
/// The widest a dart may be at a tip (radians): a square that the line crosses is no dart.
const POINTED: f64 = FRAC_PI_3;
/// A wedge is narrower, and its mouth no wider than this (cm).
const WEDGE: f64 = 0.5 * FRAC_PI_3;
const MOUTH: f64 = 12.0;
/// The legs of a wedge differ by less than this part of its mouth: two lines of a draft that run along the edge from
/// one point end on it one behind the other, and there is no cloth between them to be sewn away.
const ALONG: f64 = 0.9;
/// Where more lines than the legs and the middle of a dart meet, a wedge shorter than this is left from the draft, as
/// beside an armhole that was constructed (cm).
const DRAFT: f64 = 4.0;
/// How far a tip may be from the end of a line that starts or ends at it (cm).
const AT_END: f64 = 0.05;
/// How many lines in a row a leg has at most.
const LONGEST: usize = 24;
/// More points than this are no dart but a drawing.
const MOST: usize = 1_000;

/// A dart drawn on a piece.
#[derive(Clone, Debug, PartialEq)]
pub struct Dart {
    pub tip: Point,
    /// The other tip of a diamond; a wedge has none, its legs end on the edge of the piece.
    pub other: Option<Point>,
    /// Both legs, from `tip` on.
    pub legs: [Line; 2],
}

/// The points where drawn lines end, and the lines that leave each.
struct Net {
    points: Vec<Point>,
    ways: Vec<Vec<(usize, CubicBez)>>,
}

fn reversed(c: CubicBez) -> CubicBez {
    CubicBez::new(c.p3, c.p2, c.p1, c.p0)
}

/// The direction a curve starts in.
fn heading(c: &CubicBez) -> Vec2 {
    [c.p1, c.p2, c.p3].into_iter().map(|p| p - c.p0).find(|v| v.hypot() > 1e-6).map_or(Vec2::ZERO, Vec2::normalize)
}

fn between(a: Vec2, b: Vec2) -> f64 {
    a.cross(b).atan2(a.dot(b)).abs()
}

impl Net {
    fn of(lines: &[Line]) -> Self {
        let mut net = Self { points: vec![], ways: vec![] };
        for c in lines.iter().flat_map(Line::iter_segments).filter(|c| c.p0.distance(c.p3) > JOIN) {
            let (a, b) = (net.point(c.p0), net.point(c.p3));
            if let Some(w) = net.ways.get_mut(a) {
                w.push((b, c));
            }
            if let Some(w) = net.ways.get_mut(b) {
                w.push((a, reversed(c)));
            }
            if net.points.len() > MOST {
                return Self { points: vec![], ways: vec![] };
            }
        }
        net
    }

    fn point(&mut self, p: Point) -> usize {
        if let Some(i) = self.points.iter().position(|q| q.distance(p) < JOIN) {
            return i;
        }
        self.points.push(p);
        self.ways.push(vec![]);
        self.points.len() - 1
    }

    /// From point `from` along `first` and on, always the way that turns least.
    fn run(&self, from: usize, first: &(usize, CubicBez)) -> Vec<(usize, CubicBez)> {
        let mut out = vec![*first];
        let mut before = from;
        while let Some((at, c)) = out.last().copied().filter(|_| out.len() < LONGEST) {
            let on = -heading(&reversed(c));
            let ways = self.ways.get(at).map(Vec::as_slice).unwrap_or(&[]);
            let turn = |w: &(usize, CubicBez)| between(on, heading(&w.1));
            let next = ways.iter().filter(|w| w.0 != before).min_by(|a, b| turn(a).total_cmp(&turn(b)));
            let Some(next) = next.filter(|w| turn(w) < POINTED && w.0 != from && out.iter().all(|o| o.0 != w.0)) else {
                // The way back to where it began closes no dart, but one more line may end there.
                break;
            };
            before = at;
            out.push(*next);
        }
        out
    }

    /// The line along `run`, whose points are the net's.
    fn leg(&self, from: usize, run: &[(usize, CubicBez)]) -> Line {
        let at = |i: usize| self.points.get(i).copied().unwrap_or_default();
        let mut nodes = vec![Node::corner(at(from))];
        for (to, c) in run {
            let p = at(*to);
            let bent = |h: Point, on: Point, end: Point| if h == on { end } else { h };
            if let Some(last) = nodes.last_mut() {
                last.h_out = bent(c.p1, c.p0, last.p);
            }
            nodes.push(Node::new(p, bent(c.p2, c.p3, p), p));
        }
        Line { nodes, closed: false }
    }
}

/// The closed line around the cloth between both legs.
fn around(legs: &[Line; 2]) -> BezPath {
    let [a, b] = legs;
    let mut nodes = a.nodes.clone();
    let back = backwards(b).nodes;
    // A diamond's far tip is the end of both legs.
    let shared = nodes.last().zip(back.first()).is_some_and(|(x, y)| x.p == y.p);
    if let (true, Some(last), Some(first)) = (shared, nodes.last_mut(), back.first()) {
        last.h_out = first.h_out;
    }
    let to = back.len().saturating_sub(1);
    if let (Some(first), Some(last)) = (nodes.first_mut(), back.last()) {
        first.h_in = last.h_in;
    }
    nodes.extend(back.get(usize::from(shared)..to).unwrap_or(&[]));
    Line { nodes, closed: true }.to_path()
}

impl Dart {
    /// The closed line around the cloth that falls away.
    pub fn cloth(&self) -> BezPath {
        around(&self.legs)
    }

    fn size(&self) -> f64 {
        use kurbo::Shape;
        self.cloth().area().abs()
    }

    /// Both tips, or the one of a wedge.
    pub fn tips(&self) -> impl Iterator<Item = Point> {
        [Some(self.tip), self.other].into_iter().flatten()
    }

    fn short(&self) -> bool {
        self.other.is_none() && self.mouth().is_some_and(|m| m.distance(self.tip) < DRAFT)
    }

    fn mouth(&self) -> Option<Point> {
        let [a, b] = &self.legs;
        a.nodes.last().zip(b.nodes.last()).map(|(a, b)| a.p.midpoint(b.p))
    }
}

/// The dart that two ways from point `tip` make.
fn made(net: &Net, outline: &Line, tip: usize, runs: [&Vec<(usize, CubicBez)>; 2]) -> Option<Dart> {
    let [a, b] = runs;
    let angle = between(heading(&a.first()?.1), heading(&b.first()?.1));
    if angle > POINTED {
        return None;
    }
    let p = *net.points.get(tip)?;
    let met = a.iter().enumerate().find_map(|(i, x)| b.iter().position(|y| y.0 == x.0).map(|k| (i, k)));
    if let Some((i, k)) = met {
        let (a, b) = (a.get(..=i)?, b.get(..=k)?);
        let end = |run: &[(usize, CubicBez)]| run.last().map(|(_, c)| heading(&reversed(*c)));
        let pointed = between(end(a)?, end(b)?) <= POINTED;
        let other = net.points.get(a.last()?.0).copied();
        return pointed.then(|| Dart { tip: p, other, legs: [net.leg(tip, a), net.leg(tip, b)] }).filter(|d| d.size() > JOIN);
    }
    let on_edge = |run: &[(usize, CubicBez)]| {
        run.iter().position(|(i, _)| net.points.get(*i).and_then(|p| outline.nearest(*p)).is_some_and(|n| n.distance < JOIN))
    };
    let (a, b) = (a.get(..=on_edge(a)?)?, b.get(..=on_edge(b)?)?);
    let legs = [net.leg(tip, a), net.leg(tip, b)];
    let wide = legs.iter().filter_map(|l| l.nodes.last()).map(|n| n.p).reduce(|a, b| (a - b).to_point())?.to_vec2().hypot();
    let differ = legs.iter().map(crate::measure::length).reduce(|a, b| (a - b).abs())?;
    (angle <= WEDGE && wide > JOIN && wide < MOUTH && differ < ALONG * wide).then_some(Dart { tip: p, other: None, legs })
}

/// The darts that are drawn on `piece` as lines, each once. A line down the middle of one is no leg.
pub fn darts(piece: &Piece) -> Vec<Dart> {
    let net = Net::of(&piece.inner);
    let mut out: Vec<Dart> = vec![];
    for (tip, ways) in net.ways.iter().enumerate().filter(|(_, w)| w.len() > 1) {
        let runs: Vec<Vec<(usize, CubicBez)>> = ways.iter().map(|w| net.run(tip, w)).collect();
        for (i, a) in runs.iter().enumerate() {
            for b in runs.iter().skip(i + 1) {
                let Some(new) = made(&net, &piece.outline, tip, [a, b]).filter(|d| ways.len() < 4 || !d.short()) else { continue };
                let same = |d: &Dart| match (d.other, new.other) {
                    (Some(x), Some(y)) => (d.tip == new.tip && x == y) || (d.tip == y && x == new.tip),
                    (None, None) => d.tip == new.tip,
                    _ => false,
                };
                match out.iter_mut().find(|d| same(d)) {
                    Some(old) if new.size() > old.size() + JOIN => *old = new,
                    Some(_) => {}
                    None => out.push(new),
                }
            }
        }
    }
    // One drawn where the edge is open for a dart already is what that dart was drawn from.
    let open = crate::closed::open_darts(&piece.outline);
    let over = |d: &Dart| {
        let ends = |a: Point, b: Point| (a.midpoint(b), a.distance(b));
        let mouth = d.legs[0].nodes.last().zip(d.legs[1].nodes.last()).map(|(a, b)| ends(a.p, b.p)).filter(|_| d.other.is_none());
        mouth.is_some_and(|(at, wide)| open.iter().map(|o| ends(o.ends[0], o.ends[1])).any(|(o, w)| o.distance(at) < 0.5 * w.max(wide) + 1.0))
    };
    out.retain(|d| !over(d));
    out
}

/// Where a line runs through a dart: from place to place on the line, as segment and part of it, and
/// the legs in the line's own direction.
struct Through {
    from: f64,
    to: f64,
    legs: [Line; 2],
    /// The leg starts or ends on the edge of the piece.
    open: [bool; 2],
}

/// A dividing line, and the same line along either leg of every dart it runs through.
pub(super) struct Course {
    /// The line itself, straight from tip to tip.
    pub middle: Line,
    pub sides: [Line; 2],
    /// Around the cloth that falls away.
    pub cloth: Vec<BezPath>,
}

/// Does `line` run through `dart`, no farther than `reach` from its tips?
fn through(line: &Line, dart: &Dart, reach: f64) -> Option<Through> {
    let end = line.segments() as f64;
    // An end of the line lies on the edge of the piece already and is not moved to a tip beside it.
    let reaches = |v: f64| if v < 1e-6 || v > end - 1e-6 { reach.min(AT_END) } else { reach };
    let place = |p: Point| line.nearest(p).map(|n| (n.seg as f64 + n.t, n.distance)).filter(|(v, d)| *d <= reaches(*v)).map(|(v, _)| v);
    let at = place(dart.tip)?;
    let turned = || dart.legs.clone().map(|l| backwards(&l));
    let found = match dart.other {
        Some(other) => {
            let to = place(other)?;
            if at < to {
                Through { from: at, to, legs: dart.legs.clone(), open: [false, false] }
            } else {
                Through { from: to, to: at, legs: turned(), open: [false, false] }
            }
        }
        None => {
            // One of the line's ends must lie in the wedge's mouth.
            let [l, r] = dart.legs.each_ref().map(|l| l.nodes.last().map(|n| n.p).unwrap_or_default());
            let within = |n: Option<&Node>| n.is_some_and(|n| n.p.distance(l) + n.p.distance(r) <= 1.2 * l.distance(r) + 2.0 * reach);
            if within(line.nodes.last()) {
                Through { from: at, to: end, legs: dart.legs.clone(), open: [false, true] }
            } else if within(line.nodes.first()) {
                Through { from: 0.0, to: at, legs: turned(), open: [true, false] }
            } else {
                return None;
            }
        }
    };
    // Between the tips it stays on the cloth of the dart, or on one of its legs.
    let cloth = dart.cloth();
    let stays = |p: Point| inside(&cloth, p) || found.legs.iter().any(|l| l.nearest(p).is_some_and(|n| n.distance <= reach));
    let looks = 24;
    let on_line = |k: usize| {
        let v = found.from + (found.to - found.from) * k as f64 / looks as f64;
        let seg = (v.floor() as usize).min(line.segments().saturating_sub(1));
        let straight = |c: &CubicBez| c.p1 == c.p0 && c.p2 == c.p3;
        line.segment(seg).map(|c| if straight(&c) { c.p0.lerp(c.p3, v - seg as f64) } else { c.eval(v - seg as f64) })
    };
    let runs = found.to > found.from && (1..looks).filter_map(on_line).all(stays);
    runs.then(|| in_order(found))
}

/// The leg on the same side of the line comes first in every dart.
fn in_order(t: Through) -> Through {
    use kurbo::Shape;
    let [a, b] = t.legs;
    let mut nodes = a.nodes.clone();
    nodes.extend(backwards(&b).nodes);
    let turns = Line { nodes, closed: true }.to_path().area() > 0.0;
    Through { legs: if turns { [a, b] } else { [b, a] }, ..t }
}

/// Put a point at `v` of `line` and move it to `p`.
fn put(line: &mut Line, v: f64, p: Point) -> Option<usize> {
    let seg = (v.floor() as usize).min(line.segments().checked_sub(1)?);
    let i = line.insert(seg, v - seg as f64)?;
    let n = line.nodes.get_mut(i)?;
    *n = moved(*n, p);
    Some(i)
}

/// `line` led through the tips of the darts it comes near, and along their legs on either side.
pub(super) fn course(line: &Line, darts: &[Dart], outline: &Line, reach: f64) -> Course {
    let mut met: Vec<(Through, &Dart)> = darts.iter().filter_map(|d| through(line, d, reach).map(|t| (t, d))).collect();
    // Of two that share a stretch of the line, the longer one counts.
    met.sort_by(|a, b| (b.0.to - b.0.from).total_cmp(&(a.0.to - a.0.from)));
    let mut kept: Vec<(Through, &Dart)> = vec![];
    for one in met {
        if kept.iter().all(|(t, _)| one.0.from >= t.to - 1e-6 || one.0.to <= t.from + 1e-6) {
            kept.push(one);
        }
    }
    kept.sort_by(|a, b| b.0.from.total_cmp(&a.0.from));
    let mut middle = line.clone();
    let mut done: Vec<(Through, &Dart)> = vec![];
    // From the end of the line on, so that the places before stay where they are.
    for (t, dart) in kept {
        if straighten(&mut middle, &t, dart, outline).is_some() {
            done.push((t, dart));
        }
    }
    let side = |k: usize| {
        let mut nodes = middle.nodes.clone();
        for (t, _) in &done {
            if let Some(leg) = t.legs.get(k) {
                along(&mut nodes, leg, t.open);
            }
        }
        Line { nodes, closed: false }
    };
    let sides = [side(0), side(1)];
    Course { sides, cloth: done.iter().map(|(_, d)| d.cloth()).collect(), middle }
}

/// Make `line` straight from tip to tip; through a wedge it runs to the middle of its mouth.
fn straighten(line: &mut Line, t: &Through, dart: &Dart, outline: &Line) -> Option<()> {
    let [first, last] = {
        let leg = t.legs.first()?;
        [leg.nodes.first()?.p, leg.nodes.last()?.p]
    };
    let mouth = || dart.mouth().and_then(|m| outline.nearest(m)).map(|n| n.p);
    let first = if t.open[0] { mouth()? } else { first };
    let last = if t.open[1] { mouth()? } else { last };
    let to = put(line, t.to, last)?;
    // Both in one segment: the first place is farther along what is left of it.
    let whole = t.from.floor();
    let start = if t.to < whole + 1.0 { whole + (t.from - whole) / (t.to - whole) } else { t.from };
    let count = line.nodes.len();
    let from = put(line, start, first)?;
    let to = to + usize::from(line.nodes.len() > count);
    if from >= to {
        return None;
    }
    line.nodes.drain(from + 1..to);
    if let Some(n) = line.nodes.get_mut(from) {
        *n = n.without_out();
    }
    if let Some(n) = line.nodes.get_mut(from + 1) {
        *n = n.without_in();
    }
    Some(())
}

/// Lead the line with `nodes` along `leg` instead of straight on between its ends.
fn along(nodes: &mut Vec<Node>, leg: &Line, open: [bool; 2]) {
    let at = |p: Option<&Node>| p.and_then(|p| nodes.iter().position(|n| n.p == p.p));
    let from = if open[0] { Some(0) } else { at(leg.nodes.first()) };
    let to = if open[1] { nodes.len().checked_sub(1) } else { at(leg.nodes.last()) };
    let Some((from, to)) = from.zip(to).filter(|(a, b)| a < b) else { return };
    let mut new = leg.nodes.clone();
    if let (false, Some(n), Some(old)) = (open[0], new.first_mut(), nodes.get(from)) {
        n.h_in = old.h_in;
    }
    if let (false, Some(n), Some(old)) = (open[1], new.last_mut(), nodes.get(to)) {
        n.h_out = old.h_out;
    }
    nodes.splice(from..=to, new);
}
