//! What every seam of a piece is given, kept while the piece changes.

use super::{Corner, Fold, Plan, Width, darts, towards_centre};
use crate::cut::EVENED;
use crate::measure::{Seam, seams};
use crate::shape::Line;

/// The width of a seam that nothing is known about (cm).
pub const USUAL: f64 = 1.0;
/// Seams whose lengths differ by less are taken for the same one (cm).
const SAME_LENGTH: f64 = 0.01;
/// A seam shorter than this is a step between two others (cm).
const TINY: f64 = 0.1;

/// What one seam is given.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Given {
    pub width: f64,
    /// It is a hem: its allowance is folded over, so its ends are mirrored to lie edge to edge.
    pub hem: bool,
    /// How long the seam was when this was given (cm).
    pub length: f64,
}

impl Given {
    pub fn new(width: f64, hem: bool, length: f64) -> Self {
        Self { width, hem, length }
    }
}

/// What the seams of a piece are given to begin with: the usual width, none on the legs of darts.
pub fn first(outline: &Line) -> Vec<Given> {
    let mut out: Vec<Given> = seams(outline).iter().map(|s| Given::new(USUAL, false, s.length)).collect();
    let n = out.len().max(1);
    for d in darts(outline) {
        for i in [d.corner, (d.corner + 1) % n] {
            out.iter_mut().skip(i).take(1).for_each(|g| g.width = 0.0);
        }
    }
    out
}

/// What was given to the seams of an outline that has changed since, for its seams as they are now.
/// As many seams as before keep theirs in order; otherwise a seam takes what one as long was given.
pub fn carried(old: &[Given], outline: &Line) -> Vec<Given> {
    let mut out = first(outline);
    if old.len() == out.len() {
        for (new, was) in out.iter_mut().zip(old) {
            *new = Given { length: new.length, ..*was };
        }
        return out;
    }
    let mut left: Vec<&Given> = old.iter().collect();
    for new in &mut out {
        let nearest = left.iter().enumerate().map(|(i, g)| (i, (g.length - new.length).abs())).min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((i, _)) = nearest.filter(|(_, by)| *by < SAME_LENGTH) {
            let was = left.remove(i);
            (new.width, new.hem) = (was.width, was.hem);
        }
    }
    out
}

/// What was given to the seams of `old`, for the seams of `new` that lie on them. `back` tells where
/// a place of the new outline was on the old one. A seam that is on none of them takes `other`; the
/// legs of a dart take nothing then. What a closed dart leaves of a leg is no leg any more, and a tiny
/// seam is none that anyone sewed: they take what the wider seam beside them has, so that the cutting
/// line runs on past them.
pub fn moved(old: (&Line, &[Given]), new: &Line, other: f64, back: impl Fn(kurbo::Point) -> kurbo::Point) -> Vec<Given> {
    let (line, given) = old;
    let was = seams(line);
    let legs = first(line);
    let now = seams(new);
    let mut lost = vec![];
    let start = first(new).into_iter().zip(&now).enumerate();
    let mut out: Vec<Given> = start
        .map(|(k, (start, seam))| {
            let on = middle(new, seam).and_then(|p| line.nearest(back(p))).filter(|n| n.distance < EVENED);
            let found = on.and_then(|n| was.iter().position(|s| holds(line, s, n.seg)));
            let rest = |i: usize| legs.get(i).is_some_and(|g| g.width == 0.0 && seam.length < 0.5 * g.length);
            if start.width > 0.0 && (seam.length < TINY || found.is_some_and(rest)) {
                lost.push(k);
            }
            match found.and_then(|i| given.get(i)) {
                Some(g) => Given { length: seam.length, ..*g },
                None if start.width == 0.0 => start,
                None => Given { width: other, ..start },
            }
        })
        .collect();
    let n = out.len();
    for k in lost.iter().copied() {
        // The nearest seam on either side that knows its width; the legs of a dart have none to give.
        let known = |i: &usize| !lost.contains(i) && out.get(*i).is_some_and(|g| g.width > 0.0);
        let beside = [(1..n).map(|d| (k + n - d) % n).find(known), (1..n).map(|d| (k + d) % n).find(known)];
        let wider = beside.into_iter().flatten().filter_map(|i| out.get(i)).copied().max_by(|a, b| a.width.total_cmp(&b.width));
        if let (Some(from), Some(to)) = (wider, out.get_mut(k)) {
            (to.width, to.hem) = (from.width, from.hem);
        }
    }
    out
}

/// Does `seam` run over segment `seg`?
pub fn holds(line: &Line, seam: &Seam, seg: usize) -> bool {
    let n = line.nodes.len().max(1);
    let count = if seam.to > seam.from { seam.to - seam.from } else { seam.to + n - seam.from };
    (seg + n - seam.from) % n < count
}

/// A place in the middle of the seam's longest segment.
fn middle(line: &Line, seam: &Seam) -> Option<kurbo::Point> {
    use kurbo::ParamCurve;
    let segments = (0..line.segments()).filter(|i| holds(line, seam, *i));
    let longest = segments.max_by(|a, b| crate::measure::segment_length(line, *a).total_cmp(&crate::measure::segment_length(line, *b)))?;
    line.segment(longest).map(|s| s.eval(0.5))
}

/// The plan for what the seams are given. At both ends of a hem its allowance is the mirror image of
/// the piece, so that it fits once it is folded over; between two hems the corner is mitred. All other
/// edges run on until they meet.
pub fn plan(given: &[Given]) -> Plan {
    let n = given.len();
    let hem = |i: usize| given.get(i % n.max(1)).is_some_and(|g| g.hem);
    let corners = (0..n)
        .map(|i| match (hem(i), hem(i + 1)) {
            (true, false) => Corner::MirrorFirst,
            (false, true) => Corner::MirrorSecond,
            (true, true) => Corner::Mitre,
            _ => Corner::Extend,
        })
        .collect();
    Plan { seams: given.iter().map(|g| Width::even(g.width)).collect(), corners, ..Plan::even(&Line::default(), 0.0) }
}

/// The same for the darts of `outline`, too: they are folded towards the centre front or back where that
/// can be told, and all of them to the other side with `other`.
pub fn plan_for(given: &[Given], outline: &Line, other: bool) -> Plan {
    let fold = if other { Fold::End } else { Fold::Start };
    Plan { fold, over: towards_centre(outline), ..plan(given) }
}

/// What was given to the seams of `old`, for the seams of `new`, whose segments come from those of
/// `old` that `from` names. A number that is none of theirs means a new edge.
pub fn by_segment(old: (&Line, &[Given]), new: &Line, from: &[usize]) -> Vec<Given> {
    let (line, given) = old;
    let was = seams(line);
    first(new)
        .into_iter()
        .zip(seams(new))
        .map(|(start, seam)| {
            let segments = (0..new.segments()).filter(|i| holds(new, &seam, *i));
            let longest = segments.max_by(|a, b| crate::measure::segment_length(new, *a).total_cmp(&crate::measure::segment_length(new, *b)));
            let old =
                longest.and_then(|i| from.get(i)).filter(|seg| **seg < line.segments()).and_then(|seg| was.iter().position(|s| holds(line, s, *seg)));
            old.and_then(|i| given.get(i)).map_or(start, |g| Given { length: seam.length, ..*g })
        })
        .collect()
}
