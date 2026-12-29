//! Cuffs for a sleeve: straight, with a turn-back, and shaped to the arm.

use std::f64::consts::FRAC_PI_2;

use kurbo::{Point, Vec2};

use super::band::{straight_band, straight_grain};
use super::curve::{along, arc, closed, pt, straight};
use super::{Input, Made, MadeError, Measure, Need, Role, Set, cm, count, flag, joins};
use crate::measure::length;
use crate::shape::{Line, backwards};

pub(super) const NEEDS: &[Need] = &[Need::Lengths("The hem of the sleeve, already gathered")];

const LENGTH: Measure = cm("length", "Around the wrist, with ease", 20.0, 5.0, 80.0);
const LAP: Measure = cm("lap", "Lap at either end", 1.75, 0.0, 6.0);

pub(super) const STRAIGHT: &[Measure] = &[
    LENGTH,
    cm("width", "Width", 5.0, 1.0, 20.0),
    LAP,
    flag("folded", "In one with its inside", true),
    cm("corner", "Lower corners cut off by", 0.0, 0.0, 8.0),
    count("buttons", "Buttons", 1.0, 1.0, 6.0),
];
pub(super) const TURNED: &[Measure] = &[
    LENGTH,
    cm("width", "Width", 5.0, 1.0, 20.0),
    cm("back", "Width of the turn-back", 6.0, 1.0, 25.0),
    cm("flare", "Turn-back wider at each side by", 0.5, 0.0, 5.0),
    LAP,
    flag("links", "Four buttonholes for cuff links", false),
];
pub(super) const SHAPED: &[Measure] = &[
    LENGTH,
    cm("wider", "Upper edge longer by", 2.5, 0.2, 20.0),
    cm("width", "Width", 10.0, 2.0, 40.0),
    LAP,
    count("buttons", "Buttons", 4.0, 1.0, 12.0),
];

/// Two short strokes across each other.
fn cross(p: Point) -> [(Line, Role); 2] {
    let (x, y) = (Vec2::new(0.3, 0.0), Vec2::new(0.0, 0.3));
    [(straight(p - x, p + x), Role::Button), (straight(p - y, p + y), Role::Button)]
}

/// Where the cuff goes beyond the sleeve's hem at either end, and what is marked between.
fn mark(made: &mut Made, input: &Input, long: f64, lap: f64) {
    made.notches = joins(input).into_iter().map(|s| pt(lap + s * long, 0.0)).collect();
    if lap > 0.0 {
        made.notches.extend([pt(lap, 0.0), pt(lap + long, 0.0)]);
    }
    made.sewn = vec![straight(pt(lap, 0.0), pt(lap + long, 0.0))];
}

pub(super) fn plain(set: &Set, input: &Input) -> Result<Vec<Made>, MadeError> {
    let (long, width, lap) = (set.length(input)?, set.get("width"), set.get("lap"));
    let folded = set.on("folded");
    let (mut made, _) = straight_band("Cuff", long + 2.0 * lap, width, 0.0, folded);
    made.cutting.count = if folded { 2 } else { 4 };
    let (far, corner) = (long + 2.0 * lap, set.get("corner"));
    if corner > 0.0 {
        if corner > 0.45 * far || corner > width - 0.5 {
            return Err(MadeError::NoRoom);
        }
        // The edge the sleeve is sewn to stays whole; in one with the inside, both layers lose their corners.
        let up = -width + corner;
        let side: &[(f64, f64)] =
            if folded { &[(0.0, up), (corner, -width), (0.0, -width - corner), (0.0, -2.0 * width)] } else { &[(0.0, up), (corner, -width)] };
        let right = side.iter().map(|(x, y)| pt(far - x, *y));
        let left = side.iter().rev().map(|(x, y)| pt(*x, *y));
        made.outline = Line::polygon([pt(0.0, 0.0), pt(far, 0.0)].into_iter().chain(right).chain(left));
        if folded {
            made.lines.retain(|(_, role)| *role != Role::Fold);
            made.lines.push((straight(pt(corner, -width), pt(far - corner, -width)), Role::Fold));
        }
    }
    mark(&mut made, input, long, lap);
    if lap >= 0.5 {
        let buttons = set.count("buttons");
        for k in 1..=buttons {
            let y = -width * k as f64 / (buttons + 1) as f64;
            made.lines.extend(cross(pt(lap + long + 0.5 * lap, y)));
            made.lines.push((straight(pt(0.5 * lap, y), pt(0.5 * lap + 1.5, y)), Role::Buttonhole));
        }
    }
    Ok(vec![made])
}

