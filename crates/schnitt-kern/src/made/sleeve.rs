//! A plain sleeve from typed measures, spread out flat, with an elbow dart or without one.

use kurbo::{Point, Vec2};

use super::curve::{bent, chain, closed, pt, straight};
use super::{Made, MadeError, Measure, Role, Set, cm, flag};
use crate::shape::{Line, Node};

pub(super) const MEASURES: &[Measure] = &[
    cm("across", "Armhole diameter, with ease", 11.5, 6.0, 25.0),
    cm("back", "Back height, with ease", 20.5, 10.0, 35.0),
    cm("long", "Length from the top of the cap", 60.0, 15.0, 90.0),
    cm("hem", "Width at the hem", 22.0, 10.0, 60.0),
    cm("wider", "Half the sleeve wider than the diameter by", 5.0, 2.0, 12.0),
    cm("less", "Upper arm narrower by", 0.5, 0.0, 3.0),
    cm("lower", "Cap lower than the back height by", 6.0, 2.0, 12.0),
    cm("elbow", "Taken in at the elbow on each side", 1.75, 0.0, 4.0),
    cm("drop", "Hem lower between the seams by", 0.5, 0.0, 3.0),
    flag("dart", "Dart from the hem to the elbow", true),
];

pub(super) fn make(set: &Set) -> Result<Vec<Made>, MadeError> {
    let across = set.get("across");
    let (wide, cap, long) = (across + set.get("wider"), set.get("back") - set.get("lower"), set.get("long"));
    let under = |x: f64| pt(x, cap);
    let front = under(-across / 3.0);
    let back = under(front.x + 2.0 * wide - set.get("less"));
    let elbow = 0.5 * (cap + long) - 1.0;
    if cap < 4.0 || elbow < cap + 1.0 {
        return Err(MadeError::NoRoom);
    }
    let (top, front_mark) = (pt(0.5 * wide + 1.0, 0.0), pt(0.0, cap - 0.25 * across));
    // The back of the cap runs along a slanting line, a little above it first and below it at its end.
    let high = pt(wide, 0.25 * across + 0.5);
    let slant = (back - high).normalize();
    let out = Vec2::new(slant.y, -slant.x);
    let third = high.distance(back) / 3.0;
    let back_mark = high + slant * third + out * 0.5;
    let rise = (pt(0.5 * top.x, 0.0) - front_mark).normalize();
    let level = Vec2::new(1.0, 0.0);
    let cap_line = chain(&[
        bent(front, level * (0.55 * (front_mark.x - front.x)), front_mark, rise * (0.4 * front.distance(front_mark))),
        bent(front_mark, rise * (0.45 * front_mark.distance(top)), top, level * (0.45 * top.x)),
        bent(top, level * (0.45 * (back_mark.x - top.x)), back_mark, slant * (0.35 * top.distance(back_mark))),
        bent(back_mark, slant * (0.9 * third), back, level * (0.9 * third)),
    ]);
    let cap_line = smooth_inside(cap_line);

    // The seams, mirror images of each other.
    let taken = set.get("elbow");
    let slope = taken / (elbow - cap);
    let measured = (back.x - front.x) - 2.0 * slope * (long - cap);
    let wanted = set.get("hem");
    let over = measured - wanted;
    let dart = set.on("dart") && over > 0.5;
    // Without a dart the seams come in, or go out, to the width that is wanted.
    let shift = if dart { 0.0 } else { 0.5 * over };
    let hem = |side: f64, x: f64| pt(x + side * (slope * (long - cap) + shift), long);
    let (left, right) = (hem(1.0, front.x), hem(-1.0, back.x));
    if right.x - left.x < 4.0 {
        return Err(MadeError::NoRoom);
    }
    let seam = |a: Point, side: f64, low: Point| Line { nodes: [a, pt(a.x + side * taken, elbow), low].map(Node::corner).to_vec(), closed: false };
    let mut parts = vec![cap_line.clone(), seam(back, -1.0, right)];
    let drop = Vec2::new(0.0, set.get("drop"));
    let curve = |a: Point, b: Point, low: Vec2| {
        let v = (b - a) / 3.0;
        bent(a, v + low, b, v - low)
    };
    let tip = pt(wide.min(right.x - 0.5 * over - 1.0), elbow);
    let mut notches = vec![front_mark, top, back_mark];
    if dart {
        let (one, two) = (pt(tip.x + 0.5 * over, long) + drop, pt(tip.x - 0.5 * over, long) + drop);
        if two.x < left.x + 1.0 {
            return Err(MadeError::NoRoom);
        }
        parts.extend([curve(right, one, Vec2::ZERO), Line::polyline([one, tip, two]), curve(two, left, Vec2::ZERO)]);
        notches.extend([one, two]);
    } else {
        parts.push(curve(right, left, drop * (4.0 / 3.0)));
    }
    let up = seam(front, 1.0, left);
    parts.push(crate::shape::backwards(&up));
    let mut made = Made::new("Sleeve", closed(&parts), 2);
    let on_seam = |a: Point, side: f64| pt(a.x + side * taken, elbow);
    notches.extend([on_seam(front, 1.0), on_seam(back, -1.0)]);
    made.notches = notches;
    made.lines.push((straight(front, back), Role::Kept));
    made = made.grained_between(pt(top.x, 0.3 * long), pt(top.x, 0.85 * long));
    made.sewn = vec![cap_line];
    Ok(vec![made])
}

/// The points between the ends run through without a corner.
fn smooth_inside(mut line: Line) -> Line {
    let last = line.nodes.len().saturating_sub(1);
    for n in line.nodes.iter_mut().take(last).skip(1) {
        n.smooth = true;
    }
    line
}
