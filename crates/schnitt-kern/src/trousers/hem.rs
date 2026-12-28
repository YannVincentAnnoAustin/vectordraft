//! The hem of a leg: square to its seams, slanted, or turned up.

use kurbo::Vec2;

use super::run::{Run, pt, unit};
use super::{Leg, TrouserError, set_hem};
use crate::shape::Line;

/// Draw the hem as one curve that is square to both seams.
pub(crate) fn square(leg: &mut Leg) {
    let (a, b) = (leg.inseam.end(), leg.side.start());
    let (into, up) = (leg.inseam.into_end(), leg.side.out());
    // Turned from the seam's own direction to the left, where the hem goes.
    let out = Vec2::new(-into.y, into.x);
    let arrive = Vec2::new(up.y, -up.x);
    leg.hem = Run::bent(a, out, b, arrive, leg.hem.first());
}

/// The hem lifted at the crease (less than 0: lowered), so that it falls to the shoe in front and covers the
/// heel behind. Its ends stay.
pub fn slanted(leg: &mut Leg, up: f64) {
    let (a, b) = (leg.inseam.end(), leg.side.start());
    let m = a.midpoint(b) - Vec2::new(0.0, up);
    let from = leg.hem.first();
    let level = unit(b - a);
    let half = |p: kurbo::Point, q: kurbo::Point, out: Vec2, into: Vec2| Run::bent(p, out, q, into, from);
    leg.hem = half(a, m, m - a, level).then(half(m, b, level, b - m));
    leg.hem.line.nodes.iter_mut().skip(1).take(1).for_each(|n| n.smooth = true);
    leg.fit_lines();
}

/// The folds of a turned-up hem: the lower edge, the upper edge of the turn-up, and the edge the
/// hem allowance is turned in at.
pub type Folds = [Line; 3];

/// Cut a turn-up `high` cm high and `hem` cm to turn in on to the leg. The seams run square to the hem from its
/// height on, so that it lies flat on the leg.
pub fn turned_up(leg: &mut Leg, high: f64, hem: f64) -> Result<Folds, TrouserError> {
    let y = leg.hem_height();
    let (side, inseam) = (leg.side.at_height(y - high), leg.inseam.at_height(y - high));
    let (Some(s), Some(i)) = (side, inseam) else { return Err(TrouserError::TooShort) };
    let end = y + 2.0 * high + hem;
    let (side, inseam) = (leg.side.split(&s).1, leg.inseam.split(&i).0);
    let (a, b) = (s.p.x, i.p.x);
    let (of_side, of_inseam) = (leg.side.first(), leg.inseam.last());
    let side = Run::straight([pt(a, end), s.p], of_side).then(side);
    let inseam = inseam.then(Run::straight([i.p, pt(b, end)], of_inseam));
    leg.hem = Run::straight([pt(b, end), pt(a, end)], leg.hem.first());
    set_hem(leg, side, inseam);
    Ok([y, y + high, y + 2.0 * high].map(|y| Line::polyline([pt(a, y), pt(b, y)])))
}
