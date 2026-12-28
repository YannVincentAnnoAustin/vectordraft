//! A godet: a wedge as long as the slit it is set into, its hem on an arc around the tip.

use kurbo::{Point, Vec2};

use super::curve::{closed, drawn, pt, straight};
use super::{Input, Made, MadeError, Measure, Need, Set, cm, count};
use crate::shape::backwards;

pub(super) const NEEDS: &[Need] = &[Need::Lengths("The edges of the slit, one or both")];
pub(super) const MEASURES: &[Measure] = &[
    cm("length", "Length of the slit", 35.0, 2.0, 150.0),
    cm("half", "Width at the hem on each side of the middle", 15.0, 1.0, 100.0),
    count("pieces", "How many", 1.0, 1.0, 24.0),
];

pub(super) fn make(set: &Set, input: &Input) -> Result<Vec<Made>, MadeError> {
    let (left, right) = match input.lengths.as_slice() {
        [] => (set.get("length"), set.get("length")),
        [one] => (*one, *one),
        [a, b] => (*a, *b),
        _ => return Err(MadeError::NoLength),
    };
    if !(left > 0.5 && right > 0.5) {
        return Err(MadeError::NoLength);
    }
    // The width is measured on the arc.
    let angle = set.get("half") / (0.5 * (left + right));
    if angle > 3.0 {
        return Err(MadeError::NoRoom);
    }
    let down = std::f64::consts::FRAC_PI_2;
    let slope = (right - left) / (-2.0 * angle);
    let hem = drawn(down + angle, down - angle, (2.0 * angle / 0.15).ceil() as usize, 1.0 / 3.0, |a| {
        let (r, u) = (left + slope * (a - down - angle), Vec2::from_angle(a));
        ((r * u).to_point(), slope * u + r * Vec2::new(-u.y, u.x))
    });
    let (Some(a), Some(b)) = (hem.nodes.first().map(|n| n.p), hem.nodes.last().map(|n| n.p)) else { return Err(MadeError::NoRoom) };
    let edges = [straight(Point::ORIGIN, a), straight(b, Point::ORIGIN)];
    let [one, two] = &edges;
    let mut made = Made::new("Godet", closed(&[one.clone(), hem, two.clone()]), set.count("pieces"));
    let middle = 0.5 * (left + right);
    made = made.grained_between(pt(0.0, 0.25 * middle), pt(0.0, 0.85 * middle));
    made.sewn = vec![one.clone(), backwards(two)];
    // The tip shows where the slit ends.
    made.notches = vec![Point::ORIGIN];
    Ok(vec![made])
}
