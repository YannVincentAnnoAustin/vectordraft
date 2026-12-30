//! Two yokes, one within the other, that run down from the shoulder and round a corner to the armhole.

use kurbo::{Point, Vec2};

use super::super::jacket::body::{at as torso_at, lines_meet};
use crate::book::darts::shared::{Res, stays};
use crate::book::shape::torso::{Role, Torso};
use crate::book::{Ask, Field, Kind, NO_ROOM, Outcome, Part, Pick, Taken, Unit, Work};
use crate::lay_on::run::{arrives, at, chain, close, curve, cut, end, far_along, hit, leaves, long, part, right, start, straight};
use crate::shape::{Line, backwards};

pub fn kind() -> Kind {
    Kind {
        key: "cornerYoke",
        label: "Double Yoke Round a Corner",
        chapter: "Shirts",
        about: "Cuts one or two yokes off a front or back that run down from the shoulder and round a corner to the armhole.",
        asks: vec![Ask { what: Pick::Seam, label: "Shoulder of the front, and of the back", least: 1, most: 2 }],
        fields: vec![
            Field::cm("fromNeck", "First Seam from the Neck", 4.0, 0.5, 12.0),
            Field::cm("inside", "Second Seam Inside It by (0 for One Yoke)", 4.0, 0.0, 10.0),
            Field::number("holeAt", "On the Armhole at", Unit::Percent, 50.0, 15.0, 80.0),
            Field::cm("frontAim", "Front: Aims at the Neck, from the Centre", 5.5, 0.0, 15.0),
            Field::cm("backAim", "Back: Aims at the Centre, below the Neck", 7.0, 0.0, 25.0),
            Field::cm("corner", "Corner Rounded by", 3.0, 0.0, 6.0),
        ],
    }
}

/// A seam from the shoulder down to `c` and on to the armhole, rounded there.
fn seam(a: Point, c: Point, k: Point, round: f64) -> Res<Line> {
    if a.distance(c) < round + 0.3 || c.distance(k) < round + 0.3 {
        return Err("The yokes need more room: set the seams closer to the neck, or round the corner less".into());
    }
    let (u, v) = ((c - a).normalize(), (k - c).normalize());
    if round < 0.05 {
        return Ok(chain(&[&straight(a, c), &straight(c, k)]));
    }
    let (p, q) = (c - u * round, c + v * round);
    Ok(chain(&[&straight(a, p), &curve(p, u, q, v), &straight(q, k)]))
}

