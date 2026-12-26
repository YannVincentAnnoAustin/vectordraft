//! The piece that some picked lines of a draft go around. The lines may cross and stick out beyond each
//! other, and they may be picked in any order. What is not closed is told, never guessed.

use kurbo::{Affine, CubicBez, ParamCurve, Point};

use crate::areas::{AreaError, Areas, JOIN};
use crate::block::GAP;
use crate::measure::{length, segment_length};
use crate::shape::{Line, inside};
use crate::split::{crossings, meet};

/// A line that is this near to another one touches it (cm).
const ON: f64 = 1e-7;
/// A line whose end is no farther than this behind a crossing sticks out there and misses nothing (cm).
const BEHIND: f64 = 10.0 * GAP;

/// Why picked lines make no piece.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum PickError {
    /// The places where the outline is still open.
    #[error("The outline is not closed yet. Go on at the marked places, or take off the line that does not belong")]
    Open(Vec<Point>),
    #[error("These lines enclose several parts that do not touch each other. Take off the lines that do not belong")]
    Apart,
    #[error("There are too many lines to look at")]
    TooMany,
}

/// The piece that picked lines go around.
#[derive(Clone, Debug, PartialEq)]
pub struct Around {
    pub outline: Line,
    /// The picked lines as they were given, but where an end missed another line by less than [`GAP`], it
    /// meets it now.
    pub lines: Vec<Line>,
    /// For each of them, whether the outline runs along it. The others lie on the piece.
    pub edge: Vec<bool>,
}

/// The piece that `picked` go around. When they enclose several areas, it is all of them together.
pub fn around(picked: &[Line]) -> Result<Around, PickError> {
    // In an order of their own, so that the order of picking doesn't matter.
    let mut order: Vec<usize> = (0..picked.len()).collect();
    let key = |i: &usize| picked.get(*i).map(|l| l.nodes.iter().flat_map(|n| [n.p, n.h_in, n.h_out]).collect::<Vec<_>>()).unwrap_or_default();
    order.sort_by(|a, b| {
        let (a, b) = (key(a), key(b));
        let first = a.iter().zip(&b).map(|(p, q)| p.x.total_cmp(&q.x).then(p.y.total_cmp(&q.y))).find(|o| o.is_ne());
        first.unwrap_or_else(|| a.len().cmp(&b.len()))
    });
    let mut lines: Vec<Line> = order.iter().filter_map(|i| picked.get(*i).cloned()).collect();
    close_gaps(&mut lines);

    let areas = Areas::of(&lines).map_err(|_| PickError::TooMany)?;
    let all: Vec<usize> = (0..areas.len()).collect();
    if all.is_empty() {
        return Err(PickError::Open(loose_ends(&lines, |_| true)));
    }
    let made = areas.copy_out(&all).map_err(|e| match e {
        AreaError::Apart => PickError::Apart,
        AreaError::TooMany => PickError::TooMany,
        AreaError::NoArea => PickError::Open(loose_ends(&lines, |_| true)),
    })?;
    let region = made.outline.to_path();
    let places = |l: &Line| l.iter_segments().flat_map(|s| (0..8).map(move |k| s.eval((f64::from(k) + 0.5) / 8.0))).collect::<Vec<_>>();
    let along = |p: &Point| made.outline.nearest(*p).is_some_and(|n| n.distance <= JOIN);
    // Of two lines on each other only one was looked at: the other one is found by where it lies.
    let edge: Vec<bool> = lines.iter().enumerate().map(|(i, l)| made.edge.contains(&i) || places(l).iter().all(along)).collect();
    let used = |i: usize| {
        edge.get(i) == Some(&true)
            || made.inner.iter().any(|(_, k)| *k == i)
            || lines.get(i).is_some_and(|l| places(l).iter().any(|p| along(p) || inside(&region, *p)))
    };
    // A line beside what is enclosed belongs to an outline that is not closed yet.
    if (0..lines.len()).any(|i| !used(i)) {
        return Err(PickError::Open(loose_ends(&lines, |i| !used(i))));
    }
    let mut out = Around { outline: made.outline, lines: picked.to_vec(), edge: vec![false; picked.len()] };
    for ((i, line), edge) in order.into_iter().zip(lines).zip(edge) {
        out.lines.get_mut(i).into_iter().for_each(|l| l.clone_from(&line));
        out.edge.get_mut(i).into_iter().for_each(|e| *e = edge);
    }
    Ok(out)
}

/// What an end of a line needs to meet another one.
enum Miss {
    /// It goes to this place.
    Short(Point),
    /// The line stops at this place on it.
    Long(Point),
}

