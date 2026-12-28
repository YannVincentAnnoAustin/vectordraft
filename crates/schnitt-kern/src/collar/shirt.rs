//! Shirt collars: a stand that closes in front and a collar that falls over it, in one piece or two.

use kurbo::{CubicBez, Point, Vec2};

use super::curve::{along, arc, ends, first, last, left, line, long, parallel, ring, rounded, solve, straight};
use super::laid::easy;
use super::neck::{Necks, necks};
use super::stand::{FRONT, marks, raised, run_on, strip};
use super::{CollarError, Field as F, Half, Kind, Made, Mark, Part, Settings, What};
use crate::shape::{Line, backwards};

/// How far from the centre front the seam is lowest (cm).
const DIP: f64 = 2.7;
/// How far past the stand's edge a collar's seam can end (cm).
const PAST: f64 = 2.0;

/// The seam that comes down from the centre back, raised there, to its lowest place near the front, and
/// rises a little to the centre front.
pub(super) fn swayed(whole: f64, raise: f64, front: f64) -> Result<Line, CollarError> {
    let of = |w: f64| {
        let (back, far) = (Point::new(0.0, -raise), w - DIP);
        let dip = Point::new(-far, 0.0);
        let down = CubicBez::new(back, back + 0.62 * far * FRONT, dip - 0.15 * far * FRONT, dip);
        line([down, super::curve::round(dip, dip + 0.5 * DIP * FRONT, Point::new(-w, -front))])
    };
    let w = solve((DIP + 1.0, whole + 0.1), |w| long(&of(w)) - whole).ok_or(CollarError::NoLength)?;
    Ok(of(w))
}

/// The front edge from `from` to the corner, and the outer edge from there to `top` at the centre back. The
/// corner is moved to the front along `on`, square to that is the front edge without it.
pub(super) fn edges(set: &Settings, from: Point, on: Vec2, top: Point, more: f64) -> Result<[Line; 2], CollarError> {
    let (long, point) = (set.get(F::Front), set.get(F::Point));
    let high = (long * long - point * point).max(0.0).sqrt();
    if high < 0.5 {
        return Err(CollarError::NoRoom);
    }
    // The seam runs to the front, so what is above it is on its right.
    let edge = point * on - high * left(on);
    let corner = from + (1.0 + more / long) * edge;
    let level = on == FRONT;
    let outer = if level { easy(corner, top, -FRONT) } else { arc(corner, -on, top, -FRONT) };
    Ok([line([straight(from, corner)]), line([outer])])
}

/// Where the outer corner of a collar with these edges is.
pub(super) fn corner_of(edges: &[Line; 2]) -> Point {
    first(&edges[1]).unwrap_or_default()
}

pub(super) fn shirt(front: Half<'_>, back: Half<'_>, set: &Settings) -> Result<Made, CollarError> {
    let neck = necks(front, back, set)?;
    let parts = if set.kind == Kind::Shirt { one_piece(&neck, set)? } else { two_pieces(&neck, set)? };
    let [front, back] = neck.changed;
    Ok(Made { parts, front, back, necks: [neck.front, neck.back] })
}

fn one_piece(neck: &Necks, set: &Settings) -> Result<Vec<Part>, CollarError> {
    let sewn = swayed(neck.front + neck.back, set.get(F::Raise), set.get(F::FrontRaise))?;
    let whole = run_on(&sewn, set.get(F::Overlap))?;
    let stand = set.get(F::Stand);
    let roll = parallel(&backwards(&sewn), stand).ok_or(CollarError::NoRoom)?;
    let (Some((_, on)), Some(end), Some(from), Some(fold)) = (ends(&sewn), last(&whole), first(&roll), last(&roll)) else {
        return Err(CollarError::NoRoom);
    };
    let corner = end - stand * left(on);
    let of = |(what, more): (What, f64)| {
        let top = fold - (set.get(F::Fall) + more) * Vec2::new(0.0, 1.0);
        let edges = edges(set, from, FRONT, top, more)?;
        let stand_front = Line::polyline([end, corner, from]);
        let mut outline = ring(&[&whole, &stand_front, &edges[0], &edges[1]]);
        if set.get(F::Overlap) > 0.0 {
            outline = rounded(outline, corner, set.get(F::StandRound))?;
        }
        let outline = rounded(outline, corner_of(&edges), set.get(F::Round))?;
        let mut part = Part::new(what, outline, whole.clone()).centred(first(&whole).unwrap_or_default(), top);
        part.roll = Some(roll.clone());
        marks(&mut part, neck)?;
        Ok(part)
    };
    set.layers().into_iter().map(of).collect()
}

fn two_pieces(neck: &Necks, set: &Settings) -> Result<Vec<Part>, CollarError> {
    let sewn = raised(neck, set.get(F::FrontRaise))?;
    let (stand, overlap) = (set.get(F::Stand), set.get(F::Overlap));
    let band = strip(What::Stand, &sewn, neck, (stand, overlap, set.get(F::StandRound)))?;
    // The stand's upper edge from the centre back to the centre front takes the collar.
    let edge = backwards(&parallel(&backwards(&sewn), stand).ok_or(CollarError::NoRoom)?);
    let whole = long(&edge);
    // It can end a little past it, too, where it is nearly straight.
    let further = run_on(&edge, PAST)?;
    let back = first(&edge).ok_or(CollarError::NoRoom)? - Vec2::new(0.0, set.get(F::Raise));
    // The collar's seam ends on that edge, mostly a little before the centre front.
    let of = |far: f64| {
        let end = along(&further, far)?;
        let on = (end - along(&further, far - 0.01)?).normalize();
        let reach = back.distance(end);
        Some(line([CubicBez::new(back, back + 0.55 * reach * FRONT, end - 0.2 * reach * on, end)]))
    };
    let far = solve((0.5 * whole, whole + PAST), |far| of(far).map_or(f64::NAN, |l| long(&l)) - whole).ok_or(CollarError::NoLength)?;
    let seam = of(far).ok_or(CollarError::NoRoom)?;
    let from = last(&seam).ok_or(CollarError::NoRoom)?;
    // Where the shoulder is on the stand's upper edge.
    let shoulder = along(&sewn, neck.back).and_then(|p| edge.nearest(p)).ok_or(CollarError::NoRoom)?;
    let before: f64 = (0..shoulder.seg).map(|i| crate::measure::segment_length(&edge, i)).sum::<f64>() + edge.into_segment(&shoulder);
    let mut parts = vec![band];
    for (what, more) in set.layers() {
        let top = back - Vec2::new(0.0, set.get(F::Fall) + more);
        let edges = edges(set, from, FRONT, top, more)?;
        let outline = rounded(ring(&[&seam, &edges[0], &edges[1]]), corner_of(&edges), set.get(F::Round))?;
        let mut part = Part::new(what, outline, seam.clone()).centred(back, top);
        part.notches.push((Mark::Shoulder, along(&seam, before).ok_or(CollarError::NoRoom)?));
        part.notches.push((Mark::CentreFront, from));
        parts.push(part);
    }
    if let Some(band) = parts.first_mut() {
        band.notches.push((Mark::Shoulder, shoulder.p));
        band.notches.push((Mark::CentreFront, last(&edge).ok_or(CollarError::NoRoom)?));
        band.joins = Some(edge);
    }
    Ok(parts)
}
