//! Flounces: rings, halves of rings and a spiral whose inner edge is as long as a seam.

use std::f64::consts::{PI, TAU};

use kurbo::{Point, Vec2};

use super::curve::{along, arc, at_shares, chain, closed, drawn, pt, solved, straight};
use super::{Input, Kind, Made, MadeError, Measure, Need, Set, cm, count, factor, joins};
use crate::measure::length;
use crate::shape::backwards;

pub(super) const NEEDS: &[Need] = &[Need::Lengths("The seam the flounce is sewn to")];

const LENGTH: Measure = cm("length", "Length of the seam", 100.0, 1.0, 2000.0);
const WIDTH: Measure = cm("width", "Width of the flounce", 15.0, 1.0, 100.0);
const FULL: Measure = factor("gather", "Gathering", 1.0, 1.0, 4.0);

pub(super) const CIRCLE: &[Measure] = &[LENGTH, WIDTH, FULL, count("pieces", "Number of rings", 1.0, 1.0, 20.0)];
pub(super) const HALF: &[Measure] = &[LENGTH, WIDTH, FULL, count("pieces", "Number of half rings", 2.0, 1.0, 20.0)];
pub(super) const SPIRAL: &[Measure] =
    &[LENGTH, WIDTH, FULL, cm("inner", "Radius at the inner end", 8.0, 2.0, 60.0), cm("gap", "Space between the turns", 2.0, 0.0, 10.0)];

/// Rings, or halves of rings, that together are as long at their inner edge as the seam.
pub(super) fn ring(set: &Set, input: &Input) -> Result<Vec<Made>, MadeError> {
    let long = set.length(input)? * set.get("gather");
    let (pieces, width) = (set.count("pieces"), set.get("width"));
    let turn = if set.kind == Kind::FlounceHalf { PI } else { TAU };
    let r = long / pieces as f64 / turn;
    // The middle of the piece points down; a half ring has its ends level.
    let (from, to) = (0.5 * PI + 0.5 * turn, 0.5 * PI - 0.5 * turn);
    let (inner, outer) = (arc(Point::ORIGIN, r, from, to), arc(Point::ORIGIN, r + width, to, from));
    let ends = |a: f64, r: f64| (r * Vec2::from_angle(a)).to_point();
    let outline = closed(&[inner.clone(), straight(ends(to, r), ends(to, r + width)), outer, straight(ends(from, r + width), ends(from, r))]);
    let all = joins(input);
    let one = |i: usize| {
        let shares: Vec<f64> = all.iter().map(|s| s * pieces as f64 - i as f64).filter(|s| *s > 1e-6 && *s < 1.0 - 1e-6).collect();
        let mut made = Made::new("Flounce", outline.clone(), 1).grained_between(pt(0.0, r + 0.15 * width), pt(0.0, r + 0.85 * width));
        made.notches = at_shares(&inner, if shares.is_empty() { &[0.5] } else { &shares });
        made.sewn = vec![inner.clone()];
        made.number = i + 1;
        made
    };
    let mut made: Vec<Made> = (0..pieces).map(one).collect();
    // Pieces that are alike are one that is cut several times.
    let alike = made
        .windows(2)
        .all(|w| matches!(w, [a, b] if a.notches.iter().zip(&b.notches).all(|(p, q)| p.distance(*q) < 1e-6) && a.notches.len() == b.notches.len()));
    if alike {
        made.truncate(1);
        if let Some(m) = made.first_mut() {
            (m.number, m.cutting.count) = (0, pieces);
        }
    }
    Ok(made)
}

/// One long strip wound around itself.
pub(super) fn spiral(set: &Set, input: &Input) -> Result<Vec<Made>, MadeError> {
    let long = set.length(input)? * set.get("gather");
    let (width, start) = (set.get("width"), set.get("inner"));
    // How much the radius grows per radian: a turn has to clear the one before it, square to the strip.
    let pitch = width + set.get("gap");
    let grows = solved(0.0, 20.0 * pitch, |b| TAU * b * start / start.hypot(b) - pitch).ok_or(MadeError::NoRoom)?;
    let place = |a: f64| {
        let (r, u) = (start + grows * a, Vec2::from_angle(a));
        (r, r * u, grows * u + r * Vec2::new(-u.y, u.x))
    };
    let inside = |a: f64| {
        let (_, p, v) = place(a);
        (p.to_point(), v)
    };
    let outside = |a: f64| {
        let (r, p, v) = place(a);
        let speed = v.hypot();
        let bend = (r * r + 2.0 * grows * grows) / speed.powi(3);
        (p.to_point() + width * Vec2::new(v.y, -v.x) / speed, v * (1.0 + width * bend))
    };
    let steps = |a: f64| (a / 0.15).ceil().max(1.0) as usize;
    let inner = |a: f64| drawn(0.0, a, steps(a), 1.0 / 3.0, inside);
    let whole = solved(0.0, long / start, |a| length(&inner(a)) - long).ok_or(MadeError::NoRoom)?;
    if whole > 40.0 * TAU {
        return Err(MadeError::NoRoom);
    }
    let edge = inner(whole);
    let outer = backwards(&drawn(0.0, whole, steps(whole), 1.0 / 3.0, outside));
    let end = |a: f64| straight(inside(a).0, outside(a).0);
    let outline = closed(&[edge.clone(), end(whole), outer, backwards(&end(0.0))]);
    let mut made = Made::new("Flounce", outline, 1);
    let shares = joins(input);
    made.notches = at_shares(&edge, &shares);
    // The grain runs across the strip in its middle.
    let middle = along(&edge, 0.5 * long);
    let a = solved(0.0, whole, |a| length(&inner(a)) - 0.5 * long).unwrap_or(0.0);
    let (p, q) = (middle, outside(a).0);
    made = made.grained_between(p.lerp(q, 0.15), p.lerp(q, 0.85));
    made.sewn = vec![chain(&[edge])];
    Ok(vec![made])
}