/// Let every end that misses another line by less than [`GAP`] meet it.
fn close_gaps(lines: &mut [Line]) {
    for i in 0..lines.len() {
        for last in [false, true] {
            let missed = missed(lines, i, last);
            let (Some(miss), Some(line)) = (missed, lines.get_mut(i)) else { continue };
            match miss {
                Miss::Short(to) => {
                    let node = if last { line.nodes.last_mut() } else { line.nodes.first_mut() };
                    node.into_iter().for_each(|n| *n = n.turned(Affine::translate(to - n.p)));
                }
                Miss::Long(at) => {
                    let Some(k) = line.nearest(at).and_then(|n| line.insert(n.seg, n.t)) else { continue };
                    if last && k > 0 {
                        line.nodes.truncate(k + 1);
                    } else if !last && k + 1 < line.nodes.len() {
                        line.nodes.drain(..k);
                    }
                }
            }
        }
    }
}

/// How the end of line `i` misses the lines nearby. An end that touches one, or that sticks out well
/// behind a crossing, misses nothing.
fn missed(lines: &[Line], i: usize, last: bool) -> Option<Miss> {
    let line = lines.get(i).filter(|l| !l.closed && length(l) > 2.0 * GAP)?;
    let end = if last { line.nodes.last() } else { line.nodes.first() }?.p;
    let others = || lines.iter().enumerate().filter(move |(k, _)| *k != i).map(|(_, l)| l);
    let near: Vec<(&Line, f64, Point)> = others().filter_map(|l| l.nearest(end).map(|n| (l, n.distance, n.p))).filter(|(_, d, _)| *d < GAP).collect();
    if near.iter().any(|(_, d, _)| *d < ON) {
        return None;
    }
    let nearest = |all: Vec<Point>| all.into_iter().map(|p| (p.distance(end), p)).min_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((d, at)) = nearest(near.iter().flat_map(|(l, ..)| crossings(line, l)).collect()).filter(|(d, _)| *d <= BEHIND) {
        // So little of it would pull the corner off the crossing.
        return (d <= 3.0 * JOIN).then_some(Miss::Long(at));
    }
    // The end of another line counts before the line itself. This line may be meant to close by itself.
    let own = if last { line.nodes.first() } else { line.nodes.last() };
    let ends = others().filter(|l| !l.closed).flat_map(|l| [l.nodes.first(), l.nodes.last()]).chain([own]).flatten().map(|n| n.p);
    if let Some((_, to)) = nearest(ends.collect()).filter(|(d, _)| *d < GAP) {
        return (to != end).then_some(Miss::Short(to));
    }
    // A straight line goes on straight.
    let s = if last { line.segment(line.segments().checked_sub(1)?) } else { line.segment(0) }?;
    if s.p1 == s.p0 && s.p2 == s.p3 {
        let from = if last { s.p0 } else { s.p3 };
        let on = end + (end - from).normalize() * (2.0 * GAP);
        let further = CubicBez::new(end, end, on, on);
        let hits = near.iter().flat_map(|(l, ..)| l.iter_segments()).flat_map(|s| meet(further, s)).collect();
        if let Some((_, to)) = nearest(hits) {
            return Some(Miss::Short(to));
        }
    }
    near.iter().min_by(|a, b| a.1.total_cmp(&b.1)).map(|(.., p)| Miss::Short(*p))
}

/// Where the outline has to go on: at both ends of a line that meets no other one, and at the far end of
/// one that meets the others at one place only. Of the lines `which` alone.
fn loose_ends(lines: &[Line], which: impl Fn(usize) -> bool) -> Vec<Point> {
    let ends = |l: &Line| [l.nodes.first(), l.nodes.last()].into_iter().flatten().map(|n| n.p).collect::<Vec<_>>();
    let mut out = vec![];
    let mut any = vec![];
    for (i, line) in lines.iter().enumerate().filter(|(i, l)| which(*i) && !l.closed) {
        let meets = lines.iter().enumerate().filter(|(k, _)| *k != i).flat_map(|(_, l)| [crossings(line, l), crossings(l, line)].concat());
        let along: Vec<f64> =
            meets.filter_map(|p| line.nearest(p)).filter(|n| n.distance <= JOIN).map(|n| before(line, n.seg) + line.into_segment(&n)).collect();
        let (first, last) = along.iter().fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
        let ends = ends(line);
        any.extend(ends.iter().copied());
        if along.is_empty() {
            out.extend(ends);
        } else if last - first < 3.0 * GAP {
            // The longer way from there on is the one that was meant.
            out.extend(if first + last > length(line) { ends.first() } else { ends.last() });
        }
    }
    if out.is_empty() { any } else { out }
}

/// How long `line` is before its segment `seg`.
fn before(line: &Line, seg: usize) -> f64 {
    (0..seg).map(|i| segment_length(line, i)).sum()
}
