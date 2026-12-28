//! A yoke: the upper strip of a skirt with its darts closed, and the skirt below it. The strip is also what a
//! facing is.

use kurbo::{Affine, Point};

use super::{Half, SkirtError, arrives, bow, chain_over, first, last, leaves, right};
use crate::made::curve::{along, part, solved};
use crate::measure::{length, segment_length};
use crate::shape::{Line, backwards};
use crate::split::crossings;

/// What is left of a dart below the line is worth sewing from this width on (cm).
const LEAST: f64 = 0.6;

/// Part a skirt `centre` below the waist at the centre and `side` below it along the side seam. The first
/// half that comes back is the strip with its darts closed, the second one what is below, with what is left of
/// the darts there. Darts that end above the line, or little below it, end on it.
pub fn parted(half: &Half, centre: f64, side: f64) -> Result<(Half, Half), SkirtError> {
    let (deep, long) = (length(&half.centre), length(&half.side));
    if !(centre > 0.4 && side > 0.4 && centre < deep - 1.0 && side < long - 1.0) {
        return Err(SkirtError::NoRoom);
    }
    let mut legs = half.legs.clone();
    let low = half.top() + (last(&backwards(&half.centre)) - half.top()).normalize() * centre;
    let across = right(-leaves(&backwards(&half.centre)));
    // How far down each leg the line crosses it, and whether the dart ends on it.
    let mut at: Vec<f64> = legs.iter().map(|[a, _]| (0.5 * (centre + side)).min(length(a))).collect();
    let mut ends = vec![false; legs.len()];
    let mut by = turns(&legs, &at);
    let edge = |by: &[Affine]| {
        let end = by.last().copied().unwrap_or_default();
        let below = end * along(&half.side, side);
        let down = end * along(&half.side, side + 0.01) - below;
        // The line is square to both seams.
        bow(low, across, below, right(-down))
    };
    for _ in 0..60 {
        let line = edge(&by);
        let mut worst: f64 = 0.0;
        for (k, leg) in legs.iter_mut().enumerate() {
            let before = by.get(k).copied().unwrap_or_default();
            let (Some(now), Some(end)) = (at.get_mut(k), ends.get_mut(k)) else { continue };
            let one = leg.first().map(|l| l.turned(before)).unwrap_or_default();
            let hit = crossings(&one, &line).into_iter().next().filter(|_| !*end);
            let to = if let Some(p) = hit.filter(|p| p.distance(last(&one)) * super::mouth(leg) > LEAST * length(&one)) {
                distance_along(&one, p)
            } else {
                // The dart ends on the line: along its middle.
                *end = true;
                let [a, b] = &*leg;
                let middle = first(a).midpoint(last(b));
                let tip = last(a);
                let ray = Line::polyline([middle, middle + (tip - middle).normalize() * (deep + 20.0)]);
                let p = crossings(&ray.turned(before), &line).into_iter().next().ok_or(SkirtError::DartStays)?;
                let tip = before.inverse() * p;
                *leg = [Line::polyline([first(a), tip]), Line::polyline([tip, last(b)])];
                first(leg.first().unwrap_or(&one)).distance(tip)
            };
            worst = worst.max((to - *now).abs());
            *now = to;
        }
        by = turns(&legs, &at);
        if worst < 1e-10 {
            break;
        }
    }
    let line = edge(&by);
    // The line's stretches between the darts, each on the strip and, turned back, on the skirt below.
    let mut joints = vec![0.0];
    for (k, ([a, _], cm)) in legs.iter().zip(&at).enumerate() {
        let p = by.get(k).copied().unwrap_or_default() * along(a, *cm);
        joints.push(distance_along(&line, p));
    }
    joints.push(length(&line));
    let mut below = vec![];
    for (w, by) in joints.windows(2).zip(&by) {
        let (a, b) = (w.first().copied().unwrap_or(0.0), w.last().copied().unwrap_or(0.0));
        if b - a < 0.05 {
            return Err(SkirtError::NoRoom);
        }
        below.push(part(&line, a, b).turned(by.inverse()));
    }
    let end = by.last().copied().unwrap_or_default();
    let shut: Vec<Line> = half.waist.iter().zip(&by).map(|(l, by)| l.turned(*by)).collect();
    let strip = Half {
        waist: vec![chain_over(&shut)],
        legs: vec![],
        side: part(&half.side, 0.0, side).turned(end),
        hem: backwards(&line),
        centre: Line::polyline([low, half.top()]),
    };
    let rest = |(l, cm): (&Line, &f64)| part(l, *cm, length(l));
    let left = legs.iter().zip(&at).map(|([a, b], cm)| {
        // The second leg from the tip up to the line.
        [rest((a, cm)), backwards(&rest((&backwards(b), cm)))]
    });
    let left: Vec<[Line; 2]> = left.zip(&ends).zip(&legs).map(|((l, end), [a, _])| if *end { [point(last(a)), point(last(a))] } else { l }).collect();
    let under = Half {
        waist: below,
        legs: left,
        side: part(&half.side, side, long),
        hem: half.hem.clone(),
        centre: Line::polyline([first(&half.centre), low]),
    };
    Ok((strip, under.settled()))
}

