//! Marks on a piece: notches on its seams and the grain line.

use kurbo::{ParamCurve, ParamCurveDeriv, Point, Vec2};

use crate::lay_on::run::far_along;
use crate::measure::{Seam, place_on, seam_line, seams};
use crate::meet::hits;
use crate::shape::{Line, SAME, inside};

/// How long a notch is on a seam without an allowance (cm); it points into the piece then.
pub const INWARD: f64 = 0.5;
/// How long the arrow heads of a grain line are (cm).
const HEAD: f64 = 1.0;
/// A grain line that leans less than this against the level (the sine of 5 degrees) is level.
const LEVEL: f64 = 0.087;
/// The widest an allowance can be (cm).
const FARTHEST: f64 = 200.0;
/// How near a corner counts as at it (cm).
const AT_CORNER: f64 = 0.02;
/// The end of a seam that moved less than this stayed (cm).
const STAYED: f64 = 0.02;
/// The shortest grain line (cm).
const SHORTEST: f64 = 1.5;
/// How much of the piece the grain line runs over at most, and its greatest length (cm).
const SHARE: f64 = 0.7;
const LONGEST: f64 = 40.0;

/// Where a notch at `at` on the seam line of `old` goes when the outline becomes `new`, whose segments take the
/// place of those of `old` that `segments` names: as far along its seam from the end that stayed, or else at the same
/// part of the seam. None when that part of the seam is gone.
pub fn follow(old: &Line, new: &Line, segments: &[Option<usize>], at: Point) -> Option<Point> {
    let seg = old.nearest(at)?.seg;
    let of = |line: &Line, s: &Seam| {
        let n = line.nodes.len().max(1);
        let count = if s.to > s.from { s.to - s.from } else { s.to + n - s.from };
        let from = s.from;
        (0..count).map(move |k| (from + k) % n).collect::<Vec<_>>()
    };
    let was = seams(old).into_iter().find(|s| of(old, s).contains(&seg))?;
    let own = of(old, &was);
    let far = far_along(&seam_line(old, &was), at);
    let meant = |s: &&Seam| of(new, s).iter().any(|i| segments.get(*i).copied().flatten().is_some_and(|i| own.contains(&i)));
    let all = seams(new);
    let now: Vec<&Seam> = all.iter().filter(meant).collect();
    let stays = |p: Point, q: Point| p.distance(q) < STAYED;
    // From the start of the seam as it is now.
    let measured = |s: &Seam| match () {
        () if stays(s.start, was.start) => Some(far),
        () if stays(s.end, was.end) => Some(s.length - (was.length - far)),
        () if stays(s.start, was.end) => Some(was.length - far),
        () if stays(s.end, was.start) => Some(s.length - far),
        () => None,
    };
    let (seam, cm) = match (now.iter().find_map(|s| Some((*s, measured(s)?))), now.as_slice()) {
        (Some(found), _) => found,
        (None, [only]) => (*only, far / was.length.max(SAME) * only.length),
        _ => return None,
    };
    (-SAME..=seam.length + SAME).contains(&cm).then(|| place_on(new, seam, cm))
}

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
            let ends = line.iter_segments().flat_map(|s| hits(&s, ray));
            ends.map(|h| h.on_line * FARTHEST).filter(|t| *t > least).min_by(f64::total_cmp)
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

/// Where the arrow of a grain line points. Down is down the page as the line is drawn now; a level
/// line, which has no lower end, points the way it was drawn for Down and against it for Up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Arrow {
    #[default]
    Down,
    Up,
    Both,
}

impl Arrow {
    pub const ALL: [Self; 3] = [Self::Down, Self::Up, Self::Both];

    /// What commands and tool options call it.
    pub fn key(self) -> &'static str {
        match self {
            Self::Down => "down",
            Self::Up => "up",
            Self::Both => "both",
        }
    }

    pub fn named(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.key() == key)
    }
}

/// The grain line through `at`, in the direction of `along`, on the stretch of the piece around
/// `at`, with its arrow pointing down.
pub fn grain(outline: &Line, at: Point, along: Vec2) -> Option<Line> {
    grain_pointing(outline, at, along, Arrow::Down)
}

/// [`grain`] with its arrow pointing as `arrow` says.
pub fn grain_pointing(outline: &Line, at: Point, along: Vec2, arrow: Arrow) -> Option<Line> {
    if !(along.hypot() > SAME && at.is_finite()) || !inside(&outline.to_path(), at) {
        return None;
    }
    let along = along.normalize();
    let across = kurbo::Line::new(at - along * 1_000.0, at + along * 1_000.0);
    let ends: Vec<f64> = outline.iter_segments().flat_map(|s| hits(&s, across)).map(|h| (h.on_line - 0.5) * 2_000.0).collect();
    let before = ends.iter().copied().filter(|v| *v <= 0.0).max_by(f64::total_cmp)?;
    let after = ends.iter().copied().filter(|v| *v > 0.0).min_by(f64::total_cmp)?;
    let length = ((after - before) * SHARE).min(LONGEST);
    if length < SHORTEST {
        return None;
    }
    let middle = at + along * (0.5 * (before + after));
    grain_between(middle - along * (0.5 * length), middle + along * (0.5 * length), arrow)
}

/// The grain line drawn from `a` to `b`, as one path of eight points: its ends are the second and the
/// fifth, whatever the arrow, so that the line keeps the way it was drawn and layout finds its ends.
/// The points of a head that is left out lie on the line right at its end: farther in, the line would be
/// drawn twice there and look thick, and on the end itself they would be taken for one point with it.
pub fn grain_between(a: Point, b: Point, arrow: Arrow) -> Option<Line> {
    if !(a.is_finite() && b.is_finite() && a.distance(b) > SAME) {
        return None;
    }
    let along = (b - a).normalize();
    let downward = along.y.abs() < LEVEL || along.y > 0.0;
    let (at_a, at_b) = match arrow {
        Arrow::Down => (!downward, downward),
        Arrow::Up => (downward, !downward),
        Arrow::Both => (true, true),
    };
    let side = Vec2::new(-along.y, along.x) * (0.35 * HEAD);
    let spread = |there: bool| if there { side } else { Vec2::ZERO };
    let back = |there: bool| along * if there { HEAD } else { 0.01 };
    let (sa, sb) = (spread(at_a), spread(at_b));
    let (ha, hb) = (back(at_a), back(at_b));
    Some(Line::polyline([a + ha + sa, a, a + ha - sa, a, b, b - hb + sb, b, b - hb - sb]))
}
