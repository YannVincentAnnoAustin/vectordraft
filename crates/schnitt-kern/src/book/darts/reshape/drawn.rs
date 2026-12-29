//! What is drawn on a front or a back: a dart with two tips, and the edge of a loose yoke.

use kurbo::{Point, Vec2};

use crate::book::darts::shared::{REACH, Res, stays};
use crate::book::shape::star::{notch, up_armhole};
use crate::book::shape::torso::{Role, Torso};
use crate::book::{Change, Drawn, Look, NO_ROOM, Outcome, Part, Unit, Work};
use crate::lay_on::run::{close, cut, end, far_along, hit, long, start, straight};
use crate::shape::{Line, Node, backwards, inside};
use crate::split::{crossings, darts, trimmed};

/// A neck deeper than this below its shoulder is that of a front (cm).
const DEEP: f64 = 5.0;

pub fn diamond(w: &Work<'_>) -> Res<Outcome> {
    let (c, _) = w.taken(0).ok_or(NO_ROOM)?;
    let t = Torso::at_page(w, c)?;
    let clicked = w.taken(1);
    if clicked.is_some_and(|(p, _)| p.piece != c.piece) {
        return Err("Click the waist on the side seam of the same piece".into());
    }
    let waist = t.waist(clicked.map(|(p, _)| p.at))?;
    let (centre, width) = t.width(waist)?;
    let share = [1.0 / 3.0, 0.5, 0.0].get(w.count("place")).copied().unwrap_or(0.0);
    let x = centre.x + width * share + w.get("more");
    let half = 0.5 * w.get("wide");
    let line = Line::polygon([(x, waist.y - w.get("up")), (x + half, waist.y), (x, waist.y + w.get("down")), (x - half, waist.y)]);
    let area = t.line.to_path();
    if !line.nodes.iter().all(|n| inside(&area, n.p)) || !crossings(&t.line, &line).is_empty() {
        return Err("The dart has no room there: make it shorter or move it".into());
    }
    let page = t.to.inverse();
    let old: Vec<_> = darts(&t.base.given.piece);
    let other = |l: &Line| !crossings(&l.turned(t.to), &line).is_empty();
    if old.iter().any(|d| d.legs.iter().any(other)) {
        return Err("There is a dart already: place the new one farther away".into());
    }
    let mut out = Outcome::default();
    // The other darts at the waist take off as well.
    let taken: f64 = old.iter().filter(|d| d.other.is_some()).map(|d| across(&d.legs, &t, waist.y)).sum();
    out.say("Waist before", width - taken, Unit::Cm);
    out.say("Waist after", width - taken - w.get("wide"), Unit::Cm);
    out.say("Dart from the centre", x - centre.x, Unit::Cm);
    let mut change = Change { piece: c.piece, ..Change::default() };
    change.lines.push(Drawn { line: line.turned(page), name: "Abnäher", look: Look::Plain });
    out.changes.push(change);
    Ok(out)
}

/// How wide a dart is at the height `y`.
fn across(legs: &[Line; 2], t: &Torso<'_>, y: f64) -> f64 {
    let ray = Line::polyline([(-500.0, y), (500.0, y)]);
    let x = |l: &Line| {
        let l = l.turned(t.to);
        crossings(&l, &ray).first().map(|p| p.x).or_else(|| l.nodes.iter().find(|n| (n.p.y - y).abs() < 1e-6).map(|n| n.p.x))
    };
    x(&legs[0]).zip(x(&legs[1])).map_or(0.0, |(a, b)| (a - b).abs())
}

/// The yoke on the common drawing: neck, shoulder and armhole, its lower edge from there on, and the centre up.
struct Cut {
    around: Vec<Line>,
    edge: Line,
    centre: Option<Line>,
}

