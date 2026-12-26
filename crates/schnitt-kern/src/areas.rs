//! The areas that lines enclose together, and the piece that some of them make: how a pattern
//! piece is copied out of a draft, whose lines cross and end on each other.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::f64::consts::TAU;

use kurbo::{BezPath, CubicBez, ParamCurve, ParamCurveNearest, Point, Rect, Shape};

use crate::shape::{Line, Node, bend, inside};
use crate::split::{hull, meet};

/// Points nearer than this are joined, so that lines that nearly meet do (cm).
pub const JOIN: f64 = 0.01;
/// The most segments that are looked at together.
pub const MOST_SEGMENTS: usize = 4_000;

/// Why areas can't be copied out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum AreaError {
    #[error("The lines do not enclose an area here")]
    NoArea,
    #[error("The chosen areas do not touch each other")]
    Apart,
    #[error("There are too many lines to look at")]
    TooMany,
}

/// A stretch of a segment between two places where lines meet.
#[derive(Clone, Debug)]
struct Edge {
    line: usize,
    seg: usize,
    from_t: f64,
    to_t: f64,
    curve: CubicBez,
    /// The points it runs between.
    ends: [usize; 2],
    /// It has an area on at least one side: not a line that ends in an area.
    bounds: bool,
}

/// One direction of an edge: edge `e`, run through backwards for the odd ones.
type Half = usize;

/// The areas some lines enclose.
#[derive(Clone, Debug)]
pub struct Areas {
    lines: Vec<Line>,
    edges: Vec<Edge>,
    points: Vec<Point>,
    /// The half edge that follows each one around the area beside it.
    next: Vec<Half>,
    /// The area beside each half edge.
    beside: Vec<Option<usize>>,
    areas: Vec<Area>,
}

#[derive(Clone, Debug)]
struct Area {
    path: BezPath,
    size: f64,
}

/// A piece copied out of a draft.
#[derive(Clone, Debug, PartialEq)]
pub struct CopiedOut {
    pub outline: Line,
    /// The lines on it, each with the number of the line it comes from.
    pub inner: Vec<(Line, usize)>,
    /// The numbers of the lines its outline is made of.
    pub edge: BTreeSet<usize>,
}

fn segment_part(c: &CubicBez, from: f64, to: f64) -> CubicBez {
    if c.p1 == c.p0 && c.p2 == c.p3 {
        let (a, b) = (c.p0.lerp(c.p3, from), c.p0.lerp(c.p3, to));
        return CubicBez::new(a, a, b, b);
    }
    if from == 0.0 && to == 1.0 { *c } else { c.subsegment(from..to) }
}

/// The place at `t`; a straight segment is run through evenly.
fn place_at(c: &CubicBez, t: f64) -> Point {
    if c.p1 == c.p0 && c.p2 == c.p3 { c.p0.lerp(c.p3, t) } else { c.eval(t) }
}

fn param(c: &CubicBez, p: Point) -> (f64, f64) {
    if c.p1 == c.p0 && c.p2 == c.p3 {
        let v = c.p3 - c.p0;
        let t = if v.hypot2() > 0.0 { ((p - c.p0).dot(v) / v.hypot2()).clamp(0.0, 1.0) } else { 0.0 };
        return (t, c.p0.lerp(c.p3, t).distance(p));
    }
    let n = c.nearest(p, 1e-10);
    (n.t, n.distance_sq.sqrt())
}

fn near(a: Rect, b: Rect) -> bool {
    a.x0 <= b.x1 + JOIN && b.x0 <= a.x1 + JOIN && a.y0 <= b.y1 + JOIN && b.y0 <= a.y1 + JOIN
}

