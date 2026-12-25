//! A patch pocket, as on the seat of jeans: narrower below, with a point or a straight lower edge.

use kurbo::{Point, Vec2};

use super::slit::rounded;
use super::{Field, Made, Part, PocketError, Settings, Tick, What};
use crate::shape::Line;

/// The line drawn is the pocket's upper edge; it hangs on the side that `down` points to.
pub(super) fn patch(start: Point, along: Vec2, set: &Settings, down: Vec2) -> Result<Made, PocketError> {
    let (l, bottom, height, point) = (set.get(Field::Length), set.get(Field::Bottom), set.get(Field::Height), set.get(Field::Point));
    let side = height - point;
    if along.hypot() < 1e-9 || !start.is_finite() || !along.is_finite() || side < 1.0 {
        return Err(PocketError::Measures);
    }
    let a = along.normalize();
    let square = Vec2::new(-a.y, a.x);
    let s = if square.dot(down) < -1e-9 { -square } else { square };
    let at = |u: f64, v: f64| start + u * a + v * s;
    let left = 0.5 * (l - bottom);
    let mut nodes = vec![at(0.0, 0.0), at(l, 0.0), at(l - left, side)];
    if point > 0.0 {
        nodes.push(at(0.5 * l, height));
    }
    nodes.push(at(left, side));
    let outline = rounded(Line::polygon(nodes), [at(l - left, side), at(left, side)], set.get(Field::Rounding));
    let mut part = Part::new(What::Patch, outline.clone(), down);
    if set.has(Tick::TurnIn) {
        // Turned in, it lies on the pocket: it narrows upwards as the pocket does downwards.
        let w = set.get(Field::TurnInWidth);
        let narrower = left * w / side;
        if w >= side || 2.0 * narrower >= l {
            return Err(PocketError::TurnIn);
        }
        let above = [at(narrower, -w), at(l - narrower, -w)].map(crate::shape::Node::corner);
        // Rounding its lower corners may have moved where the outline begins.
        let first = part.outline.nodes.iter().position(|n| n.p.distance(start) < 1e-9).ok_or(PocketError::TurnIn)?;
        part.outline.nodes.splice(first + 1..first + 1, above);
        part.lines.push((What::Fold, Line::polyline([at(0.0, 0.0), at(l, 0.0)])));
    }
    Ok(Made { drawn: vec![(What::Patch, vec![outline])], parts: vec![part], ..Made::default() })
}