/// The upper part is the cuff itself, the lower one is turned up over it.
pub(super) fn turned(set: &Set, input: &Input) -> Result<Vec<Made>, MadeError> {
    let (long, width, lap) = (set.length(input)?, set.get("width"), set.get("lap"));
    let (back, flare) = (set.get("back"), set.get("flare"));
    let far = long + 2.0 * lap;
    let corners = [pt(0.0, 0.0), pt(far, 0.0), pt(far, width), pt(far + flare, width + back), pt(-flare, width + back), pt(0.0, width)];
    let mut made = straight_grain(Made::new("Cuff", Line::polygon(corners), 4));
    made.lines.push((straight(pt(0.0, width), pt(far, width)), Role::Fold));
    mark(&mut made, input, long, lap);
    if set.on("links") {
        // Closed, the four lie on each other: at both ends of the wrist, in the middle of the cuff and of its turn-back.
        for y in [0.5 * width, width + 0.5 * back] {
            made.lines.extend([lap, lap + long].map(|x| (straight(pt(x - 0.75, y), pt(x + 0.75, y)), Role::Buttonhole)));
        }
    } else if lap >= 0.5 {
        made.lines.extend(cross(pt(lap + long + 0.5 * lap, 0.5 * width)));
        made.lines.push((straight(pt(0.5 * lap, 0.5 * width), pt(0.5 * lap + 1.5, 0.5 * width)), Role::Buttonhole));
    }
    Ok(vec![made])
}

/// A part of a ring: its lower edge fits the wrist, its upper one the arm above it. The sleeve is sewn to
/// the upper edge, so that is as long as a hem that was measured; a typed length is the lower one.
pub(super) fn shaped(set: &Set, input: &Input) -> Result<Vec<Made>, MadeError> {
    let (given, wider, width, lap) = (set.length(input)?, set.get("wider"), set.get("width"), set.get("lap"));
    let long = if input.lengths.is_empty() { given } else { given - wider };
    if long < 1.0 {
        return Err(MadeError::NoLength);
    }
    let r = long * width / wider;
    let half = 0.5 * long / r;
    if half > 1.5 {
        return Err(MadeError::NoRoom);
    }
    let z = pt(0.0, r + width);
    let edge = |r: f64| arc(z, r, -FRAC_PI_2 - half, -FRAC_PI_2 + half);
    let (lower, upper) = (edge(r), edge(r + width));
    let out = |a: f64, sign: f64| (Vec2::from_angle(a), sign * lap * Vec2::from_angle(a + FRAC_PI_2));
    let ((left, by_left), (right, by_right)) = (out(-FRAC_PI_2 - half, -1.0), out(-FRAC_PI_2 + half, 1.0));
    // The laps go on straight.
    let at = |u: Vec2, by: Vec2, r: f64| z + r * u + by;
    let mut parts = vec![upper.clone()];
    if lap > 0.0 {
        parts.push(straight(at(right, Vec2::ZERO, r + width), at(right, by_right, r + width)));
    }
    parts.push(straight(at(right, by_right, r + width), at(right, by_right, r)));
    if lap > 0.0 {
        parts.push(straight(at(right, by_right, r), at(right, Vec2::ZERO, r)));
    }
    parts.push(backwards(&lower));
    if lap > 0.0 {
        parts.push(straight(at(left, Vec2::ZERO, r), at(left, by_left, r)));
    }
    parts.push(straight(at(left, by_left, r), at(left, by_left, r + width)));
    if lap > 0.0 {
        parts.push(straight(at(left, by_left, r + width), at(left, Vec2::ZERO, r + width)));
    }
    let mut made = Made::new("Cuff", closed(&parts), 4);
    let whole = length(&upper);
    made.notches = joins(input).into_iter().map(|s| along(&upper, s * whole)).collect();
    if lap > 0.0 {
        made.notches.extend([along(&upper, 0.0), along(&upper, whole)]);
        let buttons = set.count("buttons");
        for k in 0..buttons {
            let up = r + width * (k as f64 + 0.5) / buttons as f64;
            made.lines.extend(cross(at(right, 0.5 * by_right, up)));
            let hole = at(left, 0.5 * by_left, up);
            made.lines.push((straight(hole, hole - by_left.normalize() * 1.5), Role::Buttonhole));
        }
    }
    made.sewn = vec![upper];
    Ok(vec![made])
}