impl Areas {
    /// The areas that `lines` enclose together.
    pub fn of(lines: &[Line]) -> Result<Self, AreaError> {
        let segments: Vec<(usize, usize, CubicBez)> =
            lines.iter().enumerate().flat_map(|(l, line)| line.iter_segments().enumerate().map(move |(s, c)| (l, s, c))).collect();
        if segments.len() > MOST_SEGMENTS {
            return Err(AreaError::TooMany);
        }
        let mut points: Vec<Point> = vec![];
        let mut edges = cut_at_meetings(&segments, &mut points);
        drop_doubles(&mut edges);
        mark_dead_ends(&mut edges, points.len());
        let next = follow(&edges, &points);
        let mut out = Self { lines: lines.to_vec(), beside: vec![None; next.len()], edges, points, next, areas: vec![] };
        out.trace();
        Ok(out)
    }

    pub fn len(&self) -> usize {
        self.areas.len()
    }

    pub fn is_empty(&self) -> bool {
        self.areas.is_empty()
    }

    /// The outline of area `i`.
    pub fn path(&self, i: usize) -> Option<&BezPath> {
        self.areas.get(i).map(|a| &a.path)
    }

    /// The smallest area around `p`.
    pub fn at(&self, p: Point) -> Option<usize> {
        let around = self.areas.iter().enumerate().filter(|(_, a)| a.path.bounding_box().contains(p) && inside(&a.path, p));
        around.min_by(|a, b| a.1.size.total_cmp(&b.1.size)).map(|(i, _)| i)
    }

    fn curve(&self, h: Half) -> Option<CubicBez> {
        let c = self.edges.get(h / 2)?.curve;
        Some(if h.is_multiple_of(2) { c } else { CubicBez::new(c.p3, c.p2, c.p1, c.p0) })
    }

    /// The closed path through `halves`.
    fn path_of(&self, halves: &[Half]) -> BezPath {
        let mut path = BezPath::new();
        for (k, c) in halves.iter().filter_map(|h| self.curve(*h)).enumerate() {
            if k == 0 {
                path.move_to(c.p0);
            }
            path.curve_to(c.p1, c.p2, c.p3);
        }
        path.close_path();
        path
    }

    fn trace(&mut self) {
        let mut seen = vec![false; self.next.len()];
        for h in 0..self.next.len() {
            if seen.get(h).copied().unwrap_or(true) || !self.edges.get(h / 2).is_some_and(|e| e.bounds) {
                continue;
            }
            let round = self.round(h, |h| self.next.get(h).copied());
            for k in &round {
                if let Some(s) = seen.get_mut(*k) {
                    *s = true;
                }
            }
            let path = self.path_of(&round);
            let size = path.area();
            // The way around the outside of the lines turns the other way.
            if size > JOIN * JOIN {
                let i = self.areas.len();
                self.areas.push(Area { path, size });
                for k in round {
                    if let Some(b) = self.beside.get_mut(k) {
                        *b = Some(i);
                    }
                }
            }
        }
    }

    fn round(&self, first: Half, next: impl Fn(Half) -> Option<Half>) -> Vec<Half> {
        let mut out = vec![first];
        let mut h = first;
        while let Some(n) = next(h).filter(|n| *n != first) {
            if out.len() > self.next.len() {
                break;
            }
            out.push(n);
            h = n;
        }
        out
    }

