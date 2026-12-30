//! A front in two that looks like one with a lapel: its middle ends in the lapel's edge, a yoke with a standing
//! collar in the collar's, and both lie loose over the side of the front.

use kurbo::{CubicBez, Point, Vec2};

use super::super::more::common::{
    Halves, Res, above, between, drawn, facing_fields, lower_back, necks_asked, no_room, part, stretch, told, whole, wider,
};
use super::super::more::folded::{begin, facing, overlap};
use super::super::more::fronts::behind_only;
use super::CHAPTER;
use super::drawn::{Cut, Plan, cloth, front_piece};
use crate::book::details::draw::cut;
use crate::book::{Change, Field, Kind, Look, Outcome, Part, Unit, Work};
use crate::collar::curve::{joined, last, left, line, long, ring, straight, way};
use crate::shape::{Line, Piece, backwards, inside};
use crate::split::{crossings, split};

pub fn kinds() -> Vec<Kind> {
    let [width, shoulder] = facing_fields();
    vec![Kind {
        key: "mockLapel",
        label: "Mock Lapel on a Divided Front",
        chapter: CHAPTER,
        about: "The front's middle and its yoke end in loose edges like a lapel and a collar; behind there is a standing collar.",
        asks: necks_asked(),
        fields: vec![
            begin(34.0),
            overlap(2.0),
            Field::cm("stand", "Shoulder Goes On by", 2.8, 0.5, 8.0),
            Field::cm("width", "Width of the Lapel", 9.5, 2.0, 20.0),
            Field::cm("gorge", "Collar Seam Below the Shoulder", 7.0, 1.0, 40.0),
            Field::cm("down", "Width Measured Below the Collar's Seam", 5.0, 0.0, 20.0),
            Field::cm("rise", "Lapel's Corner Points Up by", 2.0, 0.0, 15.0),
            Field::cm("notch", "Lapel's Upper Edge", 4.5, 0.5, 20.0),
            Field::cm("front", "Collar's Front Edge", 4.0, 0.5, 20.0),
            Field::number("angle", "Angle Between Lapel and Collar", Unit::Degrees, 45.0, 5.0, 120.0),
            Field::cm("fall", "Collar on the Shoulder", 4.0, 1.0, 12.0),
            Field::cm("beside", "Seam Below the Lapel Beside the Centre Front", 8.0, 2.0, 30.0),
            Field::cm("open", "Lapel's Edge Is Loose down to", 27.0, 5.0, 80.0),
            Field::cm("strip", "Width of the Strips Behind the Loose Edges", 1.5, 0.5, 5.0),
            Field::cm("height", "Height at the Centre Back", 3.0, 0.5, 10.0),
            Field::cm("raise", "Raise the Standing Collar at the Shoulder by", 0.8, 0.0, 4.0),
            wider(0.8),
            lower_back(0.5),
            Field { with: None, ..width },
            Field { with: None, ..shoulder },
        ],
    }]
}

