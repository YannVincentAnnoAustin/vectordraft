//! Skirts drawn with arcs around one centre: moderately flared, half a circle, a whole circle.

use std::f64::consts::{FRAC_PI_2, PI};

use kurbo::{Point, Vec2};

use super::curve::{arc, at_shares, closed, drawn, pt, solved, straight};
use super::{Input, Kind, Made, MadeError, Measure, Need, Set, cm};
use crate::measure::length;
use crate::shape::{Line, Node};

pub(super) const NEEDS: &[Need] = &[Need::Lengths("The whole waist")];

const WAIST: Measure = cm("length", "Waist", 76.0, 30.0, 250.0);
const LONG: Measure = cm("long", "Length of the skirt", 61.5, 10.0, 150.0);
/// The waist lies on the bias in places and stretches; it is cut shorter by this.
const STRETCH: Measure = cm("stretch", "Waist cut shorter, as it stretches, by", 2.5, 0.0, 8.0);

pub(super) const FLARED: &[Measure] = &[
    WAIST,
    LONG,
    cm("less", "Radius smaller than half the waist by", 4.0, 0.0, 30.0),
    cm("ease", "Ease on half the waist", 0.5, 0.0, 3.0),
    cm("raise", "Waist higher at the side by", 0.5, 0.0, 3.0),
    cm("hip", "Side seam curved in above the hip by", 1.0, 0.0, 6.0),
    cm("deep", "Depth of that curve", 10.5, 4.0, 30.0),
];
pub(super) const HALF: &[Measure] = &[WAIST, LONG, STRETCH];
pub(super) const CIRCLE: &[Measure] = &[WAIST, LONG, STRETCH];

const DOWN: f64 = FRAC_PI_2;

/// A quarter of a circle: two of them are the half-circle skirt, four the whole circle.
pub(super) fn circle(set: &Set, input: &Input) -> Result<Vec<Made>, MadeError> {
    let half = set.kind == Kind::SkirtHalf;
    let quarters = if half { 2.0 } else { 4.0 };
    let r = (set.length(input)? - set.get("stretch")) / quarters / FRAC_PI_2;
    let far = r + set.get("long");
    if r < 1.0 {
        return Err(MadeError::NoRoom);
    }
    let (waist, hem) = (arc(Point::ORIGIN, r, DOWN, 0.0), arc(Point::ORIGIN, far, 0.0, DOWN));
    let outline = closed(&[waist.clone(), straight(pt(r, 0.0), pt(far, 0.0)), hem, straight(pt(0.0, far), pt(0.0, r))]);
    let mut made = if half {
        // One quarter for the front and one for the back, with the centre in its middle.
        Made::new("Skirt", outline, 2)
    } else {
        Made::new("Skirt", outline, 2).on_fold(pt(0.0, r), pt(0.0, far))
    };
    let x = if half { r + 0.2 * set.get("long") } else { 0.3 * r + 1.0 };
    let top = r + 0.15 * set.get("long");
    made = made.grained_between(pt(x, top), pt(x, top + 0.5 * set.get("long")));
    if half {
        let corner = Vec2::from_angle(0.25 * PI);
        made.notches = vec![(corner * r).to_point(), (corner * far).to_point()];
    } else {
        made.notches = at_shares(&waist, &[0.5]);
    }
    made.sewn = vec![waist];
    Ok(vec![made])
}

/// The waist of a quarter of the flared skirt: an arc that rises by `raise` towards its end.
fn waist(r: f64, raise: f64, angle: f64) -> Line {
    let steps = (angle / 0.15).ceil().max(3.0) as usize;
    drawn(0.0, 1.0, steps, 1.0 / 3.0, |t| {
        let (a, up) = (DOWN - angle * t, r - raise * t.powi(3));
        let u = Vec2::from_angle(a);
        ((up * u).to_point(), -3.0 * raise * t * t * u - angle * up * Vec2::new(-u.y, u.x))
    })
}

pub(super) fn flared(set: &Set, input: &Input) -> Result<Vec<Made>, MadeError> {
    let whole = set.length(input)?;
    let (r, long) = (0.5 * whole - set.get("less"), set.get("long"));
    let (raise, deep) = (set.get("raise"), set.get("deep"));
    let quarter = 0.25 * whole + 0.5 * set.get("ease");
    if r < 2.0 || deep > 0.8 * long {
        return Err(MadeError::NoRoom);
    }
    let angle = solved(0.01, 3.0, |a| length(&waist(r, raise, a)) - quarter).ok_or(MadeError::NoRoom)?;
    // The waist ends before the straight side line, by half of what both quarters are curved in.
    let side = angle + 0.5 * set.get("hip") / r;
    let edge = waist(r, raise, angle);
    let (Some(start), Some(end)) = (edge.nodes.first().map(|n| n.p), edge.nodes.last().map(|n| n.p)) else { return Err(MadeError::NoRoom) };
    let out = Vec2::from_angle(DOWN - side);
    let (hip, hem) = (((r + deep) * out).to_point(), ((r + long) * out).to_point());
    let curve = Line {
        nodes: vec![
            Node::new(end, end, end + (hip - end) * 0.35),
            Node { smooth: true, ..Node::new(hip, hip - out * (0.4 * deep), hip) },
            Node::corner(hem),
        ],
        closed: false,
    };
    let far = pt(0.0, r + long);
    let outline = closed(&[edge.clone(), curve.clone(), arc(Point::ORIGIN, r + long, DOWN - side, DOWN), straight(far, start)]);
    let one = |name| {
        let mut made = Made::new(name, outline.clone(), 1).on_fold(start, far);
        let middle = pt(0.35 * r + 1.0, r + 0.2 * long);
        made = made.grained_between(middle, middle + Vec2::new(0.0, 0.5 * long));
        made.notches = vec![hip];
        made.sewn = vec![edge.clone()];
        made
    };
    Ok(vec![one("Front skirt"), one("Back skirt")])
}
