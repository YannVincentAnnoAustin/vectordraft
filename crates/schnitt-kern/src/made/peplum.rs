//! The dirndl's peplum: a ring from the centre front around the side, with a box pleat at the back and half
//! of one at the centre back, which lies on the fold.

use std::f64::consts::FRAC_PI_2;

use kurbo::Vec2;

use super::curve::{along, bent, closed, drawn, pt, straight};
use super::{Input, Made, MadeError, Measure, Need, Role, Set, cm};
use crate::measure::length;
use crate::shape::{Line, backwards};

pub(super) const NEEDS: &[Need] = &[Need::Lengths("The waist from the centre front to the side, and on to the centre back")];
pub(super) const MEASURES: &[Measure] = &[
    cm("length", "Half the waist", 35.0, 15.0, 100.0),
    cm("inner", "Radius of the ring", 9.0, 4.0, 40.0),
    cm("front", "Width at the centre front", 9.0, 2.0, 40.0),
    cm("back", "Width at the back", 10.5, 2.0, 40.0),
    cm("pleat", "Depth of the pleats", 6.0, 1.0, 12.0),
    cm("flare", "Pleats wider at the hem by", 0.5, 0.0, 4.0),
    cm("between", "Between the pleats", 5.5, 2.0, 15.0),
    cm("rise", "Rise between the pleats", 2.0, 0.0, 6.0),
];

pub(super) fn make(set: &Set, input: &Input) -> Result<Vec<Made>, MadeError> {
    let whole = set.length(input)?;
    let (r, front, back) = (set.get("inner"), set.get("front"), set.get("back"));
    let (pleat, flare) = (set.get("pleat"), set.get("flare"));
    // The ring ends below its middle; from there the edge runs on to the right.
    let start = pt(0.0, r);
    let edge = pt(2.0 * pleat, r);
    let end = edge + Vec2::new(set.get("between"), -set.get("rise"));
    let slope = (end - edge).atan2();
    // The stretch between the pleats begins level and ends twice as steep as straight.
    let reach = set.get("between") / 3.0;
    let turn = Vec2::from_angle(2.0 * slope);
    let between = bent(edge, Vec2::new(reach, 0.0), end, reach * turn);
    let ring = whole - length(&between);
    let angle = ring / r;
    if ring < 5.0 {
        return Err(MadeError::NoRoom);
    }
    // More than this, the front lies on the pleats at the back.
    if angle > 4.7 {
        return Err(MadeError::SmallRing);
    }
    let circle = |from: f64, to: f64, inner: bool| {
        drawn(from, to, (angle / 0.12).ceil() as usize, 1.0 / 3.0, |t| {
            // `t` runs from the end of the ring back to the centre front.
            let (a, wide) = (FRAC_PI_2 + angle * t, back + (front - back) * t);
            let (u, far, more) = (Vec2::from_angle(a), if inner { r } else { r + wide }, if inner { 0.0 } else { front - back });
            ((far * u).to_point(), more * u + angle * far * Vec2::new(-u.y, u.x))
        })
    };
    let inner = circle(1.0, 0.0, true);
    let exact = ring / length(&inner);
    let down = Vec2::new(0.0, back);
    let square = Vec2::new(-turn.y, turn.x);
    let far = end + pleat * turn;
    let (low, low_end) = (edge + down + Vec2::new(2.0 * flare, 0.0), end + back * square);
    // The hem's stretch between the pleats goes the way of the upper one.
    let third = low.distance(low_end) / 3.0;
    let hem = bent(low, Vec2::new(third, 0.0), low_end, third * turn);
    let last = far + back * square + flare * turn;
    let (Some(a), Some(b)) = (inner.nodes.first().map(|n| n.p), circle(0.0, 1.0, false).nodes.last().map(|n| n.p)) else {
        return Err(MadeError::NoRoom);
    };
    let outline = closed(&[
        inner.clone(),
        straight(start, edge),
        between.clone(),
        straight(end, far),
        straight(far, last),
        straight(last, low_end),
        backwards(&hem),
        straight(low, start + down),
        circle(0.0, 1.0, false),
        straight(b, a),
    ]);
    let mut made = Made::new("Peplum", outline, 1).on_fold(far, last);
    let half = Vec2::new(pleat, 0.0);
    let folds: [Line; 4] = [
        straight(start, start + down),
        straight(start + half, start + down + half + Vec2::new(flare, 0.0)),
        straight(edge, low),
        straight(end, low_end),
    ];
    made.lines = folds.into_iter().map(|l| (l, Role::Fold)).collect();
    // The side seam, where front and back meet.
    if let [first, _, ..] = input.lengths.as_slice()
        && *first < ring
    {
        made.notches.push(along(&inner, first / exact));
    }
    made.notches.extend([start, start + half, edge, end]);
    made = made.grained_between(far.lerp(last, 0.1) - turn, far.lerp(last, 0.9) - turn);
    made.sewn = vec![inner, between];
    Ok(vec![made])
}