pub fn yoke(w: &Work<'_>) -> Res<Outcome> {
    let (c, _) = w.taken(0).ok_or(NO_ROOM)?;
    let t = Torso::at_page(w, c)?;
    let (neck, shoulder, hole, centre) = (t.run(Role::Neck), t.run(Role::Shoulder), t.run(Role::Armhole), t.run(Role::Centre));
    let drawn = w.taken(1).and_then(|(c, _)| c.line.clone());
    let begins_at_neck = drawn.is_none() && w.count("begin") == 1;
    let cut_out = if let Some(line) = &drawn {
        by_line(&t, &line.turned(t.to))?
    } else {
        let a = up_armhole(&t, notch(&t) + w.get("over"))?;
        let [upper, _] = cut(&hole, far_along(&hole, a)).ok_or(NO_ROOM)?;
        if begins_at_neck {
            let x = w.get("beside");
            let from = hit(&neck, Point::new(x, start(&neck).y + 50.0), Vec2::new(0.0, -1.0)).filter(|_| x < end(&neck).x - 0.3);
            let from = from.ok_or("The neck is narrower than that: begin the yoke nearer to the centre")?;
            let [_, rest] = cut(&neck, from).ok_or(NO_ROOM)?;
            let low = start(&rest) + Vec2::new(0.0, w.get("down"));
            Cut { edge: Line::polyline([a, low, start(&rest)]), around: vec![rest, shoulder.clone(), upper], centre: None }
        } else {
            let whole = long(&centre);
            let [_, up] =
                cut(&centre, whole - w.get("deep")).filter(|_| whole > w.get("deep") + 2.0).ok_or("The piece is too short for that yoke")?;
            let p = start(&up);
            Cut { edge: bowed(a, p, w.get("bow")), around: vec![neck.clone(), shoulder.clone(), upper], centre: Some(up) }
        }
    };
    let runs: Vec<&Line> = cut_out.around.iter().chain([&cut_out.edge]).chain(&cut_out.centre).collect();
    let whole = close(&runs);
    let bad = |l: &Line| crossings(&t.line, l).iter().any(|p| p.distance(start(l)) > 0.05 && p.distance(end(l)) > 0.05);
    if bad(&cut_out.edge) || crate::shape::crosses_itself(&whole) {
        return Err("The lower edge would cross a dart or the edge of the piece: turn the dart first, or make the yoke deeper".into());
    }
    let page = t.page(&whole);
    let deep = t.begin(Role::Neck).y - t.begin(Role::Shoulder).y > DEEP;
    let mut part: Part = t.base.part(if deep { "Passe vorne" } else { "Passe hinten" }, page.clone(), t.base.lines_on(&page), &stays);
    let back = t.to.inverse();
    part.grain =
        Some((crate::shape::roomy(&part.outline, crate::book::clicks::within(&part.outline)), back * Point::new(0.0, 1.0) - back * Point::ZERO));
    part.fold = drawn.is_none() && !begins_at_neck && w.on("fold");
    let mut change = Change { piece: c.piece, ..Change::default() };
    if drawn.is_none() {
        change.lines.push(Drawn { line: cut_out.edge.turned(back), name: "Hilfslinie", look: Look::Help });
    }
    let mut out = Outcome::default();
    out.say("Lower edge of the yoke", long(&cut_out.edge), Unit::Cm);
    let up = cut_out.around.iter().find(|l| start(l).distance(start(&hole)) < 1e-6);
    out.say("Armhole of the yoke", up.map_or(0.0, long), Unit::Cm);
    out.changes.push(change);
    out.parts.push(part);
    out.notes.push("The lower edge is loose: line the yoke, or cut it twice and turn it");
    out.notes.push("Sew neck, shoulder and armhole of the yoke in with those of the piece");
    Ok(out)
}

/// From `a` at the armhole to `p` at the centre, `bow` higher halfway.
fn bowed(a: Point, p: Point, bow: f64) -> Line {
    if bow.abs() < 1e-6 {
        return straight(a, p);
    }
    let up = Vec2::new(0.0, -4.0 / 3.0 * bow);
    Line { nodes: vec![Node::new(a, a, a.lerp(p, 1.0 / 3.0) + up), Node::new(p, p.lerp(a, 1.0 / 3.0) + up, p)], closed: false }
}

/// The yoke above a line that was drawn from edge to edge.
fn by_line(t: &Torso<'_>, line: &Line) -> Res<Cut> {
    let line = trimmed(&t.line, line, REACH).ok_or("The line has to run over the piece from edge to edge")?;
    let (hole, neck, centre) = (t.run(Role::Armhole), t.run(Role::Neck), t.run(Role::Centre));
    let on = |l: &Line, p: Point| l.nearest(p).is_some_and(|n| n.distance < REACH);
    let line = if on(&hole, start(&line)) { line } else { backwards(&line) };
    let (a, b) = (start(&line), end(&line));
    if !on(&hole, a) || !(on(&neck, b) || on(&centre, b)) {
        return Err("The lower edge has to run from the armhole to the centre or to the neck".into());
    }
    let [upper, _] = cut(&hole, far_along(&hole, a)).ok_or(NO_ROOM)?;
    let fit = |to: Point| {
        let line = crate::lay_on::run::pulled(&line, to - b);
        crate::lay_on::run::pulled_at_start(&line, end(&upper) - a)
    };
    if on(&centre, b) {
        let [_, up] = cut(&centre, far_along(&centre, b)).ok_or(NO_ROOM)?;
        let edge = fit(start(&up));
        return Ok(Cut { edge, around: vec![neck, t.run(Role::Shoulder), upper], centre: Some(up) });
    }
    let [_, rest] = cut(&neck, far_along(&neck, b)).ok_or(NO_ROOM)?;
    Ok(Cut { edge: fit(start(&rest)), around: vec![rest, t.run(Role::Shoulder), upper], centre: None })
}
