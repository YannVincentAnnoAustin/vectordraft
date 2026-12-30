//! The waistcoat that is wrapped: each front goes on past the centre as a band around the waist, and its dart is a seam
//! up to the armhole.

use kurbo::{Affine, Point, Vec2};

use super::body::{at as torso_at, waist};
use super::edge::{CENTRE, hem_to, hollow};
use crate::book::clicks::within;
use crate::book::darts::shared::{Res, stays};
use crate::book::details::draw::{FOLD, drawn, drill, hole, rect};
use crate::book::shape::torso::{Role, level};
use crate::book::{Ask, Drawn, Field, Kind, Look, NO_ROOM, Outcome, Part, Pick, Unit, Work};
use crate::lay_on::run::{arrives, at, chain, close, curve, cut, end, far_along, leaves, long, right, solve, start, straight};
use crate::shape::{Line, Node, backwards};
use crate::split::crossings;

pub fn kind() -> Kind {
    Kind {
        key: "wrapVest",
        label: "Wrapped Waistcoat",
        chapter: "Waistcoats",
        about: "Makes a wrapped waistcoat of a waistcoat front: both fronts end in a band around the waist, the left one is buckled.",
        asks: vec![Ask::one(Pick::Seam, "Centre of the front"), Ask::maybe(Pick::Edge, "Waist at the side of the front")],
        fields: vec![
            Field::cm("crossLow", "Fronts Cross Below the Armhole by", 3.0, -8.0, 14.0),
            Field::cm("cornerUp", "Fronts Part Above the Hem by", 8.0, 2.0, 20.0),
            Field::cm("tipIn", "Point Beside the Centre at the Hem", 5.0, 0.0, 14.0),
            Field::cm("wrapHollow", "Hollow of the Neck", 1.5, 0.0, 4.0),
            Field::cm("band", "Width of the Band", 3.0, 1.5, 8.0),
            Field::cm("bandLong", "Band Beyond the Side Seam", 5.0, 0.0, 30.0),
            Field::cm("seamUp", "Seam Meets the Armhole Above the Side by", 12.0, 5.0, 22.0),
            Field::cm("holeLess", "Armhole Shorter at This Seam by", 0.5, 0.0, 1.5),
        ],
    }
}

/// The two edges of the front beside the seam that its dart becomes, both from the hem up to the armhole.
struct Seam {
    middle: Line,
    side: Line,
}

/// The seam through the dart: each leg as it is up to the waist, and in a curve from there to the armhole.
fn seam(hem: &Line, tip: Point, high: f64, [q, q_side]: [Point; 2], into: Vec2) -> Res<Seam> {
    let cm = far_along(hem, tip);
    let [before, after] = cut(hem, cm).ok_or(NO_ROOM)?;
    let corner = |l: &Line| crate::measure::seams(l).last().map(|s| s.length);
    let legs = [&before, &backwards(&after)].map(|l| corner(l).and_then(|s| Some(cut(l, long(l) - s)?[1].clone())));
    let [Some(side), Some(middle)] = legs else { return Err(NO_ROOM.into()) };
    let up = |l: &Line| {
        let p = level(l, high).ok_or("The dart does not reach the waist")?;
        Ok::<_, String>(cut(l, far_along(l, p)).ok_or(NO_ROOM)?[0].clone())
    };
    let (low_side, low_middle) = (up(&side)?, up(&middle)?);
    let middle = chain(&[&low_middle, &curve(end(&low_middle), arrives(&low_middle), q, into)]);
    // The side goes farther round, so that it is as long.
    let want = long(&middle) - long(&low_side);
    let (a, out) = (end(&low_side), arrives(&low_side));
    let chord = q_side - a;
    let bent = |s: f64| {
        let low = out * (0.45 * chord.hypot()) - Vec2::new(s, 0.0);
        let nodes = vec![Node::new(a, a, a + low), Node::new(q_side, q_side - into * (0.35 * chord.hypot()) - Vec2::new(s, 0.0), q_side)];
        Line { nodes, closed: false }
    };
    let s =
        solve(|s| Some(long(&bent(s)) - want), 0.5, 0.25, [-4.0, 12.0]).ok_or("The two edges of the new seam cannot be made equally long here")?;
    Ok(Seam { middle, side: chain(&[&low_side, &bent(s)]) })
}

