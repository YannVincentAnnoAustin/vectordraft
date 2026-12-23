//! Measuring a cutting line against the seam line. This knows nothing of how the line was made.

use kurbo::{CubicBez, Line as Straight, ParamCurve, ParamCurveArclen, ParamCurveDeriv, ParamCurveNearest, PathSeg, Point, Shape, Vec2};

use super::{Width, darts};
use crate::measure::seams;
use crate::shape::Line;

/// A width that is off by more than this is reported (cm).
pub const CLOSE: f64 = 0.005;
/// About how far apart the places are that are measured (cm), and how many there are on a curve
/// at least.
const SPACING: f64 = 0.25;
const LEAST: usize = 12;
/// Nothing is measured nearer to a corner than this many times the larger width there, neither on
/// the seam line nor where the allowance should end: that is where the corner's own shape is, as
/// long as the plan keeps to the usual limit.
const CORNER: f64 = super::Plan::LIMIT;
/// How far out the cutting line is looked for (cm).
const FAR: f64 = 200.0;
/// Beside a curve that is too tight there is no room either: as far as this part of the width.
const BESIDE: f64 = 0.5;

/// A place where the cutting line is not as far from the seam line as it should be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Deviation {
    /// The seam, as counted by `measure::seams`.
    pub seam: usize,
    /// The place on the seam line, and its distance along the seam from its start (cm).
    pub at: Point,
    pub along: f64,
    pub wanted: f64,
    /// The distance to the cutting line square to the seam; infinite when it is never met.
    pub found: f64,
    /// The wanted width does not fit here: its end would lie on the piece or in another part of
    /// the allowance, or the seam is hollow and tighter than its width here or right beside. The
    /// allowance is then wider, and only next to a corner in such a curve may it be narrower.
    pub no_room: bool,
}

/// One segment of the outline with its seam's width at both ends.
struct Stretch {
    c: CubicBez,
    seam: usize,
    gone: f64,
    length: f64,
    from: f64,
    slope: f64,
}

impl Stretch {
    fn width(&self, along: f64) -> f64 {
        self.from + self.slope * along
    }

    fn along(&self, t: f64) -> f64 {
        self.gone + self.c.subsegment(0.0..t).arclen(1e-8)
    }

    /// The places that are measured.
    fn places(&self) -> impl Iterator<Item = f64> {
        let count = ((self.length / SPACING).ceil() as usize).clamp(LEAST, 400);
        (0..count).map(move |k| (k as f64 + 0.5) / count as f64)
    }

    fn outwards(&self, t: f64, sense: f64) -> Vec2 {
        let v = self.c.deriv().eval(t).to_vec2();
        sense * Vec2::new(v.y, -v.x) / v.hypot()
    }

    /// Is the seam hollow here, with a radius smaller than its width?
    fn is_tight(&self, t: f64, sense: f64) -> bool {
        let d = self.c.deriv();
        let (v, a) = (d.eval(t).to_vec2(), d.deriv().eval(t).to_vec2());
        let turn = sense * v.cross(a);
        turn < 0.0 && v.hypot().powi(3) < -turn * self.width(self.along(t))
    }
}

