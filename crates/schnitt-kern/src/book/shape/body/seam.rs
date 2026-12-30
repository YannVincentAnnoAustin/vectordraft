//! A seam down the back that takes off at the waist, gives width at the hem and hides the pinch of the armhole.

use kurbo::{Affine, Point, Vec2};

use super::super::star::blended;
use super::super::torso::{Role, Torso, level};
use super::{CENTRE, kind};
use crate::book::clicks::seam_of;
use crate::book::darts::shared::Res;
use crate::book::{Ask, Field, Kind, NO_ROOM, Outcome, Part, Pick, Unit, Work};
use crate::lay_on::run::{at, chain, close, cut, end, far_along, hit, long, pulled_at_start, solve, start, straight};
use crate::shape::{Line, Node};
use crate::split::{crossings, darts};

const FROM: &[(&str, &str)] = &[("third", "A Third of the Width"), ("half", "Half the Width"), ("centre", "The Centre")];
/// A neck deeper than this below its shoulder is that of a front (cm).
const DEEP: f64 = 5.0;
/// Seam ends are cut off no nearer to a corner than this (cm).
const EDGE: f64 = 1.0;

pub fn kinds() -> Vec<Kind> {
    vec![kind(
        ("backSeam", "Shaped Seam down the Back"),
        CENTRE,
        "A seam from the armhole or the shoulder to the hem makes two parts: it takes off at the waist, gives width at the hem and shortens the armhole.",
        vec![Ask::one(Pick::Edge, "Where the seam begins: armhole or shoulder"), Ask::maybe(Pick::Edge, "Waist at the side seam")],
        vec![
            Field::choice("place", "At the Waist It Lies from the Centre by", FROM),
            Field::cm("more", "And This Much Farther", 2.0, -20.0, 40.0),
            Field::cm("waist", "Take Off at the Waist", 3.0, 0.0, 8.0),
            Field::cm("wide", "Wider at the Hem at Each Edge by", 2.0, 0.0, 15.0),
            Field::cm("cross", "Edges Cross below the Waist by", 20.0, 3.0, 60.0),
            Field::cm("pinch", "Shorten the Armhole by", 1.5, 0.0, 3.0),
            Field::cm("meet", "Edges Meet below the Underarm by", 1.5, -14.0, 12.0),
        ],
    )]
}

/// The seam from its upper end to the hem: what both edges have in common, and the two edges below that.
struct Course {
    top: Line,
    middle: Line,
    side: Line,
}

/// A curve from `a` to `b` by its two handles.
fn bent(a: Point, out: Point, back: Point, b: Point) -> Line {
    Line { nodes: vec![Node::new(a, a, out), Node::new(b, back, b)], closed: false }
}

