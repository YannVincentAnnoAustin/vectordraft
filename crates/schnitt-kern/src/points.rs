//! Points on a line: those that divide it, as corners do, and those that only shape its curve.

use std::fmt;

use kurbo::{CubicBez, ParamCurve, ParamCurveArclen, ParamCurveNearest, Point, Vec2};

use crate::measure::{bends, directions, is_corner, length, segment_length};
use crate::shape::{Line, Place, SAME};
use crate::split::{hull, meet};

/// How exactly a curve's length is worked out (cm).
const ACCURACY: f64 = 1e-7;

/// Why a point cannot be put on a line or changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointError {
    /// The line has a corner there: it cannot run through.
    Sharp,
    /// The line ends there.
    End,
    /// The measure is longer than the line goes on.
    TooFar,
    /// There is no such point on the line.
    Nowhere,
}

impl fmt::Display for PointError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Sharp => "The line has a corner here: it stays a corner point",
            Self::End => "The line ends here: its ends stay corner points",
            Self::TooFar => "The line is shorter than this measure",
            Self::Nowhere => "There is no point here",
        })
    }
}

/// The two corners a place on a line lies between, with how far it is from either along the line (cm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Between {
    /// The points before and after, in the line's own order.
    pub corners: [usize; 2],
    pub far: [f64; 2],
}

impl Between {
    /// Which of the two corners is nearer.
    pub fn nearer(&self) -> usize {
        usize::from(self.far[1] < self.far[0])
    }
}

/// Between which corners of `line` the place `at` is. A closed line without any starts at its first point.
pub fn between(line: &Line, at: &Place) -> Option<Between> {
    let (n, count) = (line.nodes.len(), line.segments());
    if at.seg >= count {
        return None;
    }
    let stops = |i: usize| is_corner(line, i) || (i == 0 && line.closed && !(0..n).any(|k| is_corner(line, k)));
    let into = line.into_segment(at);
    let mut far = [into, segment_length(line, at.seg) - into];
    let mut first = at.seg;
    while !stops(first) {
        first = (first + n - 1) % n;
        far[0] += segment_length(line, first);
    }
    let mut last = (at.seg + 1) % n;
    while !stops(last) {
        far[1] += segment_length(line, last);
        last = (last + 1) % n;
    }
    Some(Between { corners: [first, last], far })
}

/// The place that is `cm` along `line` from point `corner`, forwards or backwards, before the next corner.
pub fn place_from(line: &Line, corner: usize, forwards: bool, cm: f64) -> Result<Place, PointError> {
    let (n, count) = (line.nodes.len(), line.segments());
    let mut left = if cm >= 0.0 { cm } else { return Err(PointError::Nowhere) };
    let mut i = corner;
    for _ in 0..count {
        let seg = if forwards { i } else { (i + n - 1) % n };
        if seg >= count || !(forwards || line.closed || i > 0) {
            break;
        }
        let long = segment_length(line, seg);
        if left <= long + SAME {
            return place_in(line, seg, if forwards { left } else { long - left }.clamp(0.0, long)).ok_or(PointError::Nowhere);
        }
        left -= long;
        i = if forwards { (i + 1) % n } else { seg };
        if is_corner(line, i) {
            break;
        }
    }
    Err(PointError::TooFar)
}

/// A place this near to a line lies on it (cm): points set by eye are no finer.
pub const ON_LINE: f64 = 0.1;
/// Lines that meet at a smaller angle than this run along each other there (radians).
const ALONG: f64 = 0.03;

/// How to get from one place on a line to another, along it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Way {
    pub from: Place,
    pub forwards: bool,
    /// How far it is (cm).
    pub long: f64,
}

/// The place of `line` that `p` stands for, when it lies on it or no farther than [`ON_LINE`] beside it.
pub fn on_line(line: &Line, p: Point) -> Option<Place> {
    line.nearest(p).filter(|at| at.distance <= ON_LINE)
}