/// The whole waist with its darts closed, as one line from the centre on.
pub(super) fn shut_waist(half: &Half) -> Line {
    let at: Vec<f64> = half.legs.iter().map(|[a, _]| length(a)).collect();
    let by = turns(&half.legs, &at);
    chain_over(&half.waist.iter().zip(&by).map(|(l, by)| l.turned(*by)).collect::<Vec<_>>())
}

fn point(p: Point) -> Line {
    Line::polyline([p, p])
}

fn distance_along(line: &Line, p: Point) -> f64 {
    line.nearest(p).map_or(0.0, |n| (0..n.seg).map(|k| segment_length(line, k)).sum::<f64>() + line.into_segment(&n))
}

/// How every stretch of the waist moves when the darts before it are closed as far down as `at`: the ends of
/// that part of both legs come to lie on each other.
fn turns(legs: &[[Line; 2]], at: &[f64]) -> Vec<Affine> {
    let mut out = vec![Affine::IDENTITY];
    for ([a, b], cm) in legs.iter().zip(at) {
        let (m, p) = (first(a), along(a, *cm));
        let (n, q) = (last(b), along(&backwards(b), *cm));
        let turn = Affine::rotate((p - m).atan2() - (q - n).atan2());
        let close = Affine::translate(m - turn * n) * turn;
        let before = out.last().copied().unwrap_or_default();
        out.push(before * close);
    }
    out
}

/// `half` without its darts: what they took away is taken off at the side seam instead, which stays as long
/// as it is, and so does the waist.
pub fn smoothed_away(half: &Half) -> Result<Half, SkirtError> {
    if half.legs.is_empty() {
        return Ok(half.clone());
    }
    let (goal, long) = (half.sewn(), length(&half.side));
    let [top, _] = half.sides();
    let level = half.level();
    let (start, end) = (leaves(&level), arrives(&level));
    let made = |x: f64, y: f64| {
        let to = Point::new(top.x - x, top.y + y);
        let mut side = half.side.clone();
        let by = to - top;
        if let Some(n) = side.nodes.first_mut() {
            (n.p, n.h_in, n.h_out) = (to, to, if n.h_out == n.p { to } else { n.h_out + 0.7 * by });
        }
        (bow(first(&level), start, to, end), side)
    };
    // How far up or down its end goes for the side seam to stay as long, and how far in for the waist.
    let high = |x: f64| solved(-6.0, 6.0, |y| long - length(&made(x, y).1));
    let miss = |x: f64| high(x).map_or(f64::NAN, |y| goal - length(&made(x, y).0));
    let x = solved(0.0, 2.0 * half.taken() + 1.0, miss).ok_or(SkirtError::NoRoom)?;
    let (waist, side) = made(x, high(x).ok_or(SkirtError::NoRoom)?);
    Ok(Half { waist: vec![waist], legs: vec![], side, ..half.clone() })
}
