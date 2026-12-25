//! Which side a closed dart is folded to: towards the centre front or back, where that can be told
//! from the outline alone, and down where it lies across.

use kurbo::{Point, Shape as _};

use super::Fold;
use crate::measure::directions;
use crate::over::Seams;
use crate::shape::Line;

/// The centre goes on up to the neck, the side only to the armhole: at least this much higher (cm).
const HIGHER: f64 = 5.0;
/// A seam that goes on over a corner bends less than this there (radians).
const GOES_ON: f64 = 0.6;
/// The centre is no farther off a straight line than this share of its length.
const STRAIGHT: f64 = 0.04;

/// Both halves of an opened piece are mirror images this closely (cm).
const ALIKE: f64 = 0.02;

/// The corners of the darts of `outline` that go to [`Fold::End`] to lie towards the centre, or down
/// when they lie across an upright piece, as a bust dart in the side seam does. All others go to
/// [`Fold::Start`]: also where the centre can't be told.
pub fn towards_centre(outline: &Line) -> Vec<usize> {
    let at = Seams::of(outline);
    if at.darts.is_empty() {
        return vec![];
    }
    let middle = middle(outline);
    let known = centre(outline, &at).or(middle);
    let size = outline.to_path().bounding_box();
    let upright = known.is_some() || size.height() > size.width();
    let n = at.all.len();
    let to_end = |d: &&super::DartAt| {
        let Some((first, second)) = at.all.get(d.corner).zip(at.all.get((d.corner + 1) % n)).map(|(first, second)| (first.start, second.end)) else {
            return false;
        };
        let wide = first.distance(second);
        let out = first.midpoint(second) - d.tip;
        // Down is more.
        if upright && out.x.abs() > out.y.abs() {
            return second.y - first.y > 0.5 * wide;
        }
        known.is_some_and(|(a, b)| {
            let off = |p: Point| ((p - a).cross(b - a) / (b - a).hypot()).abs();
            off(first) - off(second) > 0.5 * wide
        })
    };
    at.darts.iter().filter(to_end).map(|d| d.corner).collect()
}

/// The centre of a piece that was opened out: the upright line its two halves mirror each other in.
fn middle(outline: &Line) -> Option<(Point, Point)> {
    let size = outline.to_path().bounding_box();
    let x = size.center().x;
    let there = |p: Point| outline.nodes.iter().any(|n| n.p.distance(p) < ALIKE);
    let alike = outline.nodes.iter().all(|n| there(Point::new(2.0 * x - n.p.x, n.p.y)));
    alike.then_some((Point::new(x, size.y1), Point::new(x, size.y0)))
}

/// The ends of the centre front or back of a piece that stands upright (y points down): of the two
/// edges that go up from the hem the one that goes up clearly farther.
fn centre(outline: &Line, at: &Seams) -> Option<(Point, Point)> {
    let n = at.all.len();
    let flat = |i: &usize| at.all.get(*i).is_some_and(|s| (s.end.x - s.start.x).abs() > 2.0 * (s.end.y - s.start.y).abs());
    let low = |i: &usize| at.all.get(*i).map_or(f64::MIN, |s| s.start.y + s.end.y);
    let hem = (0..n).filter(|i| !at.is_leg(*i)).filter(flat).max_by(|a, b| low(a).total_cmp(&low(b)))?;
    let wide = at.all.get(hem).map(|s| s.start.distance(s.end))?;
    let [on, back] = [true, false].map(|way| climb(outline, at, hem, way));
    let (on, back) = (on?, back?);
    // Up is less.
    let taller = if on.1.y < back.1.y - HIGHER {
        on
    } else if back.1.y < on.1.y - HIGHER {
        back
    } else {
        return None;
    };
    let (a, b, bends) = taller;
    (a.distance(b) > wide && bends < STRAIGHT * a.distance(b)).then_some((a, b))
}

/// The edge that goes up from the end of seam `hem` (`on`) or from its start: where it starts and ends,
/// and how far it is off the straight line between them.
fn climb(outline: &Line, at: &Seams, hem: usize, on: bool) -> Option<(Point, Point, f64)> {
    let n = at.all.len();
    let next = |i: usize| if on { (i + 1) % n } else { (i + n - 1) % n };
    let ends = |i: usize| at.all.get(i).map(|s| if on { (s.start, s.end) } else { (s.end, s.start) });
    let mut i = next(hem);
    let (from, mut to) = ends(i)?;
    let mut corners = vec![];
    while corners.len() < n {
        let (over, k) = at.beyond(i, on).map_or((false, next(i)), |(_, k)| (true, k));
        let Some((start, end)) = ends(k).filter(|_| !at.is_leg(k)) else { break };
        let corner = at.all.get(i).map(|s| if on { s.to } else { s.from })?;
        let goes_on = match directions(outline, corner) {
            _ if over => (start - from).normalize().dot((end - start).normalize()) > GOES_ON.cos(),
            (Some(u), Some(v)) => u.cross(v).atan2(u.dot(v)).abs() < GOES_ON,
            _ => false,
        };
        if !goes_on {
            break;
        }
        corners.push(to);
        (i, to) = (k, end);
    }
    let v = to - from;
    let upright = v.y < 0.0 && v.y.abs() > 2.0 * v.x.abs();
    let off = |p: &Point| ((*p - from).cross(v) / v.hypot()).abs();
    upright.then(|| (from, to, corners.iter().map(off).fold(0.0, f64::max)))
}

/// `fold`, the other way round when `turned`.
pub(super) fn folded(fold: Fold, turned: bool) -> Fold {
    match (fold, turned) {
        (Fold::Start, false) | (Fold::End, true) => Fold::Start,
        _ => Fold::End,
    }
}
