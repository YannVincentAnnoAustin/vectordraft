//! Culottes: the part of a leg between the legs is added to the centre of a skirt, in front and at the back.

use kurbo::{Point, Vec2};

use super::curve::pt;
use super::frame::Half;
use super::{Base, Input, Made, MadeError, Measure, Need, Role, Set, cm};
use crate::shape::{Line, Node};

pub(super) const NEEDS: &[Need] =
    &[Need::Piece { label: "Front skirt", seams: &["Centre front"] }, Need::Piece { label: "Back skirt", seams: &["Centre back"] }];
pub(super) const MEASURES: &[Measure] = &[
    cm("hip", "Hip", 100.0, 50.0, 220.0),
    cm("rise", "Body rise, from the waist to the seat", 26.5, 15.0, 50.0),
    cm("ease", "Ease on the rise", 2.0, 0.0, 6.0),
    cm("front", "Front: an eighth of the hip and", -2.0, -5.0, 3.0),
    cm("back", "Back: an eighth of the hip and", 2.5, -3.0, 8.0),
    cm("flat", "Back crotch curve flatter by", 0.5, 0.0, 2.0),
];

pub(super) fn make(set: &Set, input: &Input) -> Result<Vec<Made>, MadeError> {
    let [front, back] = input.pieces.as_slice() else { return Err(MadeError::Missing("Back skirt")) };
    let deep = set.get("rise") + set.get("ease");
    let eighth = set.get("hip") / 8.0;
    // Both inner legs are as long as the front's centre below the crotch.
    let long = -(Half::of(front)?.0.top.y + deep);
    if long < 1.0 {
        return Err(MadeError::NoRoom);
    }
    let one = |name, base: &Base, wide: f64, flat: f64| leg(name, base, deep, wide, flat, long);
    Ok(vec![one("Front", front, eighth + set.get("front"), 0.0)?, one("Back", back, eighth + set.get("back"), set.get("flat"))?])
}

/// The seam of the crotch from the inner leg up to the centre, `wide` to the left of `corner` and as far above
/// it. It passes the line square from the corner to the chord in its middle, or `flat` farther out.
pub(crate) fn crotch(corner: Point, wide: f64, flat: f64) -> Line {
    let (inner, upper) = (corner - Vec2::new(wide, 0.0), corner - Vec2::new(0.0, wide));
    let far = wide / std::f64::consts::SQRT_2;
    let k = 4.0 / 3.0 * (1.0 - (0.5 * far + flat) / far);
    let toward = |p: Point| p + k * (corner - p);
    Line { nodes: vec![Node::new(inner, inner, toward(inner)), Node::new(upper, toward(upper), upper)], closed: false }
}

fn leg(name: &'static str, base: &Base, deep: f64, wide: f64, flat: f64, long: f64) -> Result<Made, MadeError> {
    let (half, by) = Half::of(base)?;
    let y = half.top.y + deep;
    let (corner, inner, upper) = (pt(0.0, y), pt(-wide, y), pt(0.0, y - wide));
    if wide < 1.0 || upper.y < half.top.y + 1.0 {
        return Err(MadeError::NoRoom);
    }
    let hem = pt(-wide, y + long);
    let mut nodes = vec![Node::corner(hem)];
    nodes.extend(crotch(corner, wide, flat).nodes);
    nodes.extend(half.outline.nodes.iter().skip(1));
    // The old corner of the hem lies on the way now.
    if let Some(first) = half.outline.nodes.first() {
        let flat = first.h_in == first.p && half.outline.nodes.last().is_some_and(|l| l.h_out == l.p && l.p.y.abs() < 1e-6 && hem.y.abs() < 1e-6);
        if !flat {
            nodes.push(first.without_out());
        }
    }
    let outline = Line { nodes, closed: true };
    let mut made = Made::new(name, outline, 2);
    made.notches = vec![upper];
    made.sewn = vec![Line::polyline([inner, hem])];
    made.lines.push((Line::polyline([upper, Point::ORIGIN]), Role::Kept));
    let x = 0.4 * half.side.x;
    made = made.grained_between(pt(x, 0.7 * half.top.y), pt(x, 0.7 * half.top.y) + Vec2::new(0.0, -0.4 * half.top.y));
    let mut made = made.turned(by.inverse());
    made.lines.extend(base.piece.inner.iter().map(|l| (l.clone(), Role::Kept)));
    Ok(made)
}
