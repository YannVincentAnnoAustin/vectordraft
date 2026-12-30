//! Collars that lie on the front: one that ends in a hanging flounce on one side, and one that is the point of a
//! loose yoke.

use kurbo::{Affine, Point, Vec2};

use super::common::{
    Halves, Res, above, between, drawn, facing_fields, flow, lower_back, lower_front, necks_asked, no_room, opened, part, stretch, swelling, told,
    up_from, way_at, whole, wider,
};
use super::folded::{Fold, begin, facing, front_change, overlap, put};
use crate::book::{Field, Kind, Look, Outcome, Part, Unit, Work};
use crate::collar::curve::{along, arc, ends, first, joined, last, left, line, long, ring, round, solve, straight};
use crate::collar::neck::Body;
use crate::collar::{self, CollarError, Mark, What};
use crate::facing::comes_from;
use crate::measure::{seam_line, seams};
use crate::shape::{Line, SAME, backwards};

pub fn kinds() -> Vec<Kind> {
    let [width, shoulder] = facing_fields();
    vec![
        Kind {
            key: "flounceCollar",
            label: "Collar with a Flounce on One Side",
            chapter: "Collars Drawn on the Front",
            about: "A round flat collar; on the right side it goes on down the front edge as a flounce laid in three folds.",
            asks: necks_asked(),
            fields: vec![
                Field::cm("fall", "Collar Height", 4.0, 1.0, 15.0),
                Field::cm("front", "Width at the Front Edge", 6.0, 1.0, 20.0),
                overlap(1.25),
                Field::cm("beside", "First Fold Ends Past the Edge by", 2.0, 0.5, 15.0),
                Field::cm("along", "Next Fold Begins Along the Neck at", 3.5, 1.0, 10.0),
                Field::cm("level", "It Ends Below the Neck", 17.5, 5.0, 40.0),
                Field::cm("inside", "And Behind the Centre Front by", 5.0, 0.5, 15.0),
                Field::cm("lower", "Last Fold Ends Lower by", 8.0, 1.0, 25.0),
                Field::cm("out", "And Past the Edge by", 3.5, 0.5, 15.0),
                Field::cm("last", "Edge Goes On Below It by", 4.0, 0.0, 15.0),
                wider(1.5),
                lower_front(2.5),
                lower_back(0.7),
            ],
        },
        Kind {
            key: "yokeCollar",
            label: "Yoke with a Collar Cut in One",
            chapter: "Collars Cut in One",
            about: "A loose yoke on the front whose point is the collar of a lapel; behind there is only a standing collar.",
            asks: necks_asked(),
            fields: vec![
                Field::tick("facing", "Facing", true),
                begin(26.0),
                overlap(1.3),
                Field::cm("stand", "Shoulder Goes On to the Fold by", 2.8, 0.5, 8.0),
                Field::cm("width", "Width of the Lapel", 7.0, 2.0, 20.0),
                Field::cm("depth", "Lapel's Corner Below the Neck", 5.0, 0.0, 20.0),
                Field::cm("notch", "Lapel's Upper Edge", 4.0, 0.5, 15.0),
                Field::cm("armhole", "Yoke Goes Down the Armhole by", 4.0, 0.5, 20.0),
                Field::cm("height", "Height at the Centre Back", 3.0, 0.5, 10.0),
                Field::cm("rise", "Raise the Standing Collar at the Shoulder by", 0.8, 0.0, 4.0),
                wider(0.8),
                lower_back(0.5),
                width,
                shoulder,
            ],
        },
    ]
}

/// The outer edge of a flat collar beside `neck`, which begins at the centre: `front` wide there and `fall` wide on
/// the shoulder.
fn flat(body: &Body, neck: &Line, [front, fall]: [f64; 2]) -> Res<Line> {
    let whole = long(neck);
    let end = body.on_shoulder(fall).map_err(told)?;
    let upto = 0.7 * whole;
    let most = swelling(neck, [0.0, upto], 4, |cm| -(front + (fall - front) * cm / whole))?;
    let (p, d) = (last(&most).ok_or_else(no_room)?, ends(&most).ok_or_else(no_room)?.1);
    let comes = ends(neck).ok_or_else(no_room)?.1;
    Ok(joined(&[&most, &line([arc(p, d, end, comes)])]))
}

