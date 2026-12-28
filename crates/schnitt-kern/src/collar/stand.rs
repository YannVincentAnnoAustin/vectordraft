//! Collars that stand: leaning to the neck, straight up, or away from it.

use kurbo::{Point, Vec2};

use super::curve::{along, ends, joined, last, line, long, parallel, ring, round, rounded, solve, straight};
use super::neck::{Necks, necks};
use super::{CollarError, Field as F, Half, Kind, Made, Mark, Part, Settings, What};
use crate::shape::{Line, backwards};

/// How much of the back neck the seam runs straight for.
const LEVEL_BACK: f64 = 0.9;
/// How far a chalice's seam runs straight at both ends (cm).
const LEVEL_ENDS: f64 = 2.0;
/// The way to the front.
pub(super) const FRONT: Vec2 = Vec2::new(-1.0, 0.0);

/// The seam from the centre back to the centre front, `neck` long: level behind, and raised in front.
pub(super) fn raised(neck: &Necks, raise: f64) -> Result<Line, CollarError> {
    let whole = neck.front + neck.back;
    let level = LEVEL_BACK * neck.back;
    let of = |w: f64| {
        let a = Point::new(-level, 0.0);
        line([straight(Point::ZERO, a), round(a, Point::new(-0.5 * (level + w), 0.0), Point::new(-w, -raise))])
    };
    let w = solve((level + 0.1, whole + 0.1), |w| long(&of(w)) - whole).ok_or(CollarError::NoLength)?;
    Ok(of(w))
}

/// The seam that comes down from the centre back, raised there, to the front.
fn falling(whole: f64, raise: f64) -> Result<Line, CollarError> {
    let of = |w: f64| {
        let (a, x, f) = (Point::new(-LEVEL_ENDS, -raise), Point::new(-0.5 * (LEVEL_ENDS + w), -raise), Point::new(-w, 0.0));
        let b = f + LEVEL_ENDS * (x - f).normalize();
        line([straight(Point::new(0.0, -raise), a), round(a, x, b), straight(b, f)])
    };
    let w = solve((3.0 * LEVEL_ENDS, whole + 0.1), |w| long(&of(w)) - whole).ok_or(CollarError::NoLength)?;
    Ok(of(w))
}

/// `sewn` run on straight at its front end.
pub(super) fn run_on(sewn: &Line, by: f64) -> Result<Line, CollarError> {
    let ((_, on), end) = ends(sewn).zip(last(sewn)).ok_or(CollarError::NoRoom)?;
    Ok(if by > 0.0 { joined(&[sewn, &line([straight(end, end + by * on)])]) } else { sewn.clone() })
}

/// A strip `height` high over the seam `sewn`, which goes on by `overlap`. Its front corner is rounded.
pub(super) fn strip(what: What, sewn: &Line, neck: &Necks, (height, overlap, reach): (f64, f64, f64)) -> Result<Part, CollarError> {
    let whole = run_on(sewn, overlap)?;
    let top = parallel(&backwards(&whole), height).ok_or(CollarError::NoRoom)?;
    let (Some(corner), Some(up)) = (top.nodes.first(), last(&top)) else { return Err(CollarError::NoRoom) };
    let outline = rounded(ring(&[&whole, &top]), corner.p, reach)?;
    let back = whole.nodes.first().map_or(Point::ZERO, |n| n.p);
    let mut part = Part::new(what, outline, whole).centred(back, up);
    marks(&mut part, neck)?;
    Ok(part)
}

/// Mark on the seam of `part` where shoulder and centre front meet it.
pub(super) fn marks(part: &mut Part, neck: &Necks) -> Result<(), CollarError> {
    for (mark, far) in [(Mark::Shoulder, neck.back), (Mark::CentreFront, neck.back + neck.front)] {
        part.notches.push((mark, along(&part.sewn, far).ok_or(CollarError::NoRoom)?));
    }
    Ok(())
}

pub(super) fn stand(front: Half<'_>, back: Half<'_>, set: &Settings) -> Result<Made, CollarError> {
    let neck = necks(front, back, set)?;
    let sewn = if set.kind == Kind::Chalice { falling(neck.front + neck.back, set.get(F::Raise))? } else { raised(&neck, set.get(F::FrontRaise))? };
    let part = strip(What::Collar, &sewn, &neck, (set.get(F::Height), set.get(F::Overlap), set.get(F::Round)))?;
    let [front, back] = neck.changed;
    Ok(Made { parts: vec![part], front, back, necks: [neck.front, neck.back] })
}