    /// The piece that the areas `chosen` make together, with the lines on it.
    pub fn copy_out(&self, chosen: &[usize]) -> Result<CopiedOut, AreaError> {
        let chosen: HashSet<usize> = chosen.iter().copied().filter(|i| *i < self.areas.len()).collect();
        let is_in = |h: Half| self.beside.get(h).copied().flatten().is_some_and(|a| chosen.contains(&a));
        let border: Vec<Half> = (0..self.next.len()).filter(|h| is_in(*h) && !is_in(h ^ 1)).collect();
        if border.is_empty() {
            return Err(AreaError::NoArea);
        }
        // Around a point, skip the edges between two chosen areas.
        let next = |h: Half| {
            let mut n = self.next.get(h).copied()?;
            for _ in 0..self.next.len() {
                if !is_in(n ^ 1) {
                    return Some(n);
                }
                n = self.next.get(n ^ 1).copied()?;
            }
            None
        };
        let mut left: HashSet<Half> = border.iter().copied().collect();
        let mut rounds: Vec<(f64, Vec<Half>)> = vec![];
        for h in border {
            if left.contains(&h) {
                let round = self.round(h, next);
                round.iter().for_each(|k| {
                    left.remove(k);
                });
                rounds.push((self.path_of(&round).area(), round));
            }
        }
        let largest = rounds.iter().max_by(|a, b| a.0.total_cmp(&b.0)).ok_or(AreaError::NoArea)?;
        let region = self.path_of(&largest.1);
        // Areas that lie beside the largest one, neither in it nor touching it, are pieces of their own.
        let apart = |(size, round): &(f64, Vec<Half>)| {
            *size > 0.0 && round != &largest.1 && round.first().and_then(|h| self.curve(*h)).is_some_and(|c| !inside(&region, c.eval(0.5)))
        };
        if rounds.iter().any(apart) {
            return Err(AreaError::Apart);
        }
        let border: HashSet<usize> = largest.1.iter().map(|h| h / 2).collect();
        let edge = border.iter().filter_map(|i| self.edges.get(*i)).map(|e| e.line).collect();
        Ok(CopiedOut { outline: self.line_of(&largest.1, true), inner: self.lines_on(&region, &border), edge })
    }

    /// The parts of the lines that lie in `region` and are not its border.
    fn lines_on(&self, region: &BezPath, border: &HashSet<usize>) -> Vec<(Line, usize)> {
        let mut by_line: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (i, e) in self.edges.iter().enumerate() {
            if !border.contains(&i) && inside(region, e.curve.eval(0.5)) {
                by_line.entry(e.line).or_default().push(i);
            }
        }
        let mut out = vec![];
        for (line, mut edges) in by_line {
            let place = |i: &usize| self.edges.get(*i).map_or((0, 0.0), |e| (e.seg, e.from_t));
            edges.sort_by(|a, b| place(a).0.cmp(&place(b).0).then(place(a).1.total_cmp(&place(b).1)));
            let mut runs: Vec<Vec<Half>> = vec![];
            for i in edges {
                match runs.last_mut() {
                    Some(run) if run.last().is_some_and(|l| self.follows(*l, i * 2)) => run.push(i * 2),
                    _ => runs.push(vec![i * 2]),
                }
            }
            // A closed line that is cut nowhere, or not at its first point, goes on over it.
            if runs.len() > 1
                && runs.last().and_then(|r| r.last()).zip(runs.first().and_then(|r| r.first())).is_some_and(|(l, f)| self.follows(*l, *f))
            {
                let first = runs.remove(0);
                if let Some(last) = runs.last_mut() {
                    last.extend(first);
                }
            }
            for run in runs {
                let closed = run.len() > 1 && run.last().zip(run.first()).is_some_and(|(l, f)| self.follows(*l, *f));
                out.push((self.line_of(&run, closed), line));
            }
        }
        out
    }

    /// Does half edge `b` go on where `a` ends, on the same line?
    fn follows(&self, a: Half, b: Half) -> bool {
        let (Some(x), Some(y)) = (self.edges.get(a / 2), self.edges.get(b / 2)) else { return false };
        x.line == y.line && self.end(a) == self.end(b ^ 1)
    }

    /// The point half edge `h` ends at.
    fn end(&self, h: Half) -> Option<usize> {
        let e = self.edges.get(h / 2)?;
        Some(e.ends[usize::from(h.is_multiple_of(2))])
    }