pub fn flounce(w: &Work<'_>) -> Res<Outcome> {
    let mut h = Halves::of(w)?;
    let mut out = h.told();
    let over = w.get("overlap");
    let (neck, low) = (h.body.neck(), h.body.low_point());
    let leaves = ends(&neck).ok_or_else(no_room)?.0;
    if leaves.x < 0.5 {
        return Err("The neck has to begin level at the centre front".into());
    }
    let n0 = Point::ZERO - over / leaves.x * leaves;
    let sewn = joined(&[&line([straight(n0, Point::ZERO)]), &neck]);
    let outer = flat(&h.body, &sewn, [w.get("front"), w.get("fall")])?;
    let edge = first(&outer).ok_or_else(no_room)?;
    let shoulder = h.body.stretch(h.body.shoulder_point(), h.body.shoulder_end().map_err(told)?).map_err(told)?;
    let shoulder = stretch(&shoulder, 0.0, w.get("fall"))?;

    // The left side ends at the front edge.
    let mut plain = collar::Part::new(What::Collar, ring(&[&sewn, &shoulder, &backwards(&outer)]), sewn.clone());
    let end = h.body.shoulder_point();
    plain.grain = Vec2::new(0.0, -1.0);
    plain.notches = vec![(Mark::CentreFront, Point::ZERO), (Mark::Shoulder, end)];

    // The right side as it lies folded: every layer goes on from the one before it at a fold.
    let level = w.get("level");
    let out_at = |past: f64, y: f64| Point::new(-over - past, y);
    let n3 = along(&sewn, w.get("along")).ok_or_else(no_room)?;
    let p1 = edge + w.get("beside") * -ends(&outer).ok_or_else(no_room)?.0;
    let p2 = Point::new(w.get("inside"), level);
    let p3 = out_at(w.get("out"), level + w.get("lower"));
    let p4 = out_at(0.0, p3.y + w.get("last"));
    if p4.y > low.y || p2.y < p1.y + 2.0 || w.get("along") > 0.6 * long(&sewn) {
        return Err(no_room());
    }
    let onto = |a: Point, b: Point| Affine::reflect(a, b - a);
    let second = onto(n0, p1);
    let third = second * onto(n3, p2);
    let fourth = third * onto(n0, p3);
    let top = stretch(&sewn, 0.0, w.get("along"))?;
    let upper = joined(&[&backwards(&sewn), &top.turned(second), &backwards(&top).turned(third)]);
    // Its outer edge leaves the flat collar where it runs towards the end of the second fold, and passes the others.
    let outward = backwards(&outer);
    let through = [second * p2, third * p3, fourth * p4];
    let whole_edge = long(&outward);
    let aims = |cm: f64| way_at(&outward, cm).ok().zip(along(&outward, cm)).map_or(f64::NAN, |(d, p)| (through[0] - p).cross(d));
    let leaving = solve((0.0, whole_edge), aims).unwrap_or(whole_edge);
    let kept = stretch(&outward, 0.0, leaving)?;
    let from = last(&kept).ok_or_else(no_room)?;
    let bow = |a: Point, b: Point, c: Point| (b - a).normalize() + (c - b).normalize();
    let mut lower = vec![(from, way_at(&outward, leaving)?), (through[0], bow(from, through[0], through[1]))];
    if through[1].distance(through[2]) > SAME {
        lower.push((through[1], bow(through[0], through[1], through[2])));
    }
    lower.push((through[2], through[2] - if lower.len() > 2 { through[1] } else { through[0] }));
    let lower = flow(&lower);
    let edge_line = between(fourth * n0, fourth * p4);
    let outline = ring(&[&upper, &edge_line, &backwards(&lower), &backwards(&kept), &backwards(&shoulder)]);
    let mirror = Affine::new([-1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    let mut right = collar::Part::new(What::Collar, outline, sewn.clone());
    right.grain = Vec2::new(0.0, -1.0);
    right.notches = vec![(Mark::CentreFront, Point::ZERO), (Mark::Shoulder, end), (Mark::Match, second * n3), (Mark::Match, third * n0)];
    let mut right = part(right);
    for (a, b) in [(n0, p1), (second * n3, second * p2), (third * n0, third * p3)] {
        right.lines.push(drawn(between(a, b), "Umbruch", Look::Fold));
    }

    // Behind it is the same flat collar in one piece.
    let back = h.behind.neck();
    let behind_outer = flat(&h.behind, &back, [w.get("fall"), w.get("fall")])?;
    let side = h.behind.stretch(h.behind.shoulder_point(), h.behind.shoulder_end().map_err(told)?).map_err(told)?;
    let side = stretch(&side, 0.0, w.get("fall"))?;
    let mut behind = collar::Part::new(What::Collar, ring(&[&back, &side, &backwards(&behind_outer)]), back.clone())
        .centred(Point::ZERO, first(&behind_outer).ok_or_else(no_room)?);
    behind.notches.push((Mark::Shoulder, h.behind.shoulder_point()));
    let named = |mut p: Part, name: &str| {
        (p.name, p.count) = (name.into(), 1);
        p
    };
    let parts = vec![named(part(plain), "Kragen links"), named(right, "Kragen rechts").turned(mirror), named(part(behind), "Kragen hinten")];

    let sum = over / leaves.x + h.necks()[0];
    if over > 0.0 {
        h.body.rebuild(over, &sewn, 0).map_err(told)?;
    }
    out.say("Neck of the front with overlap", sum, Unit::Cm);
    out.say("Collar at the front neck", long(&sewn), Unit::Cm);
    out.say("Flounce's edge along the front edge", long(&edge_line), Unit::Cm);
    out.say("Shoulder of the collar, front", long(&shoulder), Unit::Cm);
    out.say("Shoulder of the collar, back", long(&side), Unit::Cm);
    let mut change = super::super::change(h.front_number(), h.front(&sewn));
    let at = h.body.frame;
    change.lines.push(drawn(between(Point::ZERO, Point::new(0.0, low.y)).turned(at), "Vordere Mitte", Look::Plain));
    change.notches.push(at * out_at(0.0, n0.y + long(&edge_line)));
    out.changes.push(change);
    out.changes.extend(h.back_change());
    out.parts = above(w, parts);
    out.notes.push("Lay the folds of the right side one on the other and sew its straight edge into the right front edge");
    whole(out)
}

/// A standing collar for the back alone: `sewn` is as long as its neck, `high` is its height at the centre back and
/// at the shoulder, where it is raised by `rise`.
/// Its upper edge is opened by `open` in the middle.
pub fn behind_only(neck: f64, high: [f64; 2], rise: f64, open: f64) -> Res<(Part, Line)> {
    let seam = |x: f64| line([round(Point::ZERO, Point::new(-0.5 * x, 0.0), Point::new(-x, -rise))]);
    let x = solve((0.5 * neck, neck + 0.01), |x| long(&seam(x)) - neck).ok_or_else(|| told(CollarError::NoLength))?;
    let sewn = seam(x);
    let (end, on) = last(&sewn).zip(ends(&sewn)).map(|(p, e)| (p, e.1)).ok_or_else(no_room)?;
    let (top, corner) = (Point::new(0.0, -high[0]), end + high[1] * up_from(on));
    let upper = line([arc(corner, -on, top, Vec2::new(1.0, 0.0))]);
    let [turned, upper] = opened([&backwards(&sewn), &upper], &[0.5 * long(&upper)], open, long(&sewn))?;
    let sewn = backwards(&turned);
    let (low, top) = first(&sewn).zip(last(&upper)).ok_or_else(no_room)?;
    let outline = ring(&[&sewn, &between(end, corner), &upper]);
    let mut made = part(collar::Part::new(What::Collar, outline, sewn.clone()).centred(low, top));
    made.name = "Stehkragen hinten".into();
    Ok((made, sewn))
}

pub fn yoke(w: &Work<'_>) -> Res<Outcome> {
    let mut h = Halves::of(w)?;
    let mut out = h.told();
    if h.body.has_shoulder_dart() {
        return Err(told(CollarError::DartInShoulder));
    }
    let back = h.necks_behind();
    let fold = Fold::of(&h)?;
    let (z, up, low) = (fold.z, fold.up, h.body.low_point());
    let (neck, a) = (h.body.neck(), h.body.shoulder_point());
    let g = fold.at_neck(&neck)?;
    let rest = stretch(&neck, super::common::far(&neck, g), long(&neck))?;
    let right = -left(up);
    let tip = g - w.get("depth") * up + w.get("width") * right;
    if (g - z).dot(up) < w.get("depth") + 2.0 || w.get("notch") > g.distance(tip) - 0.5 {
        return Err(no_room());
    }
    let notch = tip + w.get("notch") * (g - tip).normalize();
    let all = seams(&h.body.outline);
    let at = |p: Point| all.iter().find(|s| s.start.distance(p) < SAME).map(|s| seam_line(&h.body.outline, s)).ok_or_else(no_room);
    let shoulder = at(a)?;
    let arm = at(last(&shoulder).ok_or_else(no_room)?)?;
    if long(&arm) < w.get("armhole") + 1.0 {
        return Err(no_room());
    }
    let arm = stretch(&arm, 0.0, w.get("armhole"))?;
    let below = last(&arm).ok_or_else(no_room)?;
    let outline = ring(&[&between(fold.over, a), &shoulder, &arm, &between(below, notch), &between(notch, g), &between(g, fold.over)]);
    let mut yoke = collar::Part::new(What::Collar, outline, rest.clone());
    yoke.grain = Vec2::new(0.0, -1.0);
    yoke.notches = vec![(Mark::Shoulder, a), (Mark::Match, g)];
    let mut yoke = part(yoke.turned(h.body.frame));
    (yoke.name, yoke.count) = ("Passe mit Kragen".into(), 2);
    yoke.lines.push(drawn(rest.turned(h.body.frame), "Halslochnaht", Look::Help));
    yoke.lines.push(drawn(between(g, fold.over).turned(h.body.frame), "Kragenbruch", Look::Fold));
    if let Some((t, given)) = w.taken(0) {
        yoke.from = Some((t.piece, comes_from(&yoke.outline, &given.piece.outline)));
    }

    // The lapel unfolds; its upper edge leads to the neck, where the fold crosses that.
    let open = Affine::reflect(z, up) * tip;
    let there = h.body.on_shoulder(w.get("facingShoulder")).map_err(told)?;
    h.body.rebuild(w.get("overlap"), &joined(&[&between(z, open), &between(open, g), &rest]), 1).map_err(told)?;
    let mut parts = vec![yoke];
    if w.on("facing") {
        parts.push(part(facing(&h, &h.body, there, z, &rest)?.turned(h.body.frame)));
    }
    let end = fold.over.distance(a);
    let (stand, sewn) = behind_only(back, [w.get("height"), end], w.get("rise"), 0.0)?;
    parts.extend(above(w, vec![stand]));
    out.say("Standing collar's seam behind", long(&sewn), Unit::Cm);
    out.say("Shoulder that goes on beside the neck, and end of the standing collar", end, Unit::Cm);
    let mut change = front_change(&h, &rest, &between(z, g), between(fold.at_centre(), Point::new(0.0, low.y)));
    let marks = [between(g, Affine::reflect(z, up) * notch), between(below, below + (notch - below).normalize())];
    change.lines.push(drawn(marks[0].turned(h.body.frame), "Spiegelnaht", Look::Plain));
    change.lines.push(drawn(marks[1].turned(h.body.frame), "Passe", Look::Plain));
    put(&mut out, &h, change, parts);
    out.notes.push("Cut the yoke four times or line it; sew it to the lapel's upper edge and the neck and leave it loose below");
    whole(out)
}
