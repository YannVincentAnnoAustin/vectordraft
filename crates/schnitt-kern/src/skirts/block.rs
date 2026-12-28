//! The skirt block, front and back, from waist, hip and length.

use kurbo::{Point, Vec2};

use super::waist::{Dart, waist};
use super::{Half, SkirtError, bow, first, last, right, swung};
use crate::made::curve::{along, solved};
use crate::measure::length;
use crate::shape::{Line, Node};

/// The measures of the block (cm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockMeasures {
    pub waist: f64,
    pub hip: f64,
    /// From the waist down to the hip.
    pub deep: f64,
    pub long: f64,
    /// More than the body measures, on half the skirt.
    pub hip_ease: f64,
    pub waist_ease: f64,
    /// How much higher the waist is at the side.
    pub raise: f64,
    /// The dart in front.
    pub front: f64,
    /// Half of what the hip is wider than the waist and this goes into the side seams.
    pub side: f64,
    /// How many darts the back has; none lets the measures decide.
    pub backs: Option<usize>,
    /// The hem wider or, less than 0, narrower at each side seam.
    pub out: f64,
    /// Darts slanted and curved as the body is.
    pub shaped: bool,
}

impl Default for BlockMeasures {
    fn default() -> Self {
        Self {
            waist: 76.0,
            hip: 100.0,
            deep: 21.0,
            long: 61.5,
            hip_ease: 1.0,
            waist_ease: 1.0,
            raise: 1.25,
            front: 2.0,
            side: 1.0,
            backs: None,
            out: 0.0,
            shaped: false,
        }
    }
}

/// Front and back, and how the difference between hip and waist was taken away on half the skirt (cm).
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub front: Half,
    pub back: Half,
    pub side: f64,
    pub front_dart: f64,
    pub back_darts: Vec<f64>,
}

/// From this on what is left for the back is shared by two darts (cm).
const TWO: f64 = 4.0;
/// A seam that gets narrower to the hem begins to so far below the hip.
const BELOW: f64 = 9.0;
/// How far the front dart is from the side seam, and how long it is.
const FRONT: (f64, f64) = (7.0, 9.5);
/// How far a slanted dart points to the side.
const SLANT: f64 = 0.75;

/// A dart by the distance of its middle from the centre, or less than 0 from the side.
struct Place {
    at: f64,
    long: f64,
    wide: f64,
    slant: f64,
}

pub fn block(m: &BlockMeasures) -> Result<Block, SkirtError> {
    let total = 0.5 * m.hip + m.hip_ease - 0.5 * m.waist - m.waist_ease;
    if total < 0.0 {
        return Err(SkirtError::WaistTooWide);
    }
    if m.deep > m.long - 8.0 || m.deep < 14.0 {
        return Err(SkirtError::NoRoom);
    }
    let side = (0.5 * total + m.side).min(total);
    let mut front = m.front.min(total - side);
    let mut back = total - side - front;
    if back < 0.4 {
        (front, back) = (front + back, 0.0);
    }
    let wide = 0.5 * (0.5 * m.hip + m.hip_ease);
    let two = back > 0.0 && m.backs.map_or(back > TWO, |n| n > 1);
    // With two darts the side seam seems to pull back: at the waist it moves to the front.
    let shift = if two { 0.5 } else { 0.0 };
    let goals = [wide - 0.5 * side - shift - front, wide - 0.5 * side + shift - back];
    let slant = if m.shaped { SLANT } else { 0.0 };
    let deep = m.deep / 21.0;
    let fronts = if front > 0.05 { vec![Place { at: -FRONT.0, long: FRONT.1 * deep, wide: front, slant }] } else { vec![] };
    let backs = if two {
        let (one, other) = (0.6 * back, 0.4 * back);
        // The second one halfway between the first and the side.
        let edge = 6.0 + 0.5 * one;
        let second = 0.5 * (edge + goals[1] + one + other);
        vec![Place { at: 6.0, long: 14.0 * deep, wide: one, slant: 0.0 }, Place { at: second, long: 12.5 * deep, wide: other, slant }]
    } else if back > 0.0 {
        vec![Place { at: 0.5 * (goals[1] + back), long: 14.0 * deep, wide: back, slant: 0.0 }]
    } else {
        vec![]
    };
    let made = half(m, wide, goals[0], &fronts, m.raise)?;
    let long = length(&made.side);
    let raise = solved(m.raise - 1.2, m.raise + 1.2, |r| half(m, wide, goals[1], &backs, r).map_or(f64::NAN, |h| length(&h.side) - long));
    let behind = half(m, wide, goals[1], &backs, raise.ok_or(SkirtError::NoRoom)?)?;
    Ok(Block { front: made, back: behind, side, front_dart: front, back_darts: backs.iter().map(|b| b.wide).collect() })
}

/// One half, its waist as long as `goal` with its darts closed.
fn half(m: &BlockMeasures, wide: f64, goal: f64, darts: &[Place], raise: f64) -> Result<Half, SkirtError> {
    let hip = Point::new(wide, m.deep);
    let curve = |x: f64| {
        let top = Point::new(x, -raise);
        let out = Point::new(x + 0.55 * (wide - x), 0.3 * m.deep);
        Line { nodes: vec![Node::new(top, top, out), Node { smooth: true, ..Node::new(hip, hip - (0.0, 0.42 * m.deep), hip) }], closed: false }
    };
    let top = |x: f64| {
        let side = curve(x);
        let end = right(-super::leaves(&side));
        let level = bow(Point::ORIGIN, Vec2::new(1.0, 0.0), Point::new(x, -raise), end);
        let all: Vec<Dart> = darts
            .iter()
            .map(|d| {
                let middle = along(&level, if d.at < 0.0 { length(&level) + d.at - 0.5 * d.wide } else { d.at });
                let tip = middle + Vec2::new(d.slant, d.long);
                Dart { curved: m.shaped, ..Dart::to(middle, tip, d.wide) }
            })
            .collect();
        waist((Point::ORIGIN, Vec2::new(1.0, 0.0)), &all, (Point::new(x, -raise), end))
    };
    let most = wide + 6.0;
    let x = solved(0.3 * goal, most, |x| top(x).0.iter().map(length).sum::<f64>() - goal).ok_or(SkirtError::NoRoom)?;
    let (waist, legs) = top(x);
    if waist.iter().any(|l| last(l).x - first(l).x < 0.5) {
        return Err(SkirtError::NoRoom);
    }
    let low = Point::new(wide, m.long);
    let mut side = curve(x);
    side.nodes.push(Node::corner(low));
    let begin = if m.out < 0.0 { m.deep + BELOW } else { m.deep };
    let mut hem = Line::polyline([low, Point::new(0.0, m.long)]);
    if m.out.abs() > 1e-6 {
        side = swung(&side, m.long - begin, m.out)?.0;
        // Square to the side seam and to the centre.
        hem = bow(last(&side), right(super::arrives(&side)), Point::new(0.0, m.long), Vec2::new(-1.0, 0.0));
    }
    Ok(Half { waist, legs, side, hem, centre: Line::polyline([Point::new(0.0, m.long), Point::ORIGIN]) })
}
