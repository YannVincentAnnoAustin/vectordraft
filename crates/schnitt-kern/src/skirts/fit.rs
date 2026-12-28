//! Fitting a skirt to a figure, and changing its hem.

use kurbo::{Affine, Point, Vec2};

use super::waist::Dart;
use super::{Half, NEAR, SkirtError, arrives, bow, first, last, leaves, right};
use crate::made::curve::{along, chain, part, solved};
use crate::measure::length;
use crate::shape::{Line, Node};

/// What the figure is like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Figure {
    /// More length over the belly, and a smaller dart in front.
    Belly,
    /// More length over the seat, and deeper darts behind.
    Seat,
    /// The side seam rounder over the hip.
    FullHips,
    /// The side seam flatter.
    FlatHips,
    /// Too much length above the seat: the waist is lower behind.
    HollowBack,
    /// The waist is lower in front.
    LowFront,
    /// One hip is higher: more length at that side.
    HighHip,
}

/// `half`, the front or the back of a skirt, fitted by `by` (cm). None when it stays as it is. The waist
/// stays as long as it is.
pub fn fitted(half: &Half, front: bool, figure: Figure, by: f64) -> Result<Option<Half>, SkirtError> {
    let shares = match (figure, front) {
        (Figure::Belly, true) => (1.0, 0.5, 0.0),
        (Figure::Seat, false) => (1.0, -0.5, 0.0),
        (Figure::FullHips, _) => (0.0, 0.5, 0.0),
        (Figure::FlatHips, _) => (0.0, -0.5, 0.0),
        (Figure::HollowBack, false) | (Figure::LowFront, true) => (-1.0, 0.0, 0.0),
        (Figure::HighHip, _) => (0.0, 0.0, 1.0),
        _ => return Ok(None),
    };
    moved(half, by * shares.0, by * shares.1, by * shares.2).map(Some)
}

/// `half` with its waist `up` higher at the centre, its side seam `inwards` at the waist and longer by `more`
/// there. The darts take in what the waist needs to stay as long; without darts the side seam does.
fn moved(half: &Half, up: f64, inwards: f64, more: f64) -> Result<Half, SkirtError> {
    let (goal, long) = (half.sewn(), length(&half.side) + more);
    let [side_top, _] = half.sides();
    let top = half.top() - Vec2::new(0.0, up);
    let old = half.level();
    let side = |x: f64, y: f64| {
        let to = Point::new(side_top.x - x, side_top.y + y);
        let mut side = half.side.clone();
        if let Some(n) = side.nodes.first_mut() {
            let handle = if n.h_out == n.p { to } else { n.h_out + 0.6 * (to - n.p) };
            *n = Node::new(to, to, handle);
        }
        side
    };
    let edge = |x: f64| solved(-8.0, 8.0, |y| long - length(&side(x, y))).map(|y| side(x, y));
    let level = |side: &Line| {
        // The waist arrives at the side as square to it as it was.
        let turn = leaves(side).atan2() - leaves(&half.side).atan2();
        bow(top, leaves(&old), first(side), (Affine::rotate(turn) * arrives(&old).to_point()).to_vec2())
    };
    let centre = Line::polyline([first(&half.centre), top]);
    let base = |side: Line| Half { waist: vec![level(&side)], legs: vec![], side, hem: half.hem.clone(), centre: centre.clone() };
    let with_darts = || {
        let new = base(edge(inwards).ok_or(SkirtError::NoRoom)?);
        let again = |d: &Dart| {
            let middle = new.on_level(&Line::polyline([d.tip(), d.middle + d.up * 20.0]))?;
            Ok(Dart { width: d.width, ..Dart::to(middle, d.tip(), d.width) })
        };
        let darts = half.darts().iter().map(again).collect::<Result<Vec<_>, SkirtError>>()?;
        new.redarted_to(&darts, goal, top)
    };
    if !half.legs.is_empty() {
        return with_darts();
    }
    let x = solved(-6.0, 6.0, |x| edge(x).map_or(f64::NAN, |s| goal - length(&level(&s)))).ok_or(SkirtError::NoRoom)?;
    Ok(base(edge(x).ok_or(SkirtError::NoRoom)?))
}

/// How a new hem runs from the side seam to the centre.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hem {
    /// Square to both.
    Curved,
    /// Straight, so that it comes to a point at a seam that is longer.
    Straight,
}

/// `half` longer at the centre and at the side seam by `centre` and `side`, less than 0 shorter.
pub fn hemmed(half: &Half, centre: f64, side: f64, hem: Hem) -> Result<Half, SkirtError> {
    let (long, deep) = (length(&half.side), length(&half.centre));
    if side < 5.0 - long || centre < 5.0 - deep {
        return Err(SkirtError::NoRoom);
    }
    let seam = if side < -NEAR {
        part(&half.side, 0.0, long + side)
    } else if side > NEAR {
        let end = last(&half.side);
        chain(&[half.side.clone(), Line::polyline([end, end + arrives(&half.side) * side])])
    } else {
        half.side.clone()
    };
    let up = arrives(&half.centre);
    let low = first(&half.centre) - up * centre;
    let end = last(&seam);
    let edge = match hem {
        _ if centre.abs() < NEAR && side.abs() < NEAR && hem == Hem::Curved => half.hem.clone(),
        Hem::Straight => Line::polyline([end, low]),
        Hem::Curved => bow(end, right(arrives(&seam)), low, -right(up)),
    };
    Ok(Half { side: straightened(seam), hem: edge, centre: Line::polyline([low, half.top()]), ..half.clone() })
}

/// `line` without a point between two straight stretches that run on.
fn straightened(mut line: Line) -> Line {
    let needless = |line: &Line, i: usize| {
        let flat = |k: usize| line.segment(k).is_some_and(|s| s.p1 == s.p0 && s.p2 == s.p3);
        i > 0
            && flat(i - 1)
            && flat(i)
            && line
                .nodes
                .get(i - 1..=i + 1)
                .is_some_and(|w| matches!(w, [a, b, c] if (b.p - a.p).normalize().cross((c.p - b.p).normalize()).abs() < 1e-9))
    };
    while let Some(i) = (1..line.nodes.len().saturating_sub(1)).find(|i| needless(&line, *i)) {
        line.nodes.remove(i);
    }
    line
}

/// `half` longer by `by`, less than 0 shorter, its side seam `out` at the hem from `below` under the hip on.
/// The hip is `up` above the old hem.
pub fn lengthened(half: &Half, by: f64, out: f64, up: f64, below: f64) -> Result<Half, SkirtError> {
    let new = hemmed(half, by, by, Hem::Curved)?;
    if out.abs() < NEAR {
        return Ok(new);
    }
    let from = up + by - if out < 0.0 { below } else { 0.0 };
    let (side, _) = super::swung(&new.side, from.min(length(&new.side) - 1.0), out)?;
    let hem = bow(last(&side), right(arrives(&side)), along(&new.centre, 0.0), -right(arrives(&new.centre)));
    Ok(Half { side, hem, ..new })
}
