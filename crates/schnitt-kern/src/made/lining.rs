//! Lining and interfacing from a finished piece: the lining is wider at its seams, has a pleat for movement
//! at the centre and a shorter hem, and leaves out what a facing covers; the interfacing is the piece, a
//! little smaller all round.

use kurbo::{CubicBez, Point, Vec2};

use super::{Made, Role};
use crate::allowance::edge::beside;
use crate::facing::{FacingError, facing};
use crate::measure::{area, directions, place_on, seam_line, seams};
use crate::over::Seams;
use crate::shape::{Line, Node, Piece, crosses_itself};
use crate::split::{SplitError, crossings, split};

/// How far beyond a corner a moved seam may run to meet the next one (cm).
const BEYOND: f64 = 30.0;
/// How near a seam must be to an old one to come from it (cm).
const ON: f64 = 1e-3;

/// The measures of a lining (cm).
#[derive(Clone, Debug, PartialEq)]
pub struct Lining {
    /// The seam at the centre, and how far the pleat goes beyond it: 0 to 5, on half a piece.
    pub centre: Option<usize>,
    pub pleat: f64,
    /// The hem, and how much shorter the lining is there: 0 to 6.
    pub hem: Option<usize>,
    pub shorter: f64,
    /// How far each seam, as [`seams`] counts them, is moved outwards, for ease: -2 to 3. A seam that is
    /// not named here gets `ease`; the centre and the hem have their own measures, and darts stay.
    pub ease: f64,
    pub at: Vec<(usize, f64)>,
    /// The inner edge of a facing, from edge to edge of the piece: what is beyond it is left out.
    pub without: Vec<Line>,
}

impl Default for Lining {
    fn default() -> Self {
        Self { centre: None, pleat: 2.0, hem: None, shorter: 2.0, ease: 0.0, at: vec![], without: vec![] }
    }
}

