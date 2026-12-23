//! Marks on a piece: notches on its seams and the grain line.

use kurbo::{ParamCurve, ParamCurveDeriv, Point, Vec2};

use crate::shape::{Line, SAME, inside};

/// How long a notch is on a seam without an allowance (cm); it points into the piece then.
pub const INWARD: f64 = 0.5;
/// How long the arrow heads of a grain line are (cm).
const HEAD: f64 = 1.0;
/// The widest an allowance can be (cm).
const FARTHEST: f64 = 200.0;
/// How near a corner counts as at it (cm).
const AT_CORNER: f64 = 0.02;
/// The shortest grain line (cm).
const SHORTEST: f64 = 3.0;
/// How much of the piece the grain line runs over at most, and its greatest length (cm).
const SHARE: f64 = 0.7;
const LONGEST: f64 = 40.0;

/// A notch across the allowance of the seam nearest to `at`: from the seam line, square to it, to
/// the cutting line. Without one it points into the piece. At a corner between two seams it goes to
/// the one that has an allowance there. Its first point is on the seam line.
pub fn notch(outline: &Line, cut_line: Option<&Line>, at: Point) -> Option<Line> {
    let near = outline.nearest(at)?;
    let region = outline.to_path();
    // The segments that `at` is on: two at a corner.
    let mut on: Vec<(usize, f64)> = vec![(near.seg, near.t)];
    let count = outline.segments();
    for (seg, t) in [((near.seg + count - 1) % count.max(1), 1.0), ((near.seg + 1) % count.max(1), 0.0)] {
        let end = outline.segment(seg).map(|c| c.eval(t));
        if seg != near.seg && end.is_some_and(|p| p.distance(near.p) < AT_CORNER) {
            on.push((seg, t));
        }
    }
    // Square to the edge there, away from the piece.
    let outward = |(seg, t): (usize, f64)| {
        let c = outline.segment(seg)?;
        let straight = c.p1 == c.p0 && c.p2 == c.p3;
        let along = if straight { c.p3 - c.p0 } else { c.deriv().eval(t.clamp(1e-6, 1.0 - 1e-6)).to_vec2() };
        if along.hypot() < SAME {
            return None;
        }
        let square = Vec2::new(-along.y, along.x).normalize();
        let inner = c.eval(t.clamp(0.02, 0.98)) + square * 0.01;
        Some(if inside(&region, inner) { -square } else { square })
    };
    let across = |out: Vec2| {
        let ray = kurbo::Line::new(near.p, near.p + out * FARTHEST);
        let first = |line: &Line, least: f64| {
            let hits = line.iter_segments().flat_map(|s| kurbo::PathSeg::Cubic(s).intersect_line(ray));
            hits.map(|h| h.line_t * FARTHEST).filter(|t| *t > least).min_by(f64::total_cmp)
        };
        let end = first(cut_line?, 1e-3)?;
        // Beyond the piece's own edge, or farther than it is elsewhere, the cutting line is another
        // seam's: that is so across a dart.
        let own = first(outline, 1e-3).is_none_or(|edge| edge > end - 1e-6) && end < 1.5 * cut_line?.nearest(near.p)?.distance + 0.1;
        own.then(|| near.p + out * end)
    };
    let ways: Vec<Vec2> = on.into_iter().filter_map(outward).collect();
    let end = ways.iter().find_map(|out| across(*out)).or_else(|| ways.first().map(|out| near.p - *out * INWARD))?;
    Some(Line::polyline([near.p, end]))
}

/// The grain line through `at`, in the direction of `along`: as one line with an arrow head at each
/// end, on the stretch of the piece around `at`.
pub fn grain(outline: &Line, at: Point, along: Vec2) -> Option<Line> {
    if !(along.hypot() > SAME && at.is_finite()) || !inside(&outline.to_path(), at) {
        return None;
    }
    let along = along.normalize();
    let across = kurbo::Line::new(at - along * 1_000.0, at + along * 1_000.0);
    let hits: Vec<f64> =
        outline.iter_segments().flat_map(|s| kurbo::PathSeg::Cubic(s).intersect_line(across)).map(|h| (h.line_t - 0.5) * 2_000.0).collect();
    let before = hits.iter().copied().filter(|v| *v <= 0.0).max_by(f64::total_cmp)?;
    let after = hits.iter().copied().filter(|v| *v > 0.0).min_by(f64::total_cmp)?;
    let length = ((after - before) * SHARE).min(LONGEST);
    if length < SHORTEST {
        return None;
    }
    let middle = at + along * (0.5 * (before + after));
    let (a, b) = (middle - along * (0.5 * length), middle + along * (0.5 * length));
    let side = Vec2::new(-along.y, along.x) * (0.35 * HEAD);
    let head = along * HEAD;
    Some(Line::polyline([a + head + side, a, a + head - side, a, b, b - head + side, b, b - head - side]))
}
