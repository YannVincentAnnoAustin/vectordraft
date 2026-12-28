//! Panel skirts: half a skirt divided by seams that take in its darts, with width added at every seam.

use kurbo::{Point, Vec2};

use super::waist::{Dart, run_up};
use super::{Half, SkirtError, last};
use crate::made::curve::{arc, chain, closed, part};
use crate::measure::length;
use crate::shape::{Line, backwards};

/// How near a dart comes to the hip at most (cm).
const ABOVE: f64 = 2.0;

/// Where the seams of half a skirt with `count` panels all round are, as shares of its width at the hip, and
/// whether there is a seam at the centre. With six panels the middle one takes `middle` of the width.
pub fn seams_at(count: usize, middle: f64) -> (Vec<f64>, bool) {
    // The panels of half the front: one at the centre counts half when there is no seam there.
    let centre = count.is_multiple_of(4);
    let shares = match count {
        0..=5 => vec![],
        6 => vec![middle],
        8 => vec![0.5],
        10 => vec![0.2, 0.6],
        _ => vec![1.0 / 3.0, 2.0 / 3.0],
    };
    (shares, centre)
}

/// `half` divided by seams at `shares` of its width, from the centre to the side. Each takes in its part of
/// the darts. The hip is `up` above the hem.
pub fn gores(half: &Half, shares: &[f64], up: f64) -> Result<Vec<Half>, SkirtError> {
    if shares.is_empty() {
        return Ok(vec![half.clone()]);
    }
    let own = half.darts();
    let lines: Vec<[Point; 2]> = shares.iter().map(|s| half.cut_at(*s, up)).collect();
    let mut darts = vec![];
    for [hip, hem] in &lines {
        let middle = half.on_level(&run_up([*hip, *hem]))?;
        // As long as the dart that was nearest.
        let near = own.iter().min_by(|a, b| a.middle.distance(middle).total_cmp(&b.middle.distance(middle)));
        let deep = near.map_or(0.0, |d| d.deep).min(middle.distance(*hip) - ABOVE);
        if deep < 0.0 {
            return Err(SkirtError::NoRoom);
        }
        darts.push(Dart { middle, up: (*hip - *hem).normalize(), deep, width: 1.0, curved: true });
    }
    let new = half.redarted(&darts)?;
    let whole = length(&half.hem);
    let mut hems = vec![];
    let mut at = whole;
    for s in shares {
        let to = (1.0 - s) * whole;
        hems.push(part(&half.hem, to, at));
        at = to;
    }
    hems.push(part(&half.hem, 0.0, at));
    let mut out = vec![];
    let mut left = half.centre.clone();
    let mut legs = new.legs.iter().zip(&lines);
    for (waist, hem) in new.waist.iter().zip(hems) {
        let next = legs.next().map(|([a, b], [_, low])| {
            let on = |from: Point| Line::polyline([from, *low]);
            let down = if length(a) > 1e-6 { chain(&[a.clone(), on(last(a))]) } else { on(last(a)) };
            let up = if length(b) > 1e-6 { chain(&[backwards(&on(last(a))), b.clone()]) } else { backwards(&on(last(a))) };
            (down, up)
        });
        let (side, up) = next.map_or((half.side.clone(), None), |(down, up)| (down, Some(up)));
        out.push(Half { waist: vec![waist.clone()], legs: vec![], side, hem, centre: std::mem::replace(&mut left, up.unwrap_or_default()) });
    }
    Ok(out)
}

/// A godet that is set into a seam.
#[derive(Clone, Debug, PartialEq)]
pub struct Godets {
    pub outline: Line,
    pub tip: Point,
    /// Both edges, from the tip down.
    pub edges: [Line; 2],
}

/// A godet `high`, and `half` wide at the hem on either side of its middle, measured on the arc.
pub fn godet(high: f64, half: f64) -> Result<Godets, SkirtError> {
    let (down, angle) = (std::f64::consts::FRAC_PI_2, half / high);
    if !(high > 1.0 && angle > 0.0 && angle < 1.5) {
        return Err(SkirtError::NoRoom);
    }
    let end = |a: f64| Point::ORIGIN + Vec2::from_angle(a) * high;
    let edges = [down - angle, down + angle].map(|a| Line::polyline([Point::ORIGIN, end(a)]));
    let [right, left] = &edges;
    let outline = closed(&[right.clone(), arc(Point::ORIGIN, high, down - angle, down + angle), backwards(left)]);
    Ok(Godets { outline, tip: Point::ORIGIN, edges })
}