/// The shorter way along `line` from `from` to `to`, past any corners. None when either is not on it.
pub fn way(line: &Line, from: Point, to: Point) -> Option<Way> {
    // The line can come by more than once, as at the tip of a dart.
    let places = |p: Point| {
        let at = on_line(line, p)?;
        let again = line.nodes.iter().enumerate().filter(|(i, n)| *i < line.segments() && n.p.distance(at.p) < 10.0 * SAME);
        Some(std::iter::once(at).chain(again.map(|(seg, n)| Place { seg, t: 0.0, p: n.p, distance: at.distance })).collect::<Vec<_>>())
    };
    let (starts, ends) = (places(from)?, places(to)?);
    let whole = length(line);
    let far = |at: &Place| (0..at.seg).map(|i| segment_length(line, i)).sum::<f64>() + line.into_segment(at);
    let mut best: Option<Way> = None;
    for from in starts {
        for to in &ends {
            let ahead = far(to) - far(&from);
            let (forwards, long) = match ahead {
                d if !line.closed => (d >= 0.0, d.abs()),
                d if d.rem_euclid(whole) <= 0.5 * whole => (true, d.rem_euclid(whole)),
                d => (false, whole - d.rem_euclid(whole)),
            };
            if best.is_none_or(|b| long < b.long - SAME) {
                best = Some(Way { from, forwards, long });
            }
        }
    }
    best
}

/// The place that is `cm` along `line` from `from`, past any corners, and the stretch of the line up to it.
pub fn along(line: &Line, from: &Place, forwards: bool, cm: f64) -> Result<(Place, Vec<CubicBez>), PointError> {
    let (n, count) = (line.nodes.len(), line.segments());
    if cm.is_nan() || cm < 0.0 || from.seg >= count {
        return Err(PointError::Nowhere);
    }
    if line.closed && cm > length(line) + SAME {
        return Err(PointError::TooFar);
    }
    let mut stretch = vec![];
    let (mut seg, mut begin, mut left) = (from.seg, line.into_segment(from), cm);
    // Around a closed line and into the segment it started in once more.
    for _ in 0..=count {
        let long = segment_length(line, seg);
        let room = if forwards { long - begin } else { begin };
        if left <= room + SAME {
            let end = if forwards { begin + left } else { begin - left }.clamp(0.0, long);
            let at = place_in(line, seg, end).ok_or(PointError::Nowhere)?;
            stretch.extend(part(line, seg, begin, end));
            return Ok((at, stretch));
        }
        stretch.extend(part(line, seg, begin, if forwards { long } else { 0.0 }));
        left -= room;
        if !line.closed && (if forwards { seg + 1 == count } else { seg == 0 }) {
            break;
        }
        seg = if forwards { (seg + 1) % n } else { (seg + n - 1) % n };
        begin = if forwards { 0.0 } else { segment_length(line, seg) };
    }
    Err(PointError::TooFar)
}

/// The place `cm` into segment `seg` of `line`.
fn place_in(line: &Line, seg: usize, cm: f64) -> Option<Place> {
    let s = line.segment(seg)?;
    let long = segment_length(line, seg);
    let straight = s.p1 == s.p0 && s.p2 == s.p3;
    let t = match cm {
        c if c <= 0.0 => 0.0,
        c if c >= long => 1.0,
        c if straight => c / long,
        c => s.inv_arclen(c, ACCURACY),
    };
    let p = if straight { s.p0.lerp(s.p3, t) } else { s.eval(t) };
    Some(Place { seg, t, p, distance: 0.0 })
}

/// Segment `seg` from `a` to `b` (cm into it), either way round.
fn part(line: &Line, seg: usize, a: f64, b: f64) -> Option<CubicBez> {
    let s = line.segment(seg)?;
    let (from, to) = (place_in(line, seg, a.min(b))?.t, place_in(line, seg, a.max(b))?.t);
    let part = if s.p1 == s.p0 && s.p2 == s.p3 {
        let (p, q) = (s.p0.lerp(s.p3, from), s.p0.lerp(s.p3, to));
        CubicBez::new(p, p, q, q)
    } else {
        s.subsegment(from..to)
    };
    (to > from).then_some(if a <= b { part } else { CubicBez::new(part.p3, part.p2, part.p1, part.p0) })
}