/// Measure the distance from the seam line `outline` to `cut_line` at many places of every seam,
/// away from the corners and not on the legs of darts without allowance. Only the places that are
/// off are returned.
pub fn check(outline: &Line, widths: &[Width], cut_line: &Line) -> Vec<Deviation> {
    let all = seams(outline);
    let stretches = stretches(outline, widths);
    let width = |i: usize| widths.get(i % all.len().max(1)).copied().unwrap_or_default();
    let skipped: Vec<usize> = darts(outline)
        .iter()
        .map(|d| [d.corner, (d.corner + 1) % all.len()])
        .filter(|legs| legs.iter().all(|i| width(*i) == Width::default()))
        .flatten()
        .collect();
    let corners: Vec<(Point, f64)> = all.iter().enumerate().map(|(i, s)| (s.end, CORNER * width(i).end.max(width(i + 1).start))).collect();
    let sense = outline.signed_area().signum();
    let measured_ones = stretches.iter().filter(|s| !skipped.contains(&s.seam));
    let places: Vec<(&Stretch, f64)> = measured_ones.flat_map(|s| s.places().map(move |t| (s, t))).collect();
    let tight: Vec<Point> = places.iter().filter(|(s, t)| s.is_tight(*t, sense)).map(|(s, t)| s.c.eval(*t)).collect();
    let mut out = vec![];
    for (s, t) in places {
        let p = s.c.eval(t);
        if corners.iter().any(|(c, r)| p.distance(*c) < *r) {
            continue;
        }
        let Some(mut d) = measured(s, t, outline, cut_line, &corners) else { continue };
        let end = p + d.wanted * s.outwards(t, sense);
        d.no_room = tight.iter().any(|q| q.distance(p) < BESIDE * d.wanted) || covered(end, outline, &stretches);
        out.push(d);
    }
    out
}

fn stretches(outline: &Line, widths: &[Width]) -> Vec<Stretch> {
    let n = outline.nodes.len();
    let mut out = vec![];
    for (i, seam) in seams(outline).iter().enumerate() {
        let w = widths.get(i).copied().unwrap_or_default();
        let count = if seam.to > seam.from { seam.to - seam.from } else { seam.to + n - seam.from };
        let slope = if seam.length > 0.0 { (w.end - w.start) / seam.length } else { 0.0 };
        let mut gone = 0.0;
        for k in 0..count {
            let Some(c) = outline.segment((seam.from + k) % n) else { continue };
            let length = c.arclen(1e-8);
            out.push(Stretch { c, seam: i, gone, length, from: w.start, slope });
            gone += length;
        }
    }
    out
}

fn measured(s: &Stretch, t: f64, outline: &Line, cut: &Line, corners: &[(Point, f64)]) -> Option<Deviation> {
    let sense = outline.signed_area().signum();
    let one = |t: f64| {
        let (at, along) = (s.c.eval(t), s.along(t));
        let out = s.outwards(t, sense);
        (Deviation { seam: s.seam, at, along, wanted: s.width(along), found: distance_along(at, out, cut), no_room: false }, out)
    };
    let off = |d: &Deviation| (d.found - d.wanted).abs() > CLOSE;
    // A ray that slips through between two segments of the cutting line is sent again beside it.
    let (d, out) = Some(one(t)).filter(|m| !off(&m.0)).unwrap_or_else(|| one(t + 1e-4));
    let end = d.at + d.wanted * out;
    (off(&d) && corners.iter().all(|(c, r)| end.distance(*c) >= *r)).then_some(d)
}

/// The distance from `p` to the first crossing with the cutting line, going along `out`.
fn distance_along(p: Point, out: Vec2, cut: &Line) -> f64 {
    // From a hair inside, for a cutting line that lies on the seam line itself.
    let back = 1e-6;
    let ray = Straight::new(p - back * out, p + FAR * out);
    let mut best = f64::INFINITY;
    for c in cut.iter_segments() {
        let seg = if c.p1 == c.p0 && c.p2 == c.p3 { PathSeg::Line(Straight::new(c.p0, c.p3)) } else { PathSeg::Cubic(c) };
        for hit in seg.intersect_line(ray) {
            best = best.min(hit.line_t * (FAR + back) - back);
        }
    }
    best
}

/// Does `q` lie on the piece, or nearer to some seam than that seam's width?
fn covered(q: Point, outline: &Line, all: &[Stretch]) -> bool {
    if outline.to_path().winding(q) != 0 {
        return true;
    }
    all.iter().any(|s| {
        let near = s.c.nearest(q, 1e-7);
        near.distance_sq.sqrt() < s.width(s.along(near.t)) * (1.0 - 1e-6) - 1e-4
    })
}
