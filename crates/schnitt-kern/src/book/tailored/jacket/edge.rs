//! The front edges of waistcoats: with a pointed hem, or slanted from a step beside the neck.

use kurbo::{Affine, Point, Vec2};

use super::body::{at as torso_at, lines_meet, mouth, waist};
use crate::book::darts::shared::{Res, on_cloth};
use crate::book::details::draw::{button, drawn, hole, spaced};
use crate::book::shape::torso::{Role, Torso, level};
use crate::book::{Ask, Drawn, Field, Kind, Look, NO_ROOM, Outcome, Pick, Unit, Work};
use crate::lay_on::run::{arrives, at, chain, curve, cut, end, far_along, leaves, long, part, right, start, straight};
use crate::shape::{Line, Node, SAME, backwards};

pub const CENTRE: &str = "Vordere Mitte";

pub fn point_edge() -> Kind {
    Kind {
        key: "pointEdge",
        label: "Waistcoat Edge with a Point",
        chapter: "Waistcoats",
        about: "Draws the front edge of a waistcoat with its buttons, a deep neck and a hem that comes to a point.",
        asks: vec![Ask::one(Pick::Seam, "Centre of the front"), Ask::maybe(Pick::Edge, "Waist at the side of the front")],
        fields: vec![
            Field::choice("row", "Form", &[("three", "Three Buttons"), ("six", "Six Buttons")]),
            Field::cm("firstUp", "First Button Above the Waist", 1.0, -10.0, 15.0).starting("row", &[1.0, 2.5]),
            Field::cm("gap", "From Button to Button", 8.5, 2.0, 15.0).starting("row", &[8.5, 5.5]),
            Field::count("above", "Buttons Above It", 1.0, 0.0, 8.0).starting("row", &[1.0, 3.0]),
            Field::count("below", "Buttons Below It", 1.0, 0.0, 6.0).starting("row", &[1.0, 2.0]),
            Field::cm("overlap", "Edge Beyond the Centre", 1.5, 0.5, 8.0),
            Field::cm("beyond", "Edge Beyond the Last Buttons", 1.0, 0.0, 6.0),
            Field::cm("pointIn", "Point Beside the Centre", 5.0, 0.0, 15.0),
            Field::cm("neckHollow", "Hollow of the Neck", 1.5, -2.0, 4.0),
            Field::cm("hemBow", "Bow of the Hem", 0.5, -2.0, 3.0),
            Field::cm("holeLong", "Length of a Buttonhole", 2.0, 0.8, 5.0),
        ],
    }
}

pub fn slanted_step() -> Kind {
    Kind {
        key: "slantedStep",
        label: "Slanted Waistcoat Edge with a Step",
        chapter: "Waistcoats",
        about: "Leads the neck on straight beyond the centre as a step and draws a slanted edge from there down to the hem.",
        asks: vec![Ask::one(Pick::Seam, "Centre of the front")],
        fields: vec![
            Field::cm("neckLower", "Neck Deeper at the Centre by", 3.0, 0.0, 15.0),
            Field::cm("stepLong", "Step Beyond the Centre", 13.5, 4.0, 22.0),
            Field::cm("hemIn", "Edge Behind the Centre at the Hem", 3.0, -5.0, 15.0),
            Field::count("buttons", "How Many Buttons", 6.0, 2.0, 12.0),
            Field::cm("buttonLow", "First Button Below the Step", 2.0, 1.0, 10.0),
            Field::cm("buttonIn", "Buttons Inside the Edge", 1.5, 0.8, 5.0),
            Field::cm("collarEnd", "End of the Collar Before the Centre", 2.5, 0.0, 12.0),
            Field::cm("stepBow", "Bow of the Hem", 0.5, -2.0, 3.0),
            Field::cm("slotLong", "Length of a Buttonhole", 2.0, 0.8, 5.0),
        ],
    }
}

/// A curve from `a` to `b` that lies `by` to the right of the straight line halfway.
pub fn hollow(a: Point, b: Point, by: f64) -> Line {
    if by.abs() < SAME {
        return straight(a, b);
    }
    let v = b - a;
    let off = right(v) * (by / 0.75);
    Line { nodes: vec![Node::new(a, a, a + v / 3.0 + off), Node::new(b, a + v * (2.0 / 3.0) + off, b)], closed: false }
}

/// `line`, whose corners are flat, moved to its right by `by`.
fn beside(line: &Line, by: f64) -> Line {
    let mut out = line.clone();
    let last = line.nodes.len().saturating_sub(1);
    for (i, n) in out.nodes.iter_mut().enumerate() {
        let (into, on) = crate::measure::directions(line, i);
        let (a, b) = (right(into.or(on).unwrap_or(Vec2::ZERO)), right(on.or(into).unwrap_or(Vec2::ZERO)));
        let middle = if i == 0 {
            b
        } else if i == last {
            a
        } else {
            (a + b).normalize()
        };
        *n = n.turned(Affine::translate(middle * (by / middle.dot(b).max(0.5))));
    }
    out
}