    /// The line through `halves`; stretches of one segment become one segment again.
    fn line_of(&self, halves: &[Half], closed: bool) -> Line {
        let mut runs: Vec<(usize, usize, f64, f64)> = vec![];
        for h in halves {
            let Some(e) = self.edges.get(h / 2) else { continue };
            let (from, to) = if h.is_multiple_of(2) { (e.from_t, e.to_t) } else { (e.to_t, e.from_t) };
            match runs.last_mut() {
                Some(r) if (r.0, r.1) == (e.line, e.seg) && r.3 == from && (r.3 - r.2) * (to - from) > 0.0 => r.3 = to,
                _ => runs.push((e.line, e.seg, from, to)),
            }
        }
        if closed
            && runs.len() > 1
            && let (Some(first), Some(last)) = (runs.first().copied(), runs.last().copied())
            && (first.0, first.1) == (last.0, last.1)
            && last.3 == first.2
            && (last.3 - last.2) * (first.3 - first.2) > 0.0
        {
            runs.pop();
            if let Some(r) = runs.first_mut() {
                r.2 = last.2;
            }
        }
        let curves: Vec<CubicBez> = runs
            .iter()
            .filter_map(|(line, seg, from, to)| {
                let c = self.lines.get(*line)?.segment(*seg)?;
                let part = segment_part(&c, from.min(*to), from.max(*to));
                Some(if from < to { part } else { CubicBez::new(part.p3, part.p2, part.p1, part.p0) })
            })
            .collect();
        nodes_of(&curves, closed)
    }

    /// Where lines meet.
    pub fn meetings(&self) -> &[Point] {
        &self.points
    }
}

/// The line through `curves`, each of which starts where the one before it ends.
fn nodes_of(curves: &[CubicBez], closed: bool) -> Line {
    let mut nodes: Vec<Node> = vec![];
    for (k, c) in curves.iter().enumerate() {
        let before = if k > 0 { curves.get(k - 1) } else { curves.last().filter(|_| closed) };
        let handle = |h: Point, end: Point, p: Point| if h == end { p } else { h };
        let h_in = before.map_or(c.p0, |b| handle(b.p2, b.p3, c.p0));
        let (a, b) = (c.p0 - h_in, c.p1 - c.p0);
        let smooth = a.hypot() > 1e-9 && b.hypot() > 1e-9 && a.cross(b).atan2(a.dot(b)).abs() < 1e-3;
        nodes.push(Node { p: c.p0, h_in, h_out: c.p1, smooth });
    }
    if !closed && let Some(c) = curves.last() {
        nodes.push(Node { p: c.p3, h_in: c.p2, h_out: c.p3, smooth: false });
    }
    Line { nodes, closed }
}

/// The segments, cut wherever two of them meet. `points` gets the points they run between.
fn cut_at_meetings(segments: &[(usize, usize, CubicBez)], points: &mut Vec<Point>) -> Vec<Edge> {
    let boxes: Vec<Rect> = segments.iter().map(|s| hull(&s.2)).collect();
    let mut at: Vec<Vec<f64>> = vec![vec![0.0, 1.0]; segments.len()];
    for (i, ((_, _, a), ra)) in segments.iter().zip(&boxes).enumerate() {
        for (k, ((_, _, b), rb)) in segments.iter().zip(&boxes).enumerate().skip(i + 1) {
            if !near(*ra, *rb) {
                continue;
            }
            let ends = [a.p0, a.p3, b.p0, b.p3];
            let meetings: Vec<Point> = meet(*a, *b).into_iter().chain(ends).collect();
            for p in meetings {
                let ((ta, da), (tb, db)) = (param(a, p), param(b, p));
                if da <= JOIN && db <= JOIN {
                    at.get_mut(i).into_iter().for_each(|v| v.push(ta));
                    at.get_mut(k).into_iter().for_each(|v| v.push(tb));
                }
            }
        }
    }
    let mut point = |p: Point| {
        points.iter().position(|q| q.distance(p) <= JOIN).unwrap_or_else(|| {
            points.push(p);
            points.len() - 1
        })
    };
    let mut edges = vec![];
    for ((line, seg, curve), mut ts) in segments.iter().zip(at) {
        ts.sort_by(f64::total_cmp);
        let mut last = (0.0, point(curve.p0));
        for t in ts {
            let to = point(place_at(curve, t));
            let part = segment_part(curve, last.0, t);
            let long = hull(&part);
            if t <= last.0 || (to == last.1 && long.width().max(long.height()) <= 3.0 * JOIN) {
                continue;
            }
            edges.push(Edge { line: *line, seg: *seg, from_t: last.0, to_t: t, curve: part, ends: [last.1, to], bounds: true });
            last = (t, to);
        }
    }
    edges
}

