//! A waistband cut in one with the skirt: the skirt goes on above the waist, and its darts with it.

use kurbo::{Point, Vec2};

use super::{Half, SkirtError, bow, eased, first, last, right};
use crate::made::curve::{chain, part};
use crate::measure::length;
use crate::shape::{Line, Node, backwards};

/// The upper edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Top {
    Straight,
    /// Higher at the centre by this, in a curve to the side (cm).
    Curved(f64),
    /// A point at the centre, so much higher (cm).
    Pointed(f64),
}

/// How far from the centre a point of the upper edge begins (cm).
const POINT: f64 = 3.5;

/// `half` gone on `high` above its waist. Each side of a dart comes nearer to its middle again by `less`, and
/// the side seam goes out by `out` and is higher by as much.
pub fn raised(half: &Half, high: f64, less: f64, out: f64, top: Top) -> Result<Half, SkirtError> {
    let start = half.top();
    let more = if let Top::Curved(more) = top { more } else { 0.0 };
    let [side_top, _] = half.sides();
    let side = joined(side_top + Vec2::new(out, -high), &half.side);
    let end = first(&side);
    let begin = start - Vec2::new(0.0, high + more);
    let rise = bow(begin, Vec2::new(1.0, 0.0), end, Vec2::new(1.0, -0.06));
    // The darts go on, straight up from their middle.
    let mut legs = vec![];
    let mut mouths: Vec<[(Point, Vec2); 2]> = vec![];
    for [a, b] in &half.legs {
        let (p, q) = (first(a), last(b));
        let middle = p.midpoint(q);
        let up = (middle - last(a)).normalize();
        let ray = Line::polyline([middle, middle + up * (high + more + 30.0)]);
        let at = crate::split::crossings(&ray, &rise).into_iter().next().ok_or(SkirtError::NoRoom)?;
        let wide = (0.5 * p.distance(q) - less).max(0.05);
        let across = right(up);
        let [one, two] = [joined(at - across * wide, a), joined(at + across * wide, &backwards(b))];
        let ends = (first(&one), first(&two));
        legs.push([one, backwards(&two)]);
        let (one, two) = ends;
        // Square to the legs as they arrive.
        mouths.push([(one, right((one - p).normalize())), (two, right((two - q).normalize()))]);
    }
    let mut from = (begin, Vec2::new(1.0, 0.0));
    let mut waist = vec![];
    for [one, two] in mouths {
        waist.push(bow(from.0, from.1, one.0, one.1));
        from = two;
    }
    waist.push(bow(from.0, from.1, end, Vec2::new(1.0, -0.06)));
    if let (Top::Pointed(more), Some(first_part)) = (top, waist.first_mut()) {
        let foot = Point::new(begin.x + POINT, begin.y);
        if last(first_part).x < foot.x + 1.0 {
            return Err(SkirtError::NoRoom);
        }
        let tip = begin - Vec2::new(0.0, more);
        let rest = bow(foot, Vec2::new(1.0, 0.0), last(first_part), super::arrives(first_part));
        *first_part = chain(&[Line::polyline([tip, foot]), rest]);
    }
    let centre_top = waist.first().map_or(begin, first);
    Ok(Half { waist, legs, side, hem: half.hem.clone(), centre: Line::polyline([first(&half.centre), centre_top]) })
}

/// A panel gone on `high` above its waist, `wider` by these at its two edges there; at the centre by nothing.
/// Its upper edge has a point at the centre, `point` higher.
pub fn panel_raised(panel: &Half, high: f64, wider: [f64; 2], point: f64) -> Result<Half, SkirtError> {
    let (level, seam) = (Vec2::new(1.0, 0.0), backwards(&panel.centre));
    let side = joined(first(&panel.side) + Vec2::new(wider[1], -high), &panel.side);
    // The centre itself is straight.
    let plain = wider[0].abs() < 1e-9 && super::leaves(&seam).x.abs() < 1e-9;
    let left = first(&seam) + Vec2::new(-wider[0], -high);
    let edge = if plain { None } else { Some(joined(left, &seam)) };
    let left = edge.as_ref().map_or(left, first);
    let right = first(&side);
    let rise = |p: Point, q: Point| bow(p, level, q, level);
    let waist = if point > 0.05 {
        let foot = left + Vec2::new(POINT, 0.0);
        if right.x < foot.x + 1.0 {
            return Err(SkirtError::NoRoom);
        }
        chain(&[Line::polyline([left - Vec2::new(0.0, point), foot]), rise(foot, right)])
    } else {
        rise(left, right)
    };
    let centre = edge.map_or_else(|| Line::polyline([last(&seam), first(&waist)]), |l| backwards(&l));
    Ok(Half { waist: vec![waist], legs: vec![], side, hem: panel.hem.clone(), centre })
}

/// `panel` divided across, `up` above the hem along its edge at the centre and along the one at the side.
pub fn cut_across(panel: &Half, up: [f64; 2]) -> Result<[Half; 2], SkirtError> {
    let seam = backwards(&panel.centre);
    let (left, right) = (length(&seam), length(&panel.side));
    if up[0] < 1.0 || up[1] < 1.0 || up[0] > left - 1.0 || up[1] > right - 1.0 {
        return Err(SkirtError::NoRoom);
    }
    let [a, b] = [part(&seam, 0.0, left - up[0]), part(&seam, left - up[0], left)];
    let [c, d] = [part(&panel.side, 0.0, right - up[1]), part(&panel.side, right - up[1], right)];
    let line = bow(last(&a), super::right(-super::arrives(&a)), last(&c), super::right(-super::arrives(&c)));
    let upper = Half { waist: panel.waist.clone(), legs: vec![], side: c, hem: backwards(&line), centre: backwards(&a) };
    let lower = Half { waist: vec![line], legs: vec![], side: d, hem: panel.hem.clone(), centre: backwards(&b) };
    Ok([upper, lower])
}

/// So much of an edge below the waist bends to go over into what is above it (cm).
const BENDS: f64 = 4.0;

/// The edge `line`, which runs down from the waist, begun at `top` above it, without a corner at the waist.
/// Below the waist it stays as long as it is, and above it is as long as it is straight.
fn joined(top: Point, line: &Line) -> Line {
    let (start, long) = (first(line), length(line));
    let above = start - top;
    let way = (above.normalize() + super::leaves(line)).normalize();
    let bends = BENDS.min(0.5 * long);
    let mut near = part(line, 0.0, bends);
    if let [a, b] = near.nodes.as_mut_slice()
        && a.h_out == a.p
        && b.h_in == b.p
    {
        // A straight leg gets handles, to be bent.
        (a.h_out, b.h_in) = (a.p.lerp(b.p, 1.0 / 3.0), b.p.lerp(a.p, 1.0 / 3.0));
    }
    // Seen from its lower end it arrives at the waist the other way round.
    let near = backwards(&eased(&backwards(&near), -way));
    let handle = start - way * (above.hypot() / 3.0);
    let upper = |top: Point| Line { nodes: vec![Node::corner(top), Node::new(start, handle, start)], closed: false };
    // A curve is longer than what is straight: its end comes down by that.
    let mut end = top;
    for _ in 0..4 {
        end += above.normalize() * (length(&upper(end)) - above.hypot());
    }
    let mut out = chain(&[upper(end), near, part(line, bends, long)]);
    out.nodes.iter_mut().skip(1).take(1).for_each(|n| n.smooth = true);
    out
}
