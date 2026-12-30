//! What an outline needs before a table can move it: points at the heights the table names, where a curve runs
//! through them, and a rounded lower corner told as one.

use kurbo::{Affine, ParamCurve, ParamCurveDeriv, Point};

use super::super::anatomy::{Anatomy, Hand, at, cross};
use super::super::find::{Around, heights};
use super::super::plan::under;
use super::super::{Class, GradeError, Model, Part};
use super::chain::waist;
use super::shoulder::NOTCH;
use crate::shape::{Line, bend};

/// A point nearer than this to one that is needed takes its place (cm).
const NEAR: f64 = 2.0;
/// A straighter segment has no need of points (cm).
const STRAIGHT: f64 = 0.05;

/// Pieces with those points, which lie on the outlines as they were.
#[derive(Clone, Debug, Default)]
pub struct Levelled {
    pub parts: Vec<Part>,
    /// For each segment of each outline the one it was.
    pub segments: Vec<Vec<usize>>,
    /// The points where a rounded corner was divided.
    pub rounded: Vec<Vec<usize>>,
}

impl Levelled {
    /// Put a point on the outline of piece `i` where it is nearest to `p`; its number when it is a new one.
    fn add(&mut self, i: usize, p: Point) -> Option<usize> {
        let line = &mut self.parts.get_mut(i)?.piece.outline;
        let place = line.nearest(p)?;
        let before = line.nodes.len();
        let k = line.insert(place.seg, place.t)?;
        if line.nodes.len() == before {
            return Some(k);
        }
        let own = self.segments.get_mut(i)?;
        let from = own.get(place.seg).copied()?;
        own.insert(place.seg, from);
        self.rounded.get_mut(i)?.iter_mut().filter(|r| **r >= k).for_each(|r| *r += 1);
        Some(k)
    }
}

/// The model of one half of a garment, for a table.
pub fn half(parts: &[Part]) -> Result<Model, GradeError> {
    Model::by(parts, false, true)
}

/// `parts` with the points that a table needs. The waist is `waist_at` below the underarm; 0 to find it.
pub fn with_levels(parts: &[Part], waist_at: f64) -> Result<Levelled, GradeError> {
    let mut out = Levelled {
        parts: parts.to_vec(),
        segments: parts.iter().map(|p| (0..p.piece.outline.segments()).collect()).collect(),
        rounded: vec![vec![]; parts.len()],
    };
    let first = half(&out.parts);
    let laid: Vec<(Line, Affine)> = parts.iter().map(upright).collect();
    let front = laid.iter().zip(parts).filter(|(_, p)| p.class == Some(Class::Body)).map(|((l, _), _)| height(l)).fold(0.0, f64::max);
    for (i, ((line, back), p)) in laid.iter().zip(parts).enumerate() {
        // A facing of the front has its rounded corner; the ends of a stand are none.
        if Anatomy::of(line).whole() || p.class == Some(Class::Follows) && height(line) < 0.5 * front {
            continue;
        }
        for q in round_corners(line) {
            if let Some(k) = out.add(i, *back * q) {
                out.rounded.get_mut(i).into_iter().for_each(|r| r.push(k));
                out.parts.get_mut(i).and_then(|p| p.piece.outline.nodes.get_mut(k)).into_iter().for_each(|n| n.divides = true);
            }
        }
    }
    let model = if out.rounded.iter().all(Vec::is_empty) { first? } else { half(&out.parts)? };
    let Some(tube) = model.plan.tubes.iter().take(model.plan.around).find(|t| t.shape == Around::Bodice) else {
        return Err(GradeError::NoSides);
    };
    let lines = &model.base.lines;
    let (off, level) = (heights(&tube.hangs, lines), under(lines, tube));
    let below = |i: usize| off.get(i).copied().unwrap_or(0.0);
    let top = tube.pieces.iter().filter_map(|i| Some(lines.get(*i)?.nodes.iter().map(|n| n.p.y).fold(f64::MAX, f64::min) + below(*i)));
    let depth = level - top.fold(f64::MAX, f64::min);
    let waist = waist(&model.plan, lines, tube, waist_at);
    for i in &tube.pieces {
        let (Some(line), Some(part), Some((by, _))) = (lines.get(*i), model.plan.parts.get(*i), model.laid.get(*i)) else { continue };
        let sides = Hand::BOTH.map(|h| (part.segs(part.side(h)), waist));
        for (segs, y) in sides.into_iter().chain([(part.segs(&part.top), level - NOTCH * depth)]) {
            let hits = segs.iter().filter_map(|s| cross(line, &[*s], y - below(*i)).filter(|c| !c.end));
            for c in hits {
                let Some(s) = line.segment(c.seg).filter(|s| bend(s) > STRAIGHT) else { continue };
                let p = s.eval(c.t);
                if p.distance(s.p0).min(p.distance(s.p3)) > NEAR {
                    out.add(*i, by.inverse() * p);
                }
            }
        }
    }
    Ok(out)
}

/// The outline as the model lays it, upright and turning from x to y, and the way back.
fn upright(p: &Part) -> (Line, Affine) {
    let up = p.up.filter(|v| v.hypot() > 1e-6 && v.is_finite()).unwrap_or(kurbo::Vec2::new(0.0, -1.0));
    let by = Affine::rotate(-std::f64::consts::FRAC_PI_2 - up.atan2());
    let line = p.piece.outline.turned(by);
    (if line.signed_area() < 0.0 { crate::shape::backwards(&line) } else { line }, by.inverse())
}

fn height(line: &Line) -> f64 {
    let y = || line.nodes.iter().map(|n| n.p.y);
    y().fold(f64::MIN, f64::max) - y().fold(f64::MAX, f64::min)
}

/// Where a curve in the lower part of `line` turns from down to across: the middle of a rounded corner.
fn round_corners(line: &Line) -> Vec<Point> {
    let y = || (0..line.nodes.len()).map(|k| at(line, k).y);
    let (high, low) = (y().fold(f64::MAX, f64::min), y().fold(f64::MIN, f64::max));
    let mut out: Vec<Point> = vec![];
    for s in line.iter_segments().filter(|s| bend(s) > STRAIGHT) {
        let steep = |t: f64| {
            let v = s.deriv().eval(t);
            v.y.abs() - v.x.abs()
        };
        const PLACES: u32 = 24;
        let t = |k: u32| f64::from(k) / f64::from(PLACES);
        for k in 0..PLACES {
            let (mut a, mut b) = (t(k), t(k + 1));
            if steep(a) * steep(b) >= 0.0 {
                continue;
            }
            for _ in 0..40 {
                let m = 0.5 * (a + b);
                if steep(a) * steep(m) <= 0.0 { b = m } else { a = m }
            }
            let p = s.eval(0.5 * (a + b));
            if p.y > low - 0.35 * (low - high) && out.iter().all(|q| q.distance(p) > NEAR) {
                out.push(p);
            }
        }
    }
    out
}