/// Of edges that lie on each other, only the first stays.
fn drop_doubles(edges: &mut Vec<Edge>) {
    let mut by_ends: BTreeMap<[usize; 2], Vec<CubicBez>> = BTreeMap::new();
    edges.retain(|e| {
        let [a, b] = e.ends;
        let seen = by_ends.entry([a.min(b), a.max(b)]).or_default();
        let same = |c: &CubicBez| [0.25, 0.5, 0.75].iter().all(|t| param(c, e.curve.eval(*t)).1 <= JOIN);
        if seen.iter().any(same) {
            return false;
        }
        seen.push(e.curve);
        true
    });
}

/// Mark the edges that lead nowhere: a line's end in an area.
fn mark_dead_ends(edges: &mut [Edge], points: usize) {
    loop {
        let mut count = vec![0usize; points];
        for e in edges.iter().filter(|e| e.bounds) {
            for p in e.ends {
                count.get_mut(p).into_iter().for_each(|c| *c += 1);
            }
        }
        let mut changed = false;
        for e in edges.iter_mut().filter(|e| e.bounds) {
            if e.ends.iter().any(|p| count.get(*p) == Some(&1)) {
                e.bounds = false;
                changed = true;
            }
        }
        if !changed {
            return;
        }
    }
}

/// For each half edge the one that goes on around the same area: at its end, the next one around
/// the point.
fn follow(edges: &[Edge], points: &[Point]) -> Vec<Half> {
    let mut leaving: Vec<Vec<(f64, Half)>> = vec![vec![]; points.len()];
    // Directions are taken a little way along the edges, so that lines that touch before they part
    // are told apart. No edge at a point may be shorter than that way.
    let mut reach = vec![0.2f64; points.len()];
    for e in edges.iter().filter(|e| e.bounds) {
        let far = [0.25, 0.5, 0.75, 1.0].iter().map(|t| e.curve.eval(*t).distance(e.curve.p0)).fold(0.0, f64::max);
        for p in e.ends {
            reach.get_mut(p).into_iter().for_each(|r| *r = r.min(far / 3.0));
        }
    }
    for (i, e) in edges.iter().enumerate().filter(|(_, e)| e.bounds) {
        for (k, p) in e.ends.into_iter().enumerate() {
            let (Some(at), Some(r)) = (points.get(p), reach.get(p)) else { continue };
            let c = if k == 0 { e.curve } else { CubicBez::new(e.curve.p3, e.curve.p2, e.curve.p1, e.curve.p0) };
            let v = away(&c, *r) - *at;
            leaving.get_mut(p).into_iter().for_each(|l| l.push((v.y.atan2(v.x).rem_euclid(TAU), 2 * i + k)));
        }
    }
    let mut next = vec![0; 2 * edges.len()];
    for around in &mut leaving {
        around.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (k, (_, h)) in around.iter().enumerate() {
            // Arriving by the twin of `h`, go on with the one before it.
            let before = around.get((k + around.len() - 1) % around.len()).map_or(*h, |b| b.1);
            next.get_mut(h ^ 1).into_iter().for_each(|n| *n = before);
        }
    }
    next
}

/// The first place of `c` that is `r` away from its start.
fn away(c: &CubicBez, r: f64) -> Point {
    let far = |t: f64| c.eval(t).distance(c.p0) >= r;
    let Some(k) = (1..=64).find(|k| far(f64::from(*k) / 64.0)) else { return c.p3 };
    let (mut lo, mut hi) = (f64::from(k - 1) / 64.0, f64::from(k) / 64.0);
    if bend(c) > 0.0 {
        for _ in 0..30 {
            let mid = 0.5 * (lo + hi);
            if far(mid) { hi = mid } else { lo = mid }
        }
    }
    c.eval(hi)
}