fn one(w: &Work<'_>, taken: &Taken, out: &mut Outcome) -> Res<bool> {
    let given = w.input.pieces.get(taken.piece).ok_or(NO_ROOM)?;
    let t: Torso<'_> = torso_at(w, taken, given, Some(Role::Shoulder))?;
    if !t.darts(Role::Shoulder).is_empty() || !t.darts(Role::Armhole).is_empty() {
        return Err("The shoulder and the armhole must have no dart: turn it elsewhere first".into());
    }
    let (neck, shoulder, hole, centre) = (t.run(Role::Neck), t.run(Role::Shoulder), t.run(Role::Armhole), t.run(Role::Centre));
    // The neck of a front is deep.
    let front = start(&neck).y - end(&neck).y > 0.6 * (end(&neck).x - start(&neck).x);
    let aim = if front { at(&neck, w.get("frontAim")) } else { at(&backwards(&centre), w.get("backAim")) };
    let aim = aim.ok_or("The line to the armhole aims at a place beyond this piece")?;
    let mark = at(&hole, 0.01 * w.get("holeAt") * long(&hole)).ok_or(NO_ROOM)?;
    let (first, inside) = (w.get("fromNeck"), w.get("inside"));
    let short = "The shoulder is too short for these yokes";
    if first + inside > long(&shoulder) - 1.5 {
        return Err(short.into());
    }
    let [near, _] = cut(&shoulder, first).ok_or(short)?;
    let (a, down) = (end(&near), right(arrives(&near)));
    let flat = (mark - aim).normalize();
    let lower = "The line to the armhole does not lie below the shoulder: choose other measures";
    let corner = lines_meet(a, down, aim, flat).filter(|c| (*c - a).dot(down) > 1.0 && (mark - *c).dot(flat) > 1.0).ok_or(lower)?;
    let round = w.get("corner");
    let outer = seam(a, corner, mark, round)?;
    let name = |what: &str| format!("{what} {}", if front { "vorne" } else { "hinten" });
    let piece = |name: String, line: &Line| -> Part {
        let line = t.page(line);
        let lines = t.base.lines_on(&line);
        t.base.part(name, line, lines, &stays)
    };
    let deep = far_along(&hole, mark);
    let [_, below] = cut(&hole, deep).ok_or(NO_ROOM)?;
    let rest = close(&[&neck, &near, &outer, &below, &t.run(Role::Side), &t.run(Role::Hem), &centre]);
    let mut parts = vec![piece(if front { "Vorderteil" } else { "Rückenteil" }.into(), &rest)];
    let mut mids = vec![(outer.clone(), 0, 1)];
    let mut second = None;
    if inside > 0.05 {
        // As far inside at the armhole as at the shoulder.
        let [to, beyond] = cut(&shoulder, first + inside).ok_or(short)?;
        let (b, way) = (end(&to), right(arrives(&to)));
        let up = Vec2::new(flat.y, -flat.x);
        let turned = lines_meet(b, way, corner + up * inside, flat).ok_or(NO_ROOM)?;
        let far = hit(&hole, turned, flat).filter(|cm| *cm > 1.0 && *cm < deep - 0.5 && (turned - b).dot(way) > 0.5).ok_or(lower)?;
        let inner = seam(b, turned, at(&hole, far).ok_or(NO_ROOM)?, round)?;
        let strip = part(&shoulder, first, first + inside).ok_or(NO_ROOM)?;
        let side = part(&hole, far, deep).ok_or(NO_ROOM)?;
        parts.push(piece(name("Passe außen"), &close(&[&strip, &inner, &side, &backwards(&outer)])));
        let top = cut(&hole, far).ok_or(NO_ROOM)?[0].clone();
        parts.push(piece(name("Passe innen"), &close(&[&beyond, &top, &backwards(&inner)])));
        mids.push((inner.clone(), 1, 2));
        second = Some(inner);
    } else {
        let beyond = cut(&shoulder, first).ok_or(short)?[1].clone();
        let top = cut(&hole, deep).ok_or(NO_ROOM)?[0].clone();
        parts.push(piece(name("Passe"), &close(&[&beyond, &top, &backwards(&outer)])));
    }
    // The notch in the middle of the corner is on both sides of a seam.
    for (line, i, k) in mids {
        let p = line.nearest(if round > 0.05 { corner_of(&line) } else { Point::ZERO }).filter(|_| round > 0.05).map(|n| t.to.inverse() * n.p);
        for i in [i, k] {
            if let (Some(p), Some(part)) = (p, parts.get_mut(i)) {
                part.notches.push(p);
            }
        }
    }
    // A back whose centre is straight is cut on the fold.
    let fold = !front && long(&centre) - start(&centre).distance(end(&centre)) < 0.01;
    let grain = t.to.inverse() * (Point::ZERO - leaves(&centre)) - t.to.inverse() * Point::ZERO;
    for p in &mut parts {
        p.count = 2;
        p.grain = Some((crate::book::clicks::within(&p.outline), grain));
    }
    if let Some(p) = parts.first_mut() {
        (p.count, p.fold) = (if fold { 1 } else { 2 }, fold);
    }
    let labels = if front {
        ["Outer yoke seam of the front", "Inner yoke seam of the front"]
    } else {
        ["Outer yoke seam of the back", "Inner yoke seam of the back"]
    };
    out.say(labels[0], long(&outer), Unit::Cm);
    if let Some(inner) = second {
        out.say(labels[1], long(&inner), Unit::Cm);
    }
    out.say(if front { "Whole shoulder of the front" } else { "Whole shoulder of the back" }, long(&shoulder), Unit::Cm);
    out.parts.extend(parts);
    Ok(front)
}

/// The place on the seam where its corner was.
fn corner_of(line: &Line) -> Point {
    let p = |k: usize| line.nodes.get(k).map_or(Point::ZERO, |n| n.p);
    let (a, b) = (p(1), p(2));
    lines_meet(a, leaves(line), b, arrives(line)).unwrap_or(a.midpoint(b))
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let mut out = Outcome::default();
    let mut met = vec![];
    for t in w.all(0) {
        let front = one(w, t, &mut out)?;
        if met.contains(&front) {
            return Err("Click one shoulder of a front and one of a back".into());
        }
        met.push(front);
    }
    out.notes.push("Front and back have to be equally long at the shoulder for the yokes to meet there");
    out.notes.push("The piece you clicked stays: delete it when you no longer need it");
    Ok(out)
}
