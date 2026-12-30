//! Less length under a flat seat: the back is cut at the crotch, and both parts above lie over the leg.

use kurbo::{Affine, Point};

use super::fit::{between, closed_by, mended, smoothed};
use super::run::{Run, unit};
use super::waist::{Dart, Waist, restored};
use super::{Leg, TrouserError};
use crate::bridge::bridged;

/// The centre turns so far before the point of the crotch (cm).
const BEFORE: f64 = 3.0;
/// A dart that gets narrower than this goes.
const NARROW: f64 = 0.4;

/// Cut `leg` along the crotch line, up from there into its dart, and from the crease square to the curve of the seat.
/// The part at the side turns about the side seam and the part at the centre about the curve, both inwards, until they lie
/// over the leg by `over` at the crease. The dart gets narrower by that, and the waist stays as wide.
pub fn laid_over(leg: &mut Leg, over: f64) -> Result<(), TrouserError> {
    let bad = TrouserError::NoRoom;
    let waist = leg.parts_of_waist();
    let (wide, side_long) = (waist.length(), leg.side.length());
    let widest = |a: &usize, b: &usize| {
        let of = |i: &usize| waist.darts.get(*i).map_or(0.0, Dart::wide);
        of(a).total_cmp(&of(b))
    };
    let k = (0..waist.darts.len()).max_by(widest).ok_or(TrouserError::NoDart)?;
    let dart = *waist.darts.get(k).ok_or(TrouserError::NoDart)?;
    let level = leg.crotch().y;
    if dart.tip.y > level - 1.0 {
        return Err(bad);
    }
    let at = leg.side.at_height(level).ok_or(bad)?;
    let (side, over_side) = leg.side.split(&at);
    let (p, middle) = (at.p, Point::new(0.0, level));
    let q = leg.centre.split_along(leg.centre.length() - BEFORE).0.end();
    let on = leg.centre.line.nearest(middle).ok_or(bad)?;
    let (over_centre, centre) = leg.centre.split(&on);
    if centre.length() < BEFORE + 0.5 || middle.distance(p) < 3.0 || middle.distance(q) < 3.0 {
        return Err(bad);
    }
    let left = Affine::rotate_about(over / middle.distance(p), p);
    let right = Affine::rotate_about(-over / middle.distance(q), q);
    // Both parts, with their part of the waist and its other darts.
    let turned = |all: std::ops::Range<usize>, by: Affine| -> (Vec<Run>, Vec<Dart>) {
        let darts = waist.darts.get(all.start..all.end.saturating_sub(1)).unwrap_or(&[]);
        let seams = waist.seams.get(all).unwrap_or(&[]);
        (seams.iter().map(|r| r.turned(by)).collect(), darts.iter().map(|d| Dart { a: by * d.a, tip: by * d.tip, b: by * d.b }).collect())
    };
    let (mut seams, mut darts) = turned(0..k + 1, left);
    let (behind, more) = turned(k + 1..waist.seams.len(), right);
    let part = |all: std::ops::Range<usize>| {
        let edge = Waist {
            seams: waist.seams.get(all.clone()).unwrap_or(&[]).to_vec(),
            darts: waist.darts.get(all.start..all.end - 1).unwrap_or(&[]).to_vec(),
        };
        edge.edge(None)
    };
    let foot = {
        let way = unit(dart.tip - dart.a.midpoint(dart.b));
        dart.tip + (level - dart.tip.y) / way.y.max(0.3) * way
    };
    let (one, two) = (part(0..k + 1), part(k + 1..waist.seams.len()));
    let parts = [
        (closed_by(over_side.clone().then(one.clone()).then(Run::straight([one.end(), dart.tip], None)), foot), left),
        (closed_by(Run::straight([foot, dart.tip, two.start()], None).then(two.clone()).then(over_centre.clone()), middle), right),
    ];
    match between(&dart, left, right) {
        Ok(d) if d.b.x - d.a.x > NARROW => {
            darts.push(d);
            seams.extend(behind);
        }
        // The dart is used up: the two seams beside it are one.
        _ => {
            let mut rest = behind.into_iter();
            if let (Some(a), Some(b)) = (seams.pop(), rest.next()) {
                let m = a.end().midpoint(b.start());
                seams.push(Run::of(bridged(&[a.fitted(a.start(), m).line, b.fitted(m, b.end()).line], 3.0), a.first()));
            }
            seams.extend(rest);
        }
    }
    darts.extend(more);
    let shorter = on.p.distance(right * on.p);
    leg.side = smoothed(&side.then(over_side.turned(left)), p, p);
    let mended = mended(&over_centre, right, &centre, -shorter);
    leg.centre = smoothed(&mended, on.p, on.p);
    leg.carry(&parts);
    restored(leg, &Waist { seams, darts }, 0.0, 0.5, wide, side_long)?;
    leg.fit_lines();
    if crate::shape::crosses_itself(&leg.outline()) { Err(bad) } else { Ok(()) }
}