/// Why there is no lining or interfacing.
#[derive(Clone, Copy, Debug, PartialEq, thiserror::Error)]
pub enum LiningError {
    #[error("The piece has no closed outline")]
    NoOutline,
    #[error("This measure is out of range")]
    Range,
    #[error("The seams have no room for this")]
    NoRoom,
    #[error("The edge of the facing must run over the piece from edge to edge")]
    Edge(#[source] SplitError),
    #[error(transparent)]
    Facing(#[from] FacingError),
}

/// The inner edge of a facing `width` wide along seam number `seam`, for [`Lining::without`]. Its darts must
/// be out of the way: the edge lies on the piece as it is.
pub fn facing_edge(piece: &Piece, seam: usize, width: f64) -> Result<Line, LiningError> {
    let made = facing(piece, seam, width)?;
    let n = made.segments.len();
    let new = |i: usize| made.segments.get(i % n.max(1)).is_some_and(Option::is_none);
    let first = (0..n).find(|i| new(*i) && !new(i + n - 1)).ok_or(LiningError::NoRoom)?;
    let count = (0..n).take_while(|k| new(first + k)).count();
    let nodes: Vec<Node> = (0..=count).filter_map(|k| made.piece.outline.nodes.get((first + k) % n).copied()).collect();
    let on = |k: Option<&Node>| k.is_some_and(|k| piece.outline.nearest(k.p).is_some_and(|at| at.distance < ON));
    if !on(nodes.first()) || !on(nodes.last()) {
        // The facing was made with a dart closed.
        return Err(FacingError::DartStays.into());
    }
    let mut line = Line { nodes, closed: false };
    if let Some(n) = line.nodes.first_mut() {
        *n = n.without_in();
    }
    if let Some(n) = line.nodes.last_mut() {
        *n = n.without_out();
    }
    Ok(line)
}

/// The lining of `piece`.
pub fn lining(piece: &Piece, m: &Lining) -> Result<Made, LiningError> {
    let old = &piece.outline;
    let all = seams(old);
    if !old.closed || all.len() < 2 {
        return Err(LiningError::NoOutline);
    }
    let known = |i: &usize| *i < all.len();
    let fine = (0.0..=5.0).contains(&m.pleat)
        && (0.0..=6.0).contains(&m.shorter)
        && std::iter::once(&m.ease).chain(m.at.iter().map(|a| &a.1)).all(|v| (-2.0..=3.0).contains(v));
    if !fine || !m.at.iter().map(|a| &a.0).chain(&m.centre).chain(&m.hem).all(known) {
        return Err(LiningError::Range);
    }
    let legs = Seams::of(old);
    let by = |i: usize| {
        if m.centre == Some(i) {
            m.pleat
        } else if m.hem == Some(i) {
            -m.shorter
        } else if legs.is_leg(i) {
            0.0
        } else {
            m.at.iter().find(|a| a.0 == i).map_or(m.ease, |a| a.1)
        }
    };
    let mut left = piece.clone();
    for edge in &m.without {
        let halves = split(&left, edge, 0.01).map_err(LiningError::Edge)?;
        let larger = halves.into_iter().max_by(|a, b| area(&a.piece.outline).total_cmp(&area(&b.piece.outline)));
        left = larger.ok_or(LiningError::NoRoom)?.piece;
    }
    // Each seam of what is left comes from one of the piece's, or is the facing's edge.
    let widths: Vec<f64> = seams(&left.outline)
        .iter()
        .map(|s| {
            let places = [0.25, 0.5, 0.75].map(|t| place_on(&left.outline, s, t * s.length));
            let on = |i: &usize| all.get(*i).is_some_and(|o| places.iter().all(|p| seam_line(old, o).nearest(*p).is_some_and(|n| n.distance < ON)));
            (0..all.len()).find(on).map_or(0.0, by)
        })
        .collect();
    let outline = moved(&left.outline, &widths)?;
    let mut made = Made::new("Lining", outline, 1);
    let path = made.outline.to_path();
    let within = |l: &&Line| l.nodes.iter().all(|n| crate::shape::inside(&path, n.p) || made.outline.nearest(n.p).is_some_and(|at| at.distance < ON));
    let mut lines: Vec<_> = left.inner.iter().filter(within).map(|l| (l.clone(), Role::Kept)).collect();
    if let Some(c) = m.centre.and_then(|i| all.get(i)).filter(|_| m.pleat > 0.0) {
        // The old centre is where the pleat folds; its new edge lies on the fold of the cloth.
        let line = clipped(&made.outline, c.start, c.end).ok_or(LiningError::NoRoom)?;
        lines.push((line, Role::Fold));
        made = made.grained(c.end - c.start);
        if let Some(edge) = seams(&made.outline).into_iter().find(|s| parallel(s.start, s.end, c.start, c.end, m.pleat)) {
            made.cutting.fold = Some((edge.start, edge.end));
        }
    } else if let Some(c) = m.centre.and_then(|i| all.get(i)) {
        made.cutting.fold = clipped(&made.outline, c.start, c.end).and_then(|l| Some((l.nodes.first()?.p, l.nodes.last()?.p)));
    }
    made.lines = lines;
    Ok(made)
}

/// The interfacing of `piece`: smaller by `inset` (0 to 5) at every seam but `fold`, if there is one. Darts
/// are left open up to their legs, so that they can be sewn without it.
pub fn interfacing(piece: &Piece, inset: f64, fold: Option<usize>) -> Result<Made, LiningError> {
    if !(0.0..=5.0).contains(&inset) {
        return Err(LiningError::Range);
    }
    let all = seams(&piece.outline);
    if !piece.outline.closed || all.len() < 2 {
        return Err(LiningError::NoOutline);
    }
    let legs = Seams::of(&piece.outline);
    let widths: Vec<f64> = (0..all.len()).map(|i| if fold == Some(i) || legs.is_leg(i) { 0.0 } else { -inset }).collect();
    let mut made = Made::new("Interfacing", moved(&piece.outline, &widths)?, 1);
    if let Some(s) = fold.and_then(|i| all.get(i)) {
        made.cutting.fold = clipped(&made.outline, s.start, s.end).and_then(|l| Some((l.nodes.first()?.p, l.nodes.last()?.p)));
    }
    Ok(made)
}

/// Does the edge from `a` to `b` run beside the one from `c` to `d`, `far` away?
fn parallel(a: Point, b: Point, c: Point, d: Point, far: f64) -> bool {
    let along = (d - c).normalize();
    [a, b].iter().all(|p| ((*p - c).cross(along).abs() - far).abs() < 0.01) && a.distance(b) > 0.3 * c.distance(d)
}

/// The part inside `outline` of the straight line through `a` and `b`.
fn clipped(outline: &Line, a: Point, b: Point) -> Option<Line> {
    let v = (b - a).normalize();
    let ray = Line::polyline([a - v * BEYOND, b + v * BEYOND]);
    let mut at: Vec<f64> = crossings(outline, &ray).iter().map(|p| (*p - a).dot(v)).collect();
    // On an edge of the outline, its ends are what is asked for.
    at.extend(outline.nodes.iter().filter(|n| (n.p - a).cross(v).abs() < ON).map(|n| (n.p - a).dot(v)));
    let (first, last) = (at.iter().copied().min_by(f64::total_cmp)?, at.iter().copied().max_by(f64::total_cmp)?);
    (last - first > ON).then(|| Line::polyline([a + v * first, a + v * last]))
}

/// `outline` with every seam moved outwards by its width, less than 0 inwards; the seams run on, or stop
/// earlier, to meet at the corners.
fn moved(outline: &Line, widths: &[f64]) -> Result<Line, LiningError> {
    let all = seams(outline);
    let sense = outline.signed_area().signum();
    let mut lines: Vec<Line> = vec![];
    for (s, w) in all.iter().zip(widths) {
        let line = seam_line(outline, s);
        lines.push(if w.abs() < 1e-9 { line } else { beside_line(&line, *w * sense).ok_or(LiningError::NoRoom)? });
    }
    let n = lines.len();
    // Where each seam meets the next one.
    let mut meets = vec![];
    for i in 0..n {
        let (Some(a), Some(b), Some(s)) = (lines.get(i), lines.get((i + 1) % n), all.get(i)) else { return Err(LiningError::NoRoom) };
        meets.push(meeting(a, b, s.end));
    }
    let mut nodes: Vec<Node> = vec![];
    for i in 0..n {
        let (Some(line), Some(from), Some(to)) = (lines.get(i), meets.get((i + n - 1) % n), meets.get(i)) else { return Err(LiningError::NoRoom) };
        let line = between(line, *from, *to).ok_or(LiningError::NoRoom)?;
        let mut rest = line.nodes.as_slice();
        if let (Some(last), Some(first)) = (nodes.last_mut(), rest.first())
            && last.p.distance(first.p) < ON
        {
            last.h_out = if first.h_out == first.p { last.p } else { first.h_out };
            rest = rest.get(1..).unwrap_or(&[]);
        }
        nodes.extend_from_slice(rest);
    }
    if let [first, .., last] = nodes.as_mut_slice()
        && first.p.distance(last.p) < ON
    {
        first.h_in = if last.h_in == last.p { first.p } else { last.h_in };
        nodes.pop();
    }
    let made = Line { nodes, closed: true };
    if crosses_itself(&made) || made.signed_area() * sense <= 0.0 {
        Err(LiningError::NoRoom)
    } else {
        Ok(made.divided_as(std::slice::from_ref(outline)))
    }
}

/// `line` moved by `width` to the side that is outside for an outline that turns from x to y.
pub(crate) fn beside_line(line: &Line, width: f64) -> Option<Line> {
    let forth: Vec<CubicBez> = line.iter_segments().collect();
    let turned = |v: &[CubicBez]| v.iter().rev().map(|c| CubicBez::new(c.p3, c.p2, c.p1, c.p0)).collect::<Vec<_>>();
    let curves = if width > 0.0 { beside(&forth, width)? } else { turned(&beside(&turned(&forth), -width)?) };
    let mut nodes = vec![];
    let mut h_in = curves.first()?.p0;
    for c in &curves {
        nodes.push(Node::new(c.p0, h_in, c.p1));
        h_in = c.p2;
    }
    let last = curves.last()?.p3;
    nodes.push(Node::new(last, h_in, last));
    let mut made = Line { nodes, closed: false };
    for i in 1..made.nodes.len().saturating_sub(1) {
        let smooth = !crate::measure::bends(&made, i);
        if let Some(n) = made.nodes.get_mut(i) {
            n.smooth = smooth && n.h_in != n.p && n.h_out != n.p;
        }
    }
    Some(made)
}

/// `line` run on straight at both ends.
pub(crate) fn longer(line: &Line) -> Line {
    let mut line = line.clone();
    let last = line.nodes.len().saturating_sub(1);
    let (start, end) = (directions(&line, 0).1, directions(&line, last).0);
    if let (Some(v), Some(n)) = (end, line.nodes.last().copied()) {
        line.nodes.push(Node::corner(n.p + v * BEYOND));
    }
    if let (Some(v), Some(n)) = (start, line.nodes.first().copied()) {
        line.nodes.insert(0, Node::corner(n.p - v * BEYOND));
    }
    line
}

/// Where the seam `a` meets the next one, `b`, near the old corner. None when both only go on into each
/// other: then their ends are joined.
pub(crate) fn meeting(a: &Line, b: &Line, corner: Point) -> Option<Point> {
    let (end, start) = (a.nodes.last()?.p, b.nodes.first()?.p);
    if end.distance(start) < ON {
        return Some(end);
    }
    let (Some(u), Some(v)) = (directions(a, a.nodes.len() - 1).0, directions(b, 0).1) else { return None };
    if u.cross(v).atan2(u.dot(v)).abs() < 0.05 {
        return None;
    }
    let (a, b) = (longer(a), longer(b));
    let mut at = crossings(&a, &b);
    // A crossing right at a point of one of them can slip through.
    let touches = |line: &Line, other: &Line| {
        let on = |p: &Point| other.nearest(*p).is_some_and(|n| n.distance < 1e-6);
        line.nodes.iter().map(|n| n.p).filter(on).collect::<Vec<_>>()
    };
    at.extend(touches(&a, &b));
    at.extend(touches(&b, &a));
    let far = |p: &Point| p.distance(corner);
    let near = at.into_iter().min_by(|p, q| far(p).total_cmp(&far(q)))?;
    // Two seams that nearly run on would meet far away.
    (far(&near) < 5.0 * end.distance(corner).max(start.distance(corner)) + ON).then_some(near)
}

/// The stretch of `line`, run on where needed, from `from` to `to`; its own ends where there is none.
pub(crate) fn between(line: &Line, from: Option<Point>, to: Option<Point>) -> Option<Line> {
    let own = [line.nodes.first()?.p, line.nodes.last()?.p];
    let (from, to) = (from.unwrap_or(own[0]), to.unwrap_or(own[1]));
    let mut long = longer(line);
    let mut put = |p: Point| {
        let at = long.nearest(p).filter(|at| at.distance < 0.01)?;
        long.insert(at.seg, at.t)?;
        Some(at.p)
    };
    let (a, b) = (put(from)?, put(to)?);
    let index = |p: Point| (0..long.nodes.len()).min_by(|i, k| dist(&long, *i, p).total_cmp(&dist(&long, *k, p)));
    let (i, k) = (index(a)?, index(b)?);
    if i >= k {
        return None;
    }
    let mut nodes = long.nodes.get(i..=k)?.to_vec();
    // A straight end that ran on needs no point where it ended.
    let needless = |n: &[Node]| {
        matches!(n, [x, y, z] if x.h_out == x.p && y.h_in == y.p && y.h_out == y.p && z.h_in == z.p && {
            let (u, v): (Vec2, Vec2) = (y.p - x.p, z.p - y.p);
            u.cross(v).abs() < 1e-9 * u.hypot() * v.hypot() + 1e-12
        })
    };
    let mut at = 0;
    while at + 2 < nodes.len() {
        if nodes.get(at..at + 3).is_some_and(needless) {
            nodes.remove(at + 1);
        } else {
            at += 1;
        }
    }
    if let Some(n) = nodes.first_mut() {
        *n = n.without_in();
        n.p = from;
    }
    if let Some(n) = nodes.last_mut() {
        *n = n.without_out();
        n.p = to;
    }
    let mut line = Line { nodes, closed: false };
    snapped(&mut line);
    Some(line)
}

fn dist(line: &Line, i: usize, p: Point) -> f64 {
    line.nodes.get(i).map_or(f64::INFINITY, |n| n.p.distance(p))
}

/// Handles that were on a point which moved a hair lie on it again.
fn snapped(line: &mut Line) {
    for n in &mut line.nodes {
        let p = n.p;
        for h in [&mut n.h_in, &mut n.h_out] {
            if h.distance(p) < 1e-6 {
                *h = p;
            }
        }
    }
}