fn course(w: &Work<'_>, t: &Torso<'_>, from: Point, waist: Point, on_shoulder: bool) -> Res<Course> {
    let (centre, width) = t.width(waist)?;
    let share = [1.0 / 3.0, 0.5, 0.0].get(w.count("place")).copied().unwrap_or(0.0);
    let half = 0.5 * w.get("waist");
    let near = centre.x + width * share + w.get("more");
    let axis = near + half;
    if near < centre.x + 2.0 || near + 2.0 * half > waist.x - 2.0 {
        return Err("At the waist the seam has to lie on the piece, 2 cm away from its edges".into());
    }
    let hem = t.run(Role::Hem);
    let ground = |x: f64| hit(&hem, Point::new(x, waist.y + 0.5), Vec2::new(0.0, 1.0)).and_then(|cm| at(&hem, cm));
    let floor = ground(axis).ok_or("Below the waist the piece has no hem at this place")?;
    let under = t.begin(Role::Side).y;
    let y = under + w.get("meet");
    if !(from.y + 4.0..waist.y - 4.0).contains(&y) {
        return Err("The edges have to meet between the upper end of the seam and the waist".into());
    }
    // Where both edges part, and the direction the seam has there.
    let x = if on_shoulder {
        // Along a straight line from a little nearer to the centre.
        let s = (y - from.y) / (waist.y - from.y);
        from.x - 1.0 + s * (axis - from.x + 1.0)
    } else {
        axis + 0.12 * (from.x - axis)
    };
    let m = Point::new(x, y);
    let into = if on_shoulder {
        (Point::new(axis, waist.y) - Point::new(from.x - 1.0, from.y)).normalize()
    } else {
        (Point::new(axis - 0.3 * (from.x - axis).max(0.0), waist.y) - m).normalize()
    };
    let high = y - from.y;
    let top = if on_shoulder {
        bent(from, from + (m - from) * 0.33, m - into * (0.33 * m.distance(from)), m)
    } else {
        bent(from, from + Vec2::new(0.42 * (x - from.x), 0.2 * high), m - into * (0.62 * high), m)
    };
    let cross = Point::new(axis, waist.y + w.get("cross"));
    let edge = |sense: f64| -> Res<Line> {
        let p = Point::new(axis + sense * half, waist.y);
        let far = waist.y - y;
        let upper = bent(m, m + into * (0.4 * far), p + Vec2::new(-sense * 0.03, -0.4) * far, p);
        // Beyond the place where they cross an edge lies on the other side.
        let steep = |x: f64, y: f64| x / (floor.y - y).max(0.1);
        let lower = if cross.y < floor.y - 2.0 && steep(w.get("wide"), cross.y) > 1.6 * steep(half + w.get("wide"), waist.y) {
            // So wide a hem needs the whole way from the waist.
            straight(p, ground(axis - sense * w.get("wide")).ok_or("The hem is too narrow for that")?)
        } else if cross.y > floor.y - 2.0 {
            let foot = ground(p.x + (axis - p.x) * (floor.y - waist.y) / (cross.y - waist.y)).ok_or(NO_ROOM)?;
            straight(p, foot)
        } else {
            let foot = ground(axis - sense * w.get("wide")).ok_or("The hem is too narrow for that")?;
            let way = (foot - cross).normalize();
            let chord = cross - p;
            // A little rounder over the hip.
            let first = bent(p, p + (chord + Vec2::new(0.06 * sense * chord.hypot(), 0.0)) / 3.0, cross - way * (chord.hypot() / 3.0), cross);
            chain(&[&first, &straight(cross, foot)])
        };
        Ok(chain(&[&upper, &lower]))
    };
    Ok(Course { top, middle: edge(-1.0)?, side: edge(1.0)? })
}

/// The upper end of the edge of the side part with the armhole after it, once the armhole is shorter by `pinch`.
fn pinched(top: &Line, hole: &Line, pinch: f64) -> Res<(Line, Line)> {
    let rest = cut(hole, pinch).filter(|_| long(hole) > pinch + 2.0).ok_or("The armhole is too short below the seam for that")?[1].clone();
    let (Some(a), Some(b)) = (top.nodes.first(), top.nodes.last()) else { return Err(NO_ROOM.into()) };
    let (m, old, new) = (b.p, a.p - b.p, start(&rest) - b.p);
    let by = Vec2::from_angle(old.cross(new).atan2(old.dot(new)));
    let turn = |v: Vec2| Vec2::new(by.x * v.x - by.y * v.y, by.y * v.x + by.x * v.y);
    let whole = long(top);
    // As long as the other edge: the armhole is drawn on to its end.
    let made = |s: f64| {
        let p = m + turn(old) * s;
        bent(p, p + turn(a.h_out - a.p) * s, b.h_in, m)
    };
    let s = solve(|s| Some(long(&made(s)) - whole), 1.0, 0.02, [0.7, 1.4]).ok_or(NO_ROOM)?;
    let line = made(s);
    let hole = pulled_at_start(&rest, start(&line) - start(&rest));
    Ok((line, hole))
}