/// A band for the buckle, on the fold.
fn strap(wide: f64, at: Point) -> Part {
    let mut part = Part::new("Schnallenriegel", rect(8.0, wide));
    part.lines.push(drawn(straight(Point::new(4.0, 0.0), Point::new(4.0, wide)), FOLD, Look::Fold));
    part.grain = Some((within(&part.outline), Vec2::new(1.0, 0.0)));
    part.turned(Affine::translate(at.to_vec2()))
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let (taken, given) = w.taken(0).ok_or(NO_ROOM)?;
    let t = torso_at(w, taken, given, Some(Role::Centre))?;
    let darts = t.darts(Role::Hem);
    let [dart] = darts.as_slice() else {
        return Err("The front needs one dart that is open at the hem: turn its dart there first".into());
    };
    let (centre, neck, holes) = (t.run(Role::Centre), t.run(Role::Neck), t.run(Role::Armhole));
    let high = waist(w, 1, &t)?;
    let middle = level(&centre, high.y).ok_or(NO_ROOM)?;
    // The centre below the waist is the axis; the piece lies beyond `out` of it.
    let axis = -leaves(&centre);
    let out = -right(axis);
    let from = |cm: f64| at(&centre, cm).ok_or("The fronts would cross beyond the ends of the centre");
    let cross = level(&centre, end(&holes).y + w.get("crossLow")).ok_or("The fronts would cross beyond the ends of the centre")?;
    let part_at = from(w.get("cornerUp"))?;
    let half = 0.5 * w.get("band");
    if (cross - middle).dot(axis) > -half - 2.0 || (part_at - middle).dot(axis) < half + 1.0 {
        return Err("The band at the waist needs more room between the two places where the fronts cross".into());
    }
    let hem = backwards(&t.run(Role::Hem));
    let free = crate::measure::seams(&hem).first().map_or(0.0, |s| s.length);
    let foot = at(&hem, w.get("tipIn"))
        .filter(|_| w.get("tipIn") < free - 1.0)
        .ok_or("The point lies too far from the centre: it would run into the dart")?;
    let hem = hem_to(&t, foot, 0.5)?;
    // Half the waist of the other front, whose dart is closed.
    let gap = crossings(&hem, &Line::polyline([(-1e3, high.y), (1e3, high.y)]));
    let gap = if let [a, b] = gap.as_slice() { a.distance(*b) } else { 0.0 };
    let side = (high - middle).dot(out) - gap;
    let place = |x: f64, y: f64| middle - out * x + axis * y;
    let whole = long(&holes);
    let up = w.get("seamUp");
    let [upper, _] = cut(&holes, whole - up).filter(|_| up < whole - 6.0).ok_or("The armhole is too short for this seam")?;
    let [_, lower] = cut(&holes, whole - up + w.get("holeLess")).ok_or(NO_ROOM)?;
    let into = Vec2::new(0.6, -0.8);
    let seam = seam(&hem, dart.tip, high.y, [end(&upper), start(&lower)], into)?;
    let cm = |p: Point| far_along(&hem, p);
    let outer = cut(&hem, cm(start(&seam.side))).ok_or(NO_ROOM)?[0].clone();
    let inner = cut(&hem, cm(start(&seam.middle))).ok_or(NO_ROOM)?[1].clone();
    // The wrapped edge from the hem up over the band to the neck.
    let up = (part_at - foot).normalize();
    let below = backwards(&curve(place(0.75 * side, half), out, part_at, -up));
    let top = hollow(cross, end(&neck), w.get("wrapHollow"));
    let above = backwards(&curve(cross, -leaves(&top), place(0.75 * side, -half), -out));
    let edge = |ends: &[Point]| {
        let ends = Line::polyline([start(&above)].into_iter().chain(ends.iter().rev().copied()).chain([end(&below)]));
        chain(&[&straight(foot, part_at), &below, &backwards(&ends), &above])
    };
    let front = |ends: &[Point]| close(&[&top, &t.run(Role::Shoulder), &upper, &backwards(&seam.middle), &inner, &edge(ends)]);
    let beyond = side + w.get("bandLong");
    let left = front(&[place(beyond, half), place(beyond, -half)]);
    let round = front(&[place(side, half), place(side + half, 0.0), place(side, -half)]);
    let panel = close(&[&lower, &t.run(Role::Side), &outer, &seam.side]);
    // The right one is the left one seen in a mirror, laid beside it.
    let k = out.to_point();
    let flip = Affine::new([1.0 - 2.0 * k.x * k.x, -2.0 * k.x * k.y, -2.0 * k.x * k.y, 1.0 - 2.0 * k.y * k.y, 0.0, 0.0]);
    let flip = Affine::translate(middle.to_vec2()) * flip * Affine::translate(-middle.to_vec2());
    let away = Affine::translate(out * -(2.0 * beyond + 12.0)) * flip;
    let page = t.to.inverse();
    let here = page * away * t.to;
    let grain = |p: &mut Part| p.grain = Some((within(&p.outline), page * (Point::ZERO + axis) - page * Point::ZERO));
    let notch = |p: Point| page * p;
    let centre_line = |a: Affine| Drawn { line: straight(cross, part_at).turned(page * a), name: CENTRE, look: Look::Help };
    let waists = [level(&seam.middle, high.y), level(&seam.side, high.y)];
    let mut parts = vec![t.base.part("Vorderteil links", t.page(&left), vec![centre_line(Affine::IDENTITY)], &stays)];
    let mut second = t.base.part("Vorderteil rechts", t.page(&round).turned(here), vec![centre_line(away)], &|p| vec![here.inverse() * p]);
    second.lines.push(hole(page * away * place(side, 0.0), page * away * (Point::ZERO - out) - page * away * Point::ZERO, 2.2));
    parts.push(second);
    parts.push(t.base.part("Seitenteil vorn", t.page(&panel), vec![], &stays));
    for (part, count) in parts.iter_mut().zip([1, 1, 2]) {
        part.count = count;
        grain(part);
    }
    if let ([Some(m), Some(s)], [a, b, c]) = (waists, parts.as_mut_slice()) {
        a.notches.push(notch(m));
        b.notches.push(here * notch(m));
        c.notches.push(notch(s));
        for i in 0..5 {
            let p = place(beyond - 2.5 - 2.0 * f64::from(i), 0.0);
            a.lines.extend(drill(notch(p), 0.4, "Schnallenlöcher"));
        }
    }
    let strap = strap(w.get("band"), page * (place(0.0, 0.0) + axis * (long(&centre) + 6.0)));
    let mut out = Outcome::default();
    out.say("New seam, middle part", long(&seam.middle), Unit::Cm);
    out.say("New seam, side part", long(&seam.side), Unit::Cm);
    out.say("Armhole of the front before", whole, Unit::Cm);
    out.say("Armhole of the front after", long(&upper) + long(&lower), Unit::Cm);
    out.say("Band from the centre to its end", beyond, Unit::Cm);
    out.notes.push("The buckle strap is sewn into the right side seam at the waist, the button inside the left one");
    out.notes.push("The front you clicked stays: delete it when you no longer need it");
    out.parts = parts;
    out.parts.push(strap);
    Ok(out)
}