/// Where `line` and `other` cross within `reach` (cm) of `p`. Where they run along each other they don't cross.
pub fn crossings_near(line: &Line, other: &Line, p: Point, reach: f64) -> Vec<Point> {
    let near = |l: &Line| {
        let all: Vec<CubicBez> = l.iter_segments().filter(|s| hull(s).inflate(reach, reach).contains(p)).collect();
        all
    };
    let (a, b) = (near(line), near(other));
    let mut out = vec![];
    for s in &a {
        for t in &b {
            let direction = |c: &CubicBez, q: Point| {
                let u = c.nearest(q, 1e-9).t;
                (c.eval((u + 0.01).min(1.0)) - c.eval((u - 0.01).max(0.0))).normalize()
            };
            out.extend(meet(*s, *t).into_iter().filter(|q| q.distance(p) <= reach && direction(s, *q).cross(direction(t, *q)).abs() > ALONG));
        }
    }
    out
}

/// `line` with a point at `at` that divides it, and which one that is. The line keeps its shape. A point
/// that is there already divides it then.
pub fn divided(line: &Line, at: &Place) -> Result<(Line, usize), PointError> {
    let mut out = line.clone();
    let i = out.insert(at.seg, at.t).ok_or(PointError::Nowhere)?;
    let bent = bends(&out, i);
    out.nodes.get_mut(i).ok_or(PointError::Nowhere)?.divides = !bent;
    Ok((out, i))
}

/// `line` with point `i` changed from one that divides it into one that only shapes the curve, or back.
/// The line keeps its shape.
pub fn toggled(line: &Line, i: usize) -> Result<Line, PointError> {
    let node = line.nodes.get(i).ok_or(PointError::Nowhere)?;
    if !line.closed && (i == 0 || i + 1 == line.nodes.len()) {
        return Err(PointError::End);
    }
    if bends(line, i) {
        return Err(PointError::Sharp);
    }
    let divides = !node.divides;
    let mut out = line.clone();
    if !divides {
        with_handles(&mut out, i);
    }
    if let Some(n) = out.nodes.get_mut(i) {
        (n.divides, n.smooth) = (divides, true);
    }
    Ok(out)
}

/// Give point `i` the handles it lacks, on the straight segments beside it, so that the line keeps running
/// smoothly through it when it or a point beside it moves.
fn with_handles(line: &mut Line, i: usize) {
    let n = line.nodes.len();
    let (before, after) = ((i + n - 1) % n, (i + 1) % n);
    let at = |k: usize| line.nodes.get(k).map(|n| n.p);
    let (Some(a), Some(b)) = (at(before), at(after)) else { return };
    let (arrive, leave) = directions(line, i);
    let Some(node) = line.nodes.get_mut(i) else { return };
    let third = |to: Point| to.distance(node.p) / 3.0;
    let (back, out) = (third(a), third(b));
    if node.h_in == node.p {
        node.h_in = node.p - arrive.unwrap_or(Vec2::ZERO) * back;
    }
    if node.h_out == node.p {
        node.h_out = node.p + leave.unwrap_or(Vec2::ZERO) * out;
    }
}

/// Does point `i` only shape the curve?
pub fn shapes(line: &Line, i: usize) -> bool {
    i < line.nodes.len() && !is_corner(line, i)
}

/// `line` with point `i`, which only shapes the curve, moved to `to` with its handles.
pub fn moved(line: &Line, i: usize, to: Point) -> Result<Line, PointError> {
    if !shapes(line, i) {
        return Err(if i < line.nodes.len() { PointError::Sharp } else { PointError::Nowhere });
    }
    let mut out = line.clone();
    with_handles(&mut out, i);
    if let Some(n) = out.nodes.get_mut(i) {
        let by = to - n.p;
        (n.p, n.h_in, n.h_out, n.smooth) = (to, n.h_in + by, n.h_out + by, true);
    }
    Ok(out)
}

/// `line` with a handle of point `i` moved to `to`: the one before it, or with `out` the one after it.
/// Where the line runs through the point without a corner, the other handle turns along and keeps its length.
pub fn bent(line: &Line, i: usize, out: bool, to: Point) -> Result<Line, PointError> {
    let through = !bends(line, i);
    let mut made = line.clone();
    let n = made.nodes.get_mut(i).ok_or(PointError::Nowhere)?;
    let (moved, other) = if out { (&mut n.h_out, &mut n.h_in) } else { (&mut n.h_in, &mut n.h_out) };
    *moved = to;
    let away = to - n.p;
    let long = other.distance(n.p);
    if through && away.hypot() > SAME && long > SAME {
        *other = n.p - away.normalize() * long;
    }
    Ok(made)
}