/// The side part with a pinch closed across it: `[seam above, seam below]` meet at its tip on the seam, and what
/// lies above turns down.
fn folded(top: &Line, hole: &Line, high: f64, pinch: f64) -> Res<([Line; 2], Affine, Line, [Point; 2])> {
    let tip = level(top, high).ok_or(NO_ROOM)?;
    let mouth = far_along(hole, level(hole, high).ok_or(NO_ROOM)?);
    let room = "The armhole is too short for that";
    let [upper, rest] = cut(hole, mouth - 0.5 * pinch).ok_or(room)?;
    let lower = cut(&rest, pinch).ok_or(room)?[1].clone();
    let (p, q) = (end(&upper) - tip, start(&lower) - tip);
    let turn = Affine::rotate_about(p.cross(q).atan2(p.dot(q)), tip);
    let gap = start(&lower) - turn * end(&upper);
    let upper = crate::lay_on::run::pulled(&upper.turned(turn), gap);
    let [above, below] = cut(top, far_along(top, tip)).ok_or(NO_ROOM)?;
    Ok(([above.turned(turn), below], turn, blended(&upper, &lower), [tip, tip]))
}

pub fn seam(w: &Work<'_>) -> Res<Outcome> {
    let (t, given) = w.taken(0).ok_or(NO_ROOM)?;
    let torso = Torso::at_page(w, t)?;
    let clicked = torso.to * t.at;
    let (hole, shoulder) = (torso.run(Role::Armhole), torso.run(Role::Shoulder));
    let far = |l: &Line| l.nearest(clicked).map_or(f64::INFINITY, |n| n.distance);
    let on_shoulder = far(&shoulder) < far(&hole);
    let run = if on_shoulder { &shoulder } else { &hole };
    if far(run) > 1.0 || seam_of(t, given).is_none() {
        return Err("The seam has to begin at the armhole or at the shoulder".into());
    }
    let begins = far_along(run, clicked);
    if begins < EDGE || begins > long(run) - EDGE {
        return Err("Begin the seam farther from the corner".into());
    }
    if on_shoulder && !torso.darts(Role::Shoulder).is_empty() {
        return Err("The shoulder has a dart: turn it to another place first".into());
    }
    let from = at(run, begins).ok_or(NO_ROOM)?;
    let waist = torso.waist(w.taken(1).filter(|(c, _)| c.piece == t.piece).map(|(c, _)| c.at))?;
    let c = course(w, &torso, from, waist, on_shoulder)?;
    let pinch = w.get("pinch");
    if [&c.middle, &c.side].into_iter().chain([&c.top]).any(|l| {
        crossings(&torso.line, l).iter().any(|p| p.distance(from) > 0.05 && p.distance(end(&c.middle)) > 0.05 && p.distance(end(&c.side)) > 0.05)
    }) {
        return Err("The seam would run through a dart or beyond the edge: let it begin or lie at another place".into());
    }

    let [run_in, run_out] = cut(run, begins).ok_or(NO_ROOM)?;
    let middle_edge = chain(&[&c.top, &c.middle]);
    let hem = torso.run(Role::Hem);
    let (neck, side, centre) = (torso.run(Role::Neck), torso.run(Role::Side), torso.run(Role::Centre));
    let mut turned: Option<(Affine, Point)> = None;
    let (first, side_edge) = if on_shoulder {
        if pinch > 0.01 {
            let high = 0.5 * (start(&hole).y + end(&hole).y);
            let ([above, below], turn, hole, [tip, _]) = folded(&c.top, &hole, high, pinch)?;
            turned = Some((turn, tip));
            (vec![run_out.turned(turn), hole], (above, chain(&[&below, &c.side])))
        } else {
            (vec![run_out.clone(), hole.clone()], (c.top.clone(), c.side.clone()))
        }
    } else if pinch > 0.01 {
        let (top, hole) = pinched(&c.top, &run_out, pinch)?;
        (vec![hole], (top, c.side.clone()))
    } else {
        (vec![run_out.clone()], (c.top.clone(), c.side.clone()))
    };
    // What the two edges differ by goes away at the hem.
    let side_edge = blended(&side_edge.0, &side_edge.1);
    let side_edge = super::super::legs::led(&side_edge, long(&middle_edge) - long(&side_edge))?;

    let hem_cm = |p: Point| far_along(&hem, p);
    let inner = cut(&hem, hem_cm(end(&c.middle))).ok_or(NO_ROOM)?[1].clone();
    let outer = cut(&hem, hem_cm(end(&c.side))).ok_or(NO_ROOM)?[0].clone();
    let outer = crate::lay_on::run::pulled(&outer, end(&side_edge) - end(&outer));
    let back = |l: &Line| crate::shape::backwards(l);
    let mut around: Vec<Line> = vec![neck];
    if on_shoulder {
        around.push(run_in.clone());
    } else {
        around.extend([shoulder.clone(), run_in.clone()]);
    }
    around.extend([middle_edge.clone(), inner, centre]);
    let middle = close(&around.iter().collect::<Vec<_>>());
    let mut around = first.clone();
    around.extend([side.clone(), outer, back(&side_edge)]);
    let outside = close(&around.iter().collect::<Vec<_>>());

    let mut out = Outcome::default();
    let waists = [Point::new(axis_of(&c.middle, waist.y), waist.y), Point::new(axis_of(&c.side, waist.y), waist.y)];
    let front = torso.begin(Role::Neck).y - torso.begin(Role::Shoulder).y > DEEP;
    let names = if front { ["Vorderteil Mitte", "Vorderteil Seite"] } else { ["Rückenteil Mitte", "Rückenteil Seite"] };
    let page = torso.to.inverse();
    let down = page * Point::new(0.0, 1.0) - page * Point::ZERO;
    let part = |name: &str, line: &Line, waist: Point, moved: Option<(Affine, Point)>| -> Part {
        let line = torso.page(line);
        let to = torso.to;
        let ways = move |p: Point| {
            let mut all = vec![p];
            all.extend(moved.map(|(m, _)| page * (m.inverse() * (to * p))));
            all
        };
        let lines = torso.base.lines_on(&line);
        let mut part = torso.base.part(name, line, lines, &ways);
        part.grain = Some((crate::shape::roomy(&part.outline, crate::book::clicks::within(&part.outline)), down));
        part.notches.push(page * waist);
        part
    };
    out.parts = vec![part(names[0], &middle, waists[0], None), part(names[1], &outside, waists[1], turned)];
    let hole_after = if on_shoulder { first.last().map_or(0.0, long) } else { long(&run_in) + first.first().map_or(0.0, long) };
    out.say("Edge of the middle part", long(&middle_edge), Unit::Cm);
    out.say("Edge of the side part", long(&side_edge), Unit::Cm);
    out.say("Armhole before", long(&hole), Unit::Cm);
    out.say("Armhole after", hole_after, Unit::Cm);
    if on_shoulder {
        out.say("Shoulder of the middle part", long(&run_in), Unit::Cm);
        out.say("Shoulder of the side part", long(&run_out), Unit::Cm);
    }
    out.say("Waist narrower by", waists[1].x - waists[0].x, Unit::Cm);
    out.say("Hem wider by", end(&c.middle).x - end(&c.side).x, Unit::Cm);
    if w.get("waist") > 0.0
        && darts(&given.piece).iter().any(|d| d.other.is_some_and(|o| ((torso.to * d.tip).y - waist.y) * ((torso.to * o).y - waist.y) < 0.0))
    {
        out.notes.push("The drawn waist dart is no longer needed: delete it, for the seam takes off at the waist now");
    }
    out.notes.push("Let the seam of the other half, in front or behind, begin at the same height and get as wide at the hem");
    if pinch > 0.01 {
        out.notes.push("The armhole is shorter now: fit the sleeve to it");
    }
    Ok(out)
}

fn axis_of(line: &Line, y: f64) -> f64 {
    line.nodes.iter().min_by(|a, b| (a.p.y - y).abs().total_cmp(&(b.p.y - y).abs())).map_or(0.0, |n| n.p.x)
}