/// The hem from the side to `foot` in a bow over the straight line, where the dart in it is sewn up. Its legs stay
/// equally long.
pub fn hem_to(t: &Torso<'_>, foot: Point, bow: f64) -> Res<Line> {
    let hem = t.run(Role::Hem);
    let corner = start(&hem);
    let darts = t.darts(Role::Hem);
    let [d] = darts.as_slice() else {
        return if darts.is_empty() { Ok(hollow(corner, foot, bow)) } else { Err("The hem has more than one dart: close all but one first".into()) };
    };
    let mouth = mouth(&hem, d.tip).ok_or(NO_ROOM)?;
    let cm = |p: Point| far_along(&hem, p);
    let (outer, inner) = (part(&hem, cm(mouth[0]), cm(d.tip)), part(&hem, cm(d.tip), cm(mouth[1])));
    let (outer, inner) = (backwards(&outer.ok_or(NO_ROOM)?), inner.ok_or(NO_ROOM)?);
    // Closed at its lower end: the last stretches of its legs lie on each other.
    let (u, v) = (arrives(&outer), arrives(&inner));
    let shut = Affine::translate(mouth[1].to_vec2()) * Affine::rotate(u.cross(v).atan2(u.dot(v))) * Affine::translate(-mouth[0].to_vec2());
    let on = |l: &Line| chain(&[l, &straight(end(l), end(l) + arrives(l) * 25.0)]);
    let closed = hollow(shut * corner, foot, bow);
    let inner = on(&inner);
    let p = crate::split::crossings(&inner, &closed).into_iter().next().ok_or("The dart does not reach the new hem: choose other measures")?;
    let deep = far_along(&inner, p);
    let leg = |l: &Line| cut(l, deep).map(|[a, _]| a).ok_or(NO_ROOM);
    let [near, far] = cut(&closed, far_along(&closed, p)).ok_or(NO_ROOM)?;
    let outer = backwards(&leg(&on(&outer))?);
    let near = near.turned(shut.inverse());
    Ok(chain(&[&near, &outer, &leg(&inner)?, &far]))
}

/// The old centre as far as it lies on the new piece.
pub fn centre_line(t: &Torso<'_>, new: &Line) -> Vec<Drawn> {
    let line = t.run(Role::Centre);
    let on = on_cloth(&line, new).into_iter().max_by(|a, b| long(a).total_cmp(&long(b)));
    on.map(|l| drawn(t.page(&l), CENTRE, Look::Help)).into_iter().collect()
}

/// Buttons and their holes at `places`, each with the way out to the edge.
pub fn row(t: &Torso<'_>, places: &[(Point, Vec2)], long: f64) -> Vec<Drawn> {
    let back = t.to.inverse();
    let way = |p: Point, v: Vec2| back * (p + v) - back * p;
    places.iter().flat_map(|(p, v)| button(back * *p, way(*p, *v)).into_iter().chain([hole(back * *p, way(*p, *v), long)])).collect()
}

/// The place `cm` from the centre along the hem.
fn on_hem(t: &Torso<'_>, cm: f64) -> Res<Point> {
    let hem = backwards(&t.run(Role::Hem));
    if cm <= 0.0 {
        return Ok(start(&hem) - leaves(&hem) * -cm);
    }
    let free = crate::measure::seams(&hem).first().map_or(0.0, |s| s.length);
    if cm > free - 1.0 {
        return Err("The point lies too far from the centre: it would run into the dart or the side".into());
    }
    at(&hem, cm).ok_or_else(|| NO_ROOM.into())
}

pub fn run_point(w: &Work<'_>) -> Res<Outcome> {
    let (taken, given) = w.taken(0).ok_or(NO_ROOM)?;
    let t = torso_at(w, taken, given, Some(Role::Centre))?;
    let centre = t.run(Role::Centre);
    let high = level(&centre, waist(w, 1, &t)?.y).ok_or(NO_ROOM)?;
    let first = far_along(&centre, high) + w.get("firstUp");
    let (gap, over) = (w.get("gap"), w.get("overlap"));
    let (above, below) = (w.count("above") as f64, w.count("below") as f64);
    let (low, up) = (first - below * gap, first + above * gap);
    let beyond = w.get("beyond");
    let run = part(&centre, low - beyond, up + beyond).filter(|_| low - beyond > 1.0 && up + beyond < long(&centre) - 1.0);
    let run = run.ok_or("The buttons need more room than the centre has: take fewer or set them closer")?;
    let edge = beside(&run, -over);
    let foot = on_hem(&t, w.get("pointIn"))?;
    let neck = t.run(Role::Neck);
    let roles = [
        (Role::Neck, hollow(end(&edge), end(&neck), w.get("neckHollow"))),
        (Role::Hem, hem_to(&t, foot, w.get("hemBow"))?),
        (Role::Centre, chain(&[&straight(foot, start(&edge)), &edge])),
    ];
    let new = t.with(&roles);
    let mut change = t.change(&new);
    let count = w.count("above") + w.count("below") + 1;
    let places: Option<Vec<(Point, Vec2)>> = spaced(low, up, count)
        .into_iter()
        .map(|cm| {
            let [a, _] = cut(&centre, cm)?;
            Some((end(&a), -right(arrives(&a))))
        })
        .collect();
    change.lines.extend(centre_line(&t, &new));
    change.lines.extend(row(&t, &places.ok_or(NO_ROOM)?, w.get("holeLong")));
    let mut out = Outcome { changes: vec![change], ..Outcome::default() };
    out.say("Buttons", count as f64, Unit::Count);
    out.say("Slanted edge down to the point", foot.distance(start(&edge)), Unit::Cm);
    out.say("Neck from the edge to the shoulder", long(&roles[0].1), Unit::Cm);
    out.say("Hem without the dart", hem_bare(&t, &roles[1].1), Unit::Cm);
    out.notes.push("Both fronts are alike: the holes go into the left one, the buttons onto the right one");
    out.notes.push("The front edge needs a facing with the same edge");
    Ok(out)
}

