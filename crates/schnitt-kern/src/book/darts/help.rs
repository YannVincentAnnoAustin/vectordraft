//! Finding out how a help piece with closed darts was made: which darts of the piece are closed on it,
//! and where it lies. The person drew on it, moved it or turned it meanwhile; what they left as it was tells.

use kurbo::{Affine, Point};

use super::shared::{Closing, Res};
use crate::closed::{OpenDart, open_darts};
use crate::shape::{Line, Piece};

/// Points of the help piece this near to where they should be are the same (cm).
const NEAR: f64 = 0.02;
/// The fewest points that tell where a piece lies.
const LEAST: usize = 4;
/// The most darts whose combinations are tried.
const MOST: usize = 5;

/// A way `plan` can lie on `help`, and how many of its points do then.
pub struct Lies {
    pub by: Affine,
    pub points: usize,
    off: f64,
}

/// Everywhere `plan` can lie so that one of its longer edges is on an edge of `help`, the best first.
pub fn ways(plan: &Line, help: &Line) -> Vec<Lies> {
    let mut out: Vec<Lies> = vec![];
    for s in plan.iter_segments().filter(|s| s.p0.distance(s.p3) > 1.0) {
        let v = s.p3 - s.p0;
        for t in help.iter_segments().filter(|t| (t.p0.distance(t.p3) - v.hypot()).abs() < NEAR) {
            for (a, b) in [(t.p0, t.p3), (t.p3, t.p0)] {
                let w = b - a;
                let by = Affine::translate(a - s.p0) * Affine::rotate_about(v.cross(w).atan2(v.dot(w)), s.p0);
                let far = |p: Point| help.nodes.iter().map(|n| n.p.distance(by * p)).fold(f64::INFINITY, f64::min);
                let on: Vec<f64> = plan.nodes.iter().map(|n| far(n.p)).filter(|d| *d < NEAR).collect();
                out.push(Lies { by, points: on.len(), off: on.iter().sum() });
            }
        }
    }
    out.sort_by(|a, b| b.points.cmp(&a.points).then(a.off.total_cmp(&b.off)));
    out
}

/// The darts of a piece that are closed on a help piece, and the way from the help piece back to where the
/// closed piece lies.
pub struct Found {
    pub closing: Closing,
    pub back: Affine,
}

/// How `help` was made of `piece`.
pub fn find(piece: &Piece, help: &Line) -> Res<Found> {
    let darts = open_darts(&piece.outline);
    if darts.is_empty() {
        return Err("This piece has no open dart".into());
    }
    // Where the piece was opened meanwhile: at the mouth of a dart of the help piece, seen from the part that stayed.
    let mut opened: Vec<Option<Point>> = vec![None];
    for lies in ways(&piece.outline, help).into_iter().filter(|l| l.points >= LEAST).take(12) {
        let back = lies.by.inverse();
        for p in open_darts(help).iter().flat_map(|d| d.ends).map(|p| back * p) {
            let on = piece.outline.nearest(p).filter(|n| n.distance < NEAR).map(|n| n.p);
            let new = |p: &Point| opened.iter().flatten().all(|q| q.distance(*p) > NEAR);
            let own = |p: &Point| darts.iter().any(|d| d.ends.iter().any(|e| e.distance(*p) < NEAR));
            if let Some(p) = on.filter(|p| new(p) && !own(p)) {
                opened.push(Some(p));
            }
        }
    }
    let count = darts.len().min(MOST);
    let mut best: Option<(usize, f64, Found)> = None;
    for set in (1..1usize << count).rev() {
        let some: Vec<OpenDart> = darts.iter().enumerate().filter(|(i, _)| set & (1 << i) != 0).map(|(_, d)| *d).collect();
        for to in &opened {
            let Ok(closing) = Closing::plan(piece, &some, *to) else { continue };
            let Some(lies) = ways(&closing.closed.piece.outline, help).into_iter().next() else { continue };
            // The closed dart must be closed there, too: every point that is missing counts against it.
            let better = best.as_ref().is_none_or(|(n, off, _)| lies.points > *n || (lies.points == *n && lies.off < *off - 1e-6));
            if lies.points >= LEAST && better {
                best = Some((lies.points, lies.off, Found { closing, back: lies.by.inverse() }));
            }
        }
    }
    best.map(|b| b.2).ok_or_else(|| "This help piece does not belong to the piece. Click the piece it was made from first".into())
}

/// `help`, moved back, with the points of `plan` wherever it is as it was.
pub fn restored(help: &Line, plan: &Line) -> Line {
    let mut out = help.clone();
    for n in &mut out.nodes {
        let Some(old) = plan.nodes.iter().find(|o| o.p.distance(n.p) < 1e-3) else { continue };
        let near = |h: Point, was: Point| if h.distance(was) < 2e-3 { was } else { h };
        // The outline comes by a tip more than once: its handles are left as they are there.
        let once = plan.nodes.iter().filter(|o| o.p.distance(old.p) < 1e-3).count() == 1;
        let by = old.p - n.p;
        let moved = |h: Point| if h.distance(n.p) < 1e-9 { old.p } else { h + by };
        let (a, b) = (moved(n.h_in), moved(n.h_out));
        (n.h_in, n.h_out) = if once { (near(a, old.h_in), near(b, old.h_out)) } else { (a, b) };
        n.p = old.p;
        n.divides |= old.divides;
    }
    out
}
