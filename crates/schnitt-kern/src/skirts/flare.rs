//! More width at the hem: the skirt is cut up from the hem and its darts are closed, which opens the cuts; or
//! it is opened from waist to hem, to be gathered.

use kurbo::{Affine, Point, Vec2};

use super::waist::{Dart, run_up};
use super::{Half, Moves, SkirtError, arrives, first, last, leaves, right, through};
use crate::made::curve::{along, solved};
use crate::measure::length;
use crate::shape::{Line, backwards};

/// How far above the hip the cuts end when the darts leave cloth enough (cm).
const ABOVE: f64 = 3.0;

/// How far the cuts open.
#[derive(Clone, Debug, PartialEq)]
pub enum Opening {
    /// This much at the hem, each (cm).
    Cm(f64),
    /// As far as closing the darts makes them, from tips so far above the hip (cm).
    Closed(f64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Flared {
    pub half: Half,
    pub moves: Moves,
    /// How far each cut is open at the hem (cm).
    pub open: f64,
    /// What is left of the darts (cm).
    pub left: f64,
}

/// Where the cuts are, as shares of the width at the hip: two thirds or two fifths between them.
fn shares(cuts: usize) -> Vec<f64> {
    let n = 2.0 * cuts as f64 + 1.0;
    (0..cuts).map(|k| (2.0 * k as f64 + 1.0) / n).collect()
}

/// `half` with `cuts` cuts from the hem up, each opened by closing the darts that are moved onto them, and the
/// side seam swung out by half as much. The hip is `up` above the hem. What the darts can't give is opened
/// from higher up, at last from the waist itself. The waist stays as long as it is.
pub fn flared(half: &Half, cuts: usize, up: f64, opening: &Opening, side: bool) -> Result<Flared, SkirtError> {
    let lines: Vec<[Point; 2]> = shares(cuts).into_iter().map(|s| half.cut_at(s, up)).collect();
    let runs: Vec<Line> = lines.iter().map(|l| run_up(*l)).collect();
    let tops = runs.iter().map(|l| half.on_level(l)).collect::<Result<Vec<_>, _>>()?;
    let taken = half.taken();
    let above = if let Opening::Closed(above) = opening { *above } else { ABOVE };
    // How deep each dart is, at most.
    let most: Vec<f64> = tops.iter().zip(&lines).map(|(t, [hip, _])| (t.distance(*hip) - above).max(0.0)).collect();
    let all = |deep: &[f64]| -> Vec<Dart> {
        let one = |((top, [hip, hem]), deep): ((&Point, &[Point; 2]), &f64)| Dart {
            middle: *top,
            up: (*hip - *hem).normalize(),
            deep: *deep,
            width: 1.0,
            curved: false,
        };
        tops.iter().zip(&lines).zip(deep).map(one).collect()
    };
    let bare = taken < 0.02;
    if bare && matches!(opening, Opening::Closed(_)) {
        return Err(SkirtError::NoDart);
    }
    let mut deep = if bare { vec![0.0; cuts] } else { most.clone() };
    let mut angles = vec![0.0; cuts];
    let mut now = half.redarted(&all(&deep))?;
    if let Opening::Cm(open) = opening {
        let turn = |d: f64, k: usize| {
            let far = tops.get(k).zip(lines.get(k)).map_or(1.0, |(t, [_, hem])| t.distance(*hem) - d);
            2.0 * (0.5 * open / far).clamp(-1.0, 1.0).asin()
        };
        // Deep enough that the darts give just as much as is asked for.
        for _ in 0..40 {
            now = half.redarted(&all(&deep))?;
            for (k, d) in deep.iter_mut().enumerate() {
                let wide = now.legs.get(k).map_or(0.0, super::mouth);
                let need = |d: f64| 2.0 * (d * d + 0.25 * wide * wide).sqrt() * (0.5 * turn(d, k)).sin() - wide;
                let top = most.get(k).copied().unwrap_or(0.0);
                *d = if need(top) <= 0.0 || bare { if bare { 0.0 } else { top } } else { solved(0.0, top, need).unwrap_or(0.0) };
            }
        }
        now = if deep.iter().any(|d| *d < 1e-4) { half.redarted(&all(&vec![0.0; cuts])).unwrap_or(now) } else { half.redarted(&all(&deep))? };
        angles.iter_mut().enumerate().for_each(|(k, a)| *a = turn(deep.get(k).copied().unwrap_or(0.0), k));
    }
    // A dart is never closed further than shut.
    let shut = |[a, b]: &[Line; 2]| {
        let (u, v) = (first(a) - last(a), last(b) - first(b));
        u.cross(v).atan2(u.dot(v)).abs()
    };
    let pivots: Vec<Point> = all(&deep).iter().map(Dart::tip).collect();
    for ((a, l), d) in angles.iter_mut().zip(&now.legs).zip(&deep) {
        let whole = shut(l);
        if matches!(opening, Opening::Closed(_)) || (*d > 1e-4 && *a > whole - 2e-6) {
            *a = whole;
        }
    }
    let mut by = vec![Affine::IDENTITY];
    for (p, a) in pivots.iter().zip(&angles) {
        let before = by.last().copied().unwrap_or_default();
        by.push(before * Affine::rotate_about(-a, *p));
    }
    let open = pivots.iter().zip(&lines).zip(&angles).map(|((p, [_, hem]), a)| 2.0 * p.distance(*hem) * (0.5 * a).sin()).fold(0.0, f64::max);
    let left_of = |k: usize| by.get(k).copied().unwrap_or_default();
    let waist = now.waist.iter().enumerate().map(|(k, l)| l.turned(left_of(k))).collect();
    let legs = now.legs.iter().enumerate().map(|(k, [a, b])| [a.turned(left_of(k)), b.turned(left_of(k + 1))]).collect();
    let mut made = Half { waist, legs, side: half.side.turned(left_of(cuts)), hem: Line::default(), centre: half.centre.clone() }.settled();
    if side {
        made.side = super::swung(&made.side, up, 0.5 * open)?.0;
    }
    made.hem = evened(half, &made, &by, &lines);
    let left = made.taken();
    Ok(Flared { half: made, moves: Moves { lines: runs.iter().map(backwards).collect(), by }, open, left })
}

/// The hem of `made`, whose parts moved by `by`, without corners: through the middle of each part, and square
/// to the centre and the side seam.
fn evened(old: &Half, made: &Half, by: &[Affine], lines: &[[Point; 2]]) -> Line {
    let hem = backwards(&old.hem);
    let far = |p: Point| {
        let n = hem.nearest(p);
        n.map_or(0.0, |n| (0..n.seg).map(|k| crate::measure::segment_length(&hem, k)).sum::<f64>() + hem.into_segment(&n))
    };
    let mut ends: Vec<f64> = vec![0.0];
    ends.extend(lines.iter().map(|[_, p]| far(*p)));
    ends.push(length(&hem));
    let low = last(&made.side);
    let mut places = vec![(low, right(arrives(&made.side)))];
    let parts: Vec<_> = by.iter().zip(ends.windows(2)).skip(1).collect();
    for (by, w) in parts.into_iter().rev() {
        let (a, b) = (w.first().copied().unwrap_or(0.0), w.last().copied().unwrap_or(0.0));
        let (p, q) = (along(&hem, 0.5 * (a + b)), along(&hem, 0.5 * (a + b) + 0.01));
        let way = *by * p - *by * q;
        // A middle that is nearly at the corner has no room for a curve of its own.
        if (*by * p).distance(low) > 2.0 {
            places.push((*by * p, way));
        }
    }
    places.push((first(&old.centre), -right(arrives(&old.centre))));
    through(&places)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Opened {
    pub half: Half,
    pub moves: Moves,
}

/// `half` opened along `cuts` lines from waist to hem, by `top` and `low` (cm) at their ends, and its side
/// seam swung out by a quarter of what a cut opens at the hem. The darts are gathered along with the rest.
pub fn gathered(half: &Half, cuts: usize, up: f64, top: f64, low: f64) -> Result<Opened, SkirtError> {
    let flat = half.filled();
    let lines: Vec<[Point; 2]> = shares(cuts).into_iter().map(|s| half.cut_at(s, up)).collect();
    let runs: Vec<Line> = lines.iter().map(|l| run_up(*l)).collect();
    let tops = runs.iter().map(|l| flat.on_level(l)).collect::<Result<Vec<_>, _>>()?;
    let mut by = vec![Affine::IDENTITY];
    for (a, [_, hem]) in tops.iter().zip(&lines) {
        let before = by.last().copied().unwrap_or_default();
        let down = *hem - *a;
        let turn = 2.0 * (0.5 * (low - top) / down.hypot()).clamp(-1.0, 1.0).asin();
        // Both sides lie alike to the middle of the opening.
        let across = -(Affine::rotate(-0.5 * turn) * right(down.normalize()).to_point()).to_vec2();
        by.push(before * Affine::translate(across * top) * Affine::rotate_about(-turn, *a));
    }
    let end = by.last().copied().unwrap_or_default();
    let mut made = Half { side: half.side.turned(end), ..flat.clone() };
    if low > 0.0 {
        made.side = super::swung(&made.side, up, 0.25 * low)?.0;
    }
    made.hem = evened(half, &made, &by, &lines);
    // The waist the same way: through the middle of each part.
    let level = flat.level();
    let mut at = vec![0.0];
    let far = |p: Point| {
        level.nearest(p).map_or(0.0, |n| (0..n.seg).map(|k| crate::measure::segment_length(&level, k)).sum::<f64>() + level.into_segment(&n))
    };
    at.extend(tops.iter().map(|p| far(*p)));
    at.push(length(&level));
    let mut places: Vec<(Point, Vec2)> = vec![(first(&level), leaves(&level))];
    for (by, w) in by.iter().zip(at.windows(2)).skip(1) {
        let (a, b) = (w.first().copied().unwrap_or(0.0), w.last().copied().unwrap_or(0.0));
        let p = along(&level, 0.5 * (a + b));
        places.push((*by * p, *by * along(&level, 0.5 * (a + b) + 0.01) - *by * p));
    }
    places.push((end * last(&level), end * (last(&level) + arrives(&level)) - end * last(&level)));
    made.waist = vec![through(&places)];
    Ok(Opened { half: made, moves: Moves { lines: runs.iter().map(backwards).collect(), by } })
}