fn hem_bare(t: &Torso<'_>, hem: &Line) -> f64 {
    let leg = |p: Point| hem.nodes.iter().enumerate().find(|(_, n)| n.p.distance(p) < SAME).map(|(i, _)| i);
    let mut all = long(hem);
    for d in t.darts(Role::Hem) {
        if let Some(i) = leg(d.tip) {
            all -= crate::measure::seams(hem).iter().filter(|s| s.from == i || s.to == i).map(|s| s.length).sum::<f64>();
        }
    }
    all
}

pub fn run_step(w: &Work<'_>) -> Res<Outcome> {
    let (taken, given) = w.taken(0).ok_or(NO_ROOM)?;
    let t = torso_at(w, taken, given, Some(Role::Centre))?;
    let (centre, neck) = (t.run(Role::Centre), t.run(Role::Neck));
    let whole = long(&centre);
    let top = at(&centre, whole - w.get("neckLower")).ok_or("The neck gets too deep for this centre")?;
    let foot = on_hem(&t, w.get("hemIn"))?;
    // The step ends where the edge down to the hem leaves it squarely.
    let (long_step, v) = (w.get("stepLong"), foot - top);
    let turn = (long_step / v.hypot()).clamp(-1.0, 1.0).acos();
    let out_way = Affine::rotate(turn) * (v / v.hypot()).to_point();
    let out_way = out_way.to_vec2();
    if turn < 0.6 || out_way.x > -0.3 {
        return Err("The step is too long for this front: make it shorter".into());
    }
    let corner = top + out_way * long_step;
    let up = end(&neck);
    let fall = arrives(&neck);
    let from = Vec2::new(-out_way.x, -out_way.y);
    let hollow_neck = curve(top, from, up, if fall.x > 0.6 { Vec2::new(0.3, -1.0) } else { fall });
    let edge = straight(foot, corner);
    let roles = [
        (Role::Neck, chain(&[&straight(corner, top), &hollow_neck])),
        (Role::Hem, hem_to(&t, foot, w.get("stepBow"))?),
        (Role::Centre, edge.clone()),
    ];
    let new = t.with(&roles);
    let mut change = t.change(&new);
    let down = (foot - corner).normalize();
    let deep = w.get("buttonIn");
    let first = corner + down * w.get("buttonLow") - out_way * deep;
    // The last one lies on the centre.
    let along = straight(first, first + down * 200.0);
    let last = crate::split::crossings(&along, &centre).into_iter().next().or_else(|| lines_meet(first, down, start(&centre), leaves(&centre)));
    let last = last
        .filter(|p| (*p - first).dot(down) > 3.0 && p.y < start(&centre).y - 0.5)
        .ok_or("The buttons do not meet the centre with these measures")?;
    let count = w.count("buttons");
    let places: Vec<(Point, Vec2)> = spaced(0.0, first.distance(last), count).into_iter().map(|cm| (first + down * cm, out_way)).collect();
    change.lines.extend(centre_line(&t, &new));
    change.lines.extend(row(&t, &places, w.get("slotLong")));
    let mark = w.get("collarEnd");
    if mark > long_step - 0.5 {
        return Err("The end of the collar has to lie on the step".into());
    }
    if mark > 0.0 {
        change.notches.push(t.to.inverse() * (top + out_way * mark));
    }
    let mut out = Outcome { changes: vec![change], ..Outcome::default() };
    out.say("From button to button", first.distance(last) / (count.max(2) - 1) as f64, Unit::Cm);
    out.say("Slanted edge", long(&edge), Unit::Cm);
    out.say("Neck from the collar mark to the shoulder", long(&hollow_neck) + mark, Unit::Cm);
    out.say("Hem without the dart", hem_bare(&t, &roles[1].1), Unit::Cm);
    out.notes.push("Both fronts are alike: the holes go into the left one, the buttons onto the right one");
    out.notes.push("For a stand collar make the neck of front and back wider first");
    Ok(out)
}