/// Where the straight line through `a` along `u` meets that through `b` along `v`.
fn meet((a, u): (Point, Vec2), (b, v): (Point, Vec2)) -> Res<Point> {
    let across = u.cross(v);
    if across.abs() < 0.05 { Err(no_room()) } else { Ok(a + (b - a).cross(v) / across * u) }
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let mut h = Halves::of(w)?;
    let mut out = h.told();
    let behind = h.necks_behind();
    let plan = Plan::new(&h.body, Cut::of(w))?;
    let (a, low, frame) = (h.body.shoulder_point(), h.body.low_point(), h.body.frame);
    let shoulder = h.body.stretch(a, h.body.shoulder_end().map_err(told)?).map_err(told)?;
    let there = h.body.on_shoulder(w.get("facingShoulder")).map_err(told)?;

    // The front with a straight edge up to the shoulder, which goes on for the standing collar.
    let sewn = between(plan.over, a);
    h.body.rebuild(w.get("overlap"), &joined(&[&between(plan.z, plan.over), &sewn]), 1).map_err(told)?;
    let faced = part(facing(&h, &h.body, there, plan.z, &sewn)?.turned(frame));
    let base: Change = super::super::change(h.front_number(), h.front(&sewn));

    // The loose edges: down along the collar, into the notch, and along the lapel to the seam below.
    let fall = w.get("fall");
    if long(&shoulder) < fall + 2.0 {
        return Err("The shoulder is too short for this collar".into());
    }
    let start = last(&stretch(&shoulder, 0.0, fall)?).ok_or_else(no_room)?;
    let (corner, parts, tip) = (plan.corner, plan.parts, plan.tip);
    let down = Vec2::new(0.0, 1.0);
    let ends = Point::new(w.get("beside"), w.get("open"));
    if ends.y < tip.y + 3.0 || ends.y > low.y - 3.0 {
        return Err("The lapel's loose edge must end between its corner and the hem".into());
    }
    if corner.y < start.y + 2.0 || parts.x < ends.x.min(tip.x) - 12.0 || tip.x < parts.x {
        return Err(no_room());
    }
    let chord = tip.distance(ends);
    // Straight at first, then into the seam.
    let edge = CubicBez::new(tip, tip + 0.35 * chord * (plan.z - tip).normalize(), ends - 0.35 * chord * down, ends);
    let hem = crossings(&between(ends + 0.5 * down, ends + 200.0 * down), &h.body.outline);
    let hem = hem.into_iter().min_by(|p, q| p.y.total_cmp(&q.y)).ok_or_else(no_room)?;
    let below = straight(ends, hem);
    let loose = line([straight(start, corner), straight(corner, parts), straight(parts, tip), edge]);

    // The side goes under them by the strips that face them, down to where the seam begins.
    let wide = w.get("strip");
    let side_of = |p: Point, q: Point| {
        let u = (q - p).normalize();
        (p - wide * left(u), u)
    };
    let edge_starts = (edge.p1 - edge.p0).normalize();
    let (e1, e2, e3) = (side_of(start, corner), side_of(corner, parts), side_of(parts, tip));
    let e4 = (tip - wide * left(edge_starts), edge_starts);
    let (in_corner, in_parts, in_tip) = (meet(e1, e2)?, meet(e2, e3)?, meet(e3, e4)?);
    let long_way = between(in_corner - 60.0 * e1.1, in_corner);
    let in_start = crossings(&long_way, &shoulder).first().copied().ok_or("The strips are wider than the collar on the shoulder")?;
    let shift = in_tip - tip;
    let in_edge = CubicBez::new(in_tip, edge.p1 + shift, edge.p2 + 0.25 * shift, ends);
    let under = line([straight(in_start, in_corner), straight(in_corner, in_parts), straight(in_parts, in_tip), in_edge]);
    if in_edge.p0.distance(in_edge.p3) < 2.0 || (in_tip - in_parts).dot(e3.1) < 0.3 || (in_parts - in_corner).dot(e2.1) < 0.3 {
        return Err("The strips are too wide for the notch".into());
    }

    let body = Piece { outline: h.body.outline.clone(), inner: vec![] };
    let region = body.outline.to_path();
    if ![corner, parts, tip, in_tip].iter().all(|p| inside(&region, *p)) {
        return Err("The lapel does not lie on the front: make it narrower".into());
    }
    let seam = line([below]);
    let of = |dividing: &Line, with: Point| -> Res<Line> {
        let [a, b] = split(&body, dividing, 0.05).map_err(told)?.map(|h| h.piece.outline);
        Ok(if a.nodes.iter().any(|n| n.p.distance(with) < 1e-3) { a } else { b })
    };
    let middle = of(&joined(&[&loose, &seam]), plan.z)?;
    let side = of(&joined(&[&under, &seam]), last(&shoulder).ok_or_else(no_room)?)?;
    let gorge = between(plan.crosses, parts);
    let two = split(&Piece { outline: middle, inner: vec![] }, &gorge, 0.05).map_err(told)?.map(|h| h.piece.outline);
    let [one, other] = two;
    let (yoke, middle) = if one.nodes.iter().any(|n| n.p.distance(a) < 1e-3) { (one, other) } else { (other, one) };

    let turn = |l: &Line| l.turned(frame);
    let centre = [drawn(turn(&between(plan.at_centre(), Point::new(0.0, low.y))), "Vordere Mitte", Look::Plain)];
    for (outline, name) in [(middle, "Vorderteil Mitte"), (yoke, "Passe mit Stehkragen"), (side, "Vorderteil Seite")] {
        let mut p = front_piece(w, &base, turn(&outline), name)?;
        p.lines.extend(cloth(&centre, &p.outline));
        if name == "Vorderteil Seite" {
            p.lines.extend(cloth(&[drawn(turn(&loose), "Lose Kante", Look::Help)], &p.outline));
        }
        p.notches.push(frame * if name == "Passe mit Stehkragen" { a } else { ends });
        out.parts.push(p);
    }
    let grain = way(frame, down);
    let strip = |outer: Line, inner: Line, name: &str| {
        let p = Part { count: 2, ..Part::new(name, turn(&ring(&[&outer, &backwards(&inner)]))) };
        cut(p, 2, grain)
    };
    let two = |a: CubicBez, b: CubicBez| line([a, b]);
    out.parts.push(strip(two(straight(parts, tip), edge), two(straight(in_parts, in_tip), in_edge), "Besatz Revers"));
    let collar = [two(straight(start, corner), straight(corner, parts)), two(straight(in_start, in_corner), straight(in_corner, in_parts))];
    let [outer, inner] = collar;
    out.parts.push(strip(outer, inner, "Besatz Kragen"));
    out.parts.push(faced);
    let end = plan.over.distance(a);
    let (stand, sewn_behind) = behind_only(behind, [w.get("height"), end], w.get("raise"), 0.0)?;
    out.parts.extend(above(w, vec![stand]));

    out.say("Seam between the yoke and the middle", long(&gorge), Unit::Cm);
    out.say("Inner edges of the strips, sewn to the side", long(&under), Unit::Cm);
    out.say("Seam below the lapel", long(&seam), Unit::Cm);
    out.say("Standing collar's seam behind", long(&sewn_behind), Unit::Cm);
    out.say("Shoulder that goes on beside the neck, and end of the standing collar", end, Unit::Cm);
    out.changes.extend(h.back_change());
    out.notes.push("Face the loose edges with the strips and sew the strips' inner edges to the side of the front");
    out.notes.push("Lay the yoke over the side at the shoulder and sew both into the shoulder seam");
    whole(out)
}
