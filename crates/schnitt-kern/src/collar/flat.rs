//! Collars that fall over, drawn from the lengths of the necks alone: one to wear closed or open, a round
//! one that lies flat, and one that closes at the shoulder.

use kurbo::{Point, Vec2};

use super::curve::{along, ends, first, last, left, line, long, ring, round, rounded, solve, straight, through};
use super::neck::{Necks, necks};
use super::shirt::{corner_of, edges, swayed};
use super::stand::{FRONT, marks};
use super::{CollarError, Field as F, Half, Kind, Made, Mark, Part, Settings, What};
use crate::shape::{Line, backwards};

/// How much of the roll line runs on level from the centre back.
const ROLL: f64 = 0.45;

/// The seam from its high end at `high`, where it runs level, to the front: a bow that is `bow` off the
/// straight line halfway, and comes down to the ground line `length` later. Mirrored, it goes the other way.
fn bowed(length: f64, high: f64, bow: f64) -> Result<Line, CollarError> {
    let top = Point::new(0.0, -high);
    let of = |w: f64| {
        let end = Point::new(-w, 0.0);
        let up = left((top - end).normalize());
        backwards(&line([through(end, end.midpoint(top) + bow * up, top, (-FRONT, 1.0 / 3.0))]))
    };
    let w = solve((0.5, length + 0.1), |w| long(&of(w)) - length).ok_or(CollarError::NoLength)?;
    Ok(of(w))
}

pub(super) fn flat(front: Half<'_>, back: Half<'_>, set: &Settings) -> Result<Made, CollarError> {
    let neck = necks(front, back, set)?;
    let parts = if set.kind == Kind::OneSided { one_sided(&neck, set)? } else { half(&neck, set)? };
    let [front, back] = neck.changed;
    Ok(Made { parts, front, back, necks: [neck.front, neck.back] })
}

fn half(neck: &Necks, set: &Settings) -> Result<Vec<Part>, CollarError> {
    let (whole, raise, stand) = (neck.front + neck.back, set.get(F::Raise), set.get(F::Stand));
    let sewn = if set.kind == Kind::Round { bowed(whole, raise, set.get(F::Bow))? } else { swayed(whole, raise, set.get(F::FrontRaise))? };
    let (Some((_, on)), Some(from), Some(back)) = (ends(&sewn), last(&sewn), first(&sewn)) else { return Err(CollarError::NoRoom) };
    // A flat one is square to its seam in front, the others to the ground line.
    let on = if set.kind == Kind::Round { on } else { FRONT };
    let fold = back - Vec2::new(0.0, stand);
    let roll = (stand > 0.0).then(|| line([round(from, Point::new(ROLL * from.x, fold.y), fold)]));
    let of = |(what, more): (What, f64)| {
        let top = fold - Vec2::new(0.0, set.get(F::Fall) + more);
        let edges = edges(set, from, on, top, more)?;
        let outline = rounded(ring(&[&sewn, &edges[0], &edges[1]]), corner_of(&edges), set.get(F::Round))?;
        let mut part = Part::new(what, outline, sewn.clone()).centred(back, top);
        part.roll.clone_from(&roll);
        marks(&mut part, neck)?;
        Ok(part)
    };
    set.layers().into_iter().map(of).collect()
}

/// The whole collar: the front's neck to the left of the closed shoulder, the back's to the right.
fn one_sided(neck: &Necks, set: &Settings) -> Result<Vec<Part>, CollarError> {
    let (raise, high) = (set.get(F::Raise), set.get(F::Height));
    let front = bowed(2.0 * neck.front, raise, set.get(F::Bow))?;
    let mirror = kurbo::Affine::new([-1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    let behind = backwards(&bowed(2.0 * neck.back, raise, set.get(F::BackBow))?.turned(mirror));
    let sewn = super::curve::joined(&[&behind, &front]);
    let (Some(right), Some(at_left)) = (first(&sewn), last(&sewn)) else { return Err(CollarError::NoRoom) };
    let of = |(what, more): (What, f64)| {
        let (edge, point) = (set.get(F::Front) + more, set.get(F::Point));
        let up = (edge * edge - point * point).max(0.0).sqrt();
        let top = Point::new(0.0, -raise - high - more);
        let (a, b) = (at_left + Vec2::new(-point, -up), right + Vec2::new(point, -up));
        let upper = line([round(a, Point::new(0.5 * a.x, top.y), top), round(top, Point::new(0.5 * b.x, top.y), b)]);
        let outline = ring(&[&sewn, &line([straight(at_left, a)]), &upper, &line([straight(b, right)])]);
        let mut part = Part::new(what, outline, sewn.clone());
        if up < 0.5 {
            return Err(CollarError::NoRoom);
        }
        for (mark, far) in [(Mark::CentreBack, neck.back), (Mark::Shoulder, 2.0 * neck.back), (Mark::CentreFront, 2.0 * neck.back + neck.front)] {
            part.notches.push((mark, along(&sewn, far).ok_or(CollarError::NoRoom)?));
        }
        Ok(part)
    };
    set.layers().into_iter().map(of).collect()
}
