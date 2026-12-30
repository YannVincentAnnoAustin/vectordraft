//! Knees that are bent already: more length over the knee in darts, less in the hollow behind it.

use kurbo::{Affine, CubicBez, Point, Vec2};

use super::super::FRONT;
use super::super::tube::{Moves, Tube, arched, halved};
use super::CHAPTER;
use crate::book::darts::shared::Res;
use crate::book::{Ask, Field, Kind, NO_ROOM, Outcome, Part, Pick, Unit, Work};
use crate::bridge::stretched;
use crate::lay_on::circles;
use crate::lay_on::run::{at, chain, close, cut, end, long, part, pulled_at_start, solve, start, straight};
use crate::shape::{Line, Node, backwards, bowed};

pub const KEY: &str = "bentKnee";

const FORM: &str = "kneeForm";
const HOLLOW: &str = "hollow";
const NO_KNEE: &str = "This leg has no knee: the darts would lie beyond it";
const DARTS: &str = "The darts don't fit into the knee: make them shorter, fewer or closer together";

pub fn kind() -> Kind {
    let corner = |key, label, start, least, most| Field::cm(key, label, start, least, most).with(FORM, 0);
    let three = |key, label, start, least, most| Field::cm(key, label, start, least, most).with(FORM, 1);
    Kind {
        key: KEY,
        label: "Bent Knee",
        chapter: CHAPTER,
        about: "The front gets longer over the knee with darts at both seams, and the back shorter in the hollow of the knee.",
        asks: vec![FRONT, Ask::maybe(Pick::Seam, "Inner leg seam of the back")],
        fields: vec![
            Field::choice(FORM, "Knee", &[("corner", "Corner Darts and a Shaped Seam"), ("darts", "Darts One Below the Other")]),
            corner("cornerUp", "Darts Begin above the Knee by", 6.0, 2.0, 15.0),
            corner("cornerIn", "Darts and Seam End inside the Leg by", 6.0, 2.0, 12.0),
            corner("seamLow", "Shaped Seam below the Knee by", 10.0, 4.0, 25.0),
            corner("seamDrop", "It Drops to the Seams by", 5.0, 0.0, 12.0),
            corner("cornerOpen", "Longer at the Darts and at the Seam, Each", 2.0, 0.3, 4.0),
            three("topIn", "Knee Part Begins above the Knee, Inner Seam", 9.0, 2.0, 25.0),
            three("topSide", "Knee Part Begins above the Knee, Side Seam", 5.0, 2.0, 25.0),
            three("lowIn", "Knee Part Ends below the Knee, Inner Seam", 15.0, 4.0, 30.0),
            three("lowSide", "Knee Part Ends below the Knee, Side Seam", 11.0, 4.0, 30.0),
            Field::count("dartCount", "Darts at Each Seam", 3.0, 1.0, 5.0).with(FORM, 1),
            three("dartFirst", "First Dart below the Upper Edge", 2.5, 1.0, 12.0),
            three("dartApart", "Next Dart below It", 4.0, 1.5, 10.0),
            three("dartLong", "Length of the Darts", 5.0, 2.0, 10.0),
            three("dartDrop", "Tips Lower by", 1.5, 0.0, 4.0),
            three("dartOpen", "Width of Each Dart", 1.5, 0.3, 3.0),
            Field::choice(HOLLOW, "Back", &[("lens", "A Strip Taken Out at a Seam"), ("arch", "A Seam Bent on One Side"), ("none", "Leave It")])
                .starting(FORM, &[0.0, 1.0]),
            Field::cm("hollowLow", "Seam of the Back below the Knee by", 15.0, 2.0, 25.0)
                .with(HOLLOW, Field::but(2))
                .starting(HOLLOW, &[15.0, 5.5, 15.0]),
            Field::cm("hollowDeep", "Back Shorter in the Middle by", 2.0, 0.3, 4.0).with(HOLLOW, Field::but(2)),
        ],
    }
}

/// The outlines of the parts of the front, from above, and how the cloth moved on each.
struct Knee {
    parts: Vec<(&'static str, Line, Moves, Vec<Line>)>,
}

/// The place of a seam at the height `y`: how far down along it, and the point.
fn on(t: &Tube<'_>, i: usize, y: f64) -> Res<(f64, Point)> {
    t.level(i, y).filter(|(cm, _)| *cm > 0.3 && *cm < long(t.seam(i)) - 0.3).ok_or_else(|| NO_KNEE.into())
}

fn low(by: f64) -> Affine {
    Affine::translate((0.0, by))
}

/// The straight line from `a` to `b`, bowed so that it runs through `middle`.
fn through(a: Point, middle: Point, b: Point) -> Line {
    let c = bowed(&CubicBez::new(a, a, b, b), 0.5, middle);
    Line { nodes: vec![Node::new(c.p0, c.p0, c.p1), Node::new(c.p3, c.p2, c.p3)], closed: false }
}

/// The level strip of the leg from the height `from` to `to`, as it is.
fn strip(from: f64, to: f64) -> Line {
    Line::polygon([(-200.0, from), (200.0, from), (200.0, to), (-200.0, to)])
}

fn corners(w: &Work<'_>, t: &Tube<'_>, y: f64) -> Res<Knee> {
    let (up, deep, down, drop, open) = (w.get("cornerUp"), w.get("cornerIn"), w.get("seamLow"), w.get("seamDrop"), w.get("cornerOpen"));
    let one = |i: usize| -> Res<_> {
        let out = if i == 0 { -1.0 } else { 1.0 };
        let (a, begin) = on(t, i, y - up)?;
        let tip = on(t, i, y)?.1 - Vec2::new(out * deep, 0.0);
        let corner = on(t, i, y + down)?.1 - Vec2::new(out * deep, 0.0);
        let (b, last) = on(t, i, y + down + drop)?;
        let [above, rest] = halved(t.seam(i), a)?;
        let [between, below] = halved(&rest, b - a)?;
        // The lower leg of the dart turns about the tip until it ends as far down as it did.
        let leg = tip.distance(begin);
        let from = begin.y + open;
        let wide = (leg * leg - (from - tip.y).powi(2)).sqrt();
        let m = Point::new(tip.x + out * wide, from);
        // The slanted end of the seam turns about its corner, so far that the leg's own seam stays as long.
        let (turn, slant) = (corner + Vec2::new(0.0, 2.0 * open), corner.distance(last));
        let half = crate::book::trousers::tube::half_way(&between) + Vec2::new(0.0, open);
        let edge = |y: f64| {
            let wide = (slant * slant - (y - turn.y).powi(2)).sqrt();
            wide.is_finite().then(|| through(m, half, Point::new(turn.x + out * wide, y)))
        };
        let far = solve(|y| edge(y).map(|l| long(&l) - long(&between)), last.y + open, 0.1, [last.y - 3.0, last.y + open + 3.0]);
        let seam = far.and_then(edge).ok_or(NO_ROOM)?;
        Ok((above, tip, seam, turn, [corner, last], below))
    };
    let (side, inner) = (one(0)?, one(1)?);
    if side.1.x > inner.1.x - 1.0 || side.3.x > inner.3.x - 1.0 {
        return Err("The darts meet in the middle: make them shorter".into());
    }
    let knee = close(&[
        &t.top,
        &inner.0,
        &straight(end(&inner.0), inner.1),
        &straight(inner.1, start(&inner.2)),
        &inner.2,
        &Line::polyline([end(&inner.2), inner.3, side.3, end(&side.2)]),
        &backwards(&side.2),
        &straight(start(&side.2), side.1),
        &straight(side.1, end(&side.0)),
        &backwards(&side.0),
    ]);
    let seam = Line::polyline([side.4[1], side.4[0], inner.4[0], inner.4[1]]);
    let leg = close(&[&seam, &inner.5, &t.hem, &backwards(&side.5)]);
    let moves = vec![(strip(-300.0, y), Affine::IDENTITY), (strip(y, y + down + drop), low(open))];
    let new = vec![Line::polyline([end(&inner.2), inner.3, side.3, end(&side.2)])];
    let whole = vec![(strip(-300.0, 300.0), Affine::IDENTITY)];
    Ok(Knee { parts: vec![("Vorderhose oben mit Knie", knee, moves, new), ("Vorderhose unten", leg, whole, vec![seam])] })
}

fn darts(w: &Work<'_>, t: &Tube<'_>, y: f64) -> Res<Knee> {
    let (top, bottom) = ([w.get("topSide"), w.get("topIn")], [w.get("lowSide"), w.get("lowIn")]);
    let (first, apart, wide, drop, open) = (w.get("dartFirst"), w.get("dartApart"), w.get("dartLong"), w.get("dartDrop"), w.get("dartOpen"));
    let count = w.count("dartCount");
    if wide < drop + 0.5 {
        return Err(DARTS.into());
    }
    let level = |k: usize| y - top[0] + first + apart * k as f64;
    let one = |i: usize| -> Res<_> {
        let out = if i == 0 { -1.0 } else { 1.0 };
        let seam = t.seam(i);
        let (a, b) = (on(t, i, y - top[i])?.0, on(t, i, y + bottom[i])?.0);
        let begins = (0..count).map(|k| on(t, i, level(k))).collect::<Res<Vec<_>>>()?;
        let mut stops = vec![a];
        stops.extend(begins.iter().map(|p| p.0));
        stops.push(b);
        if stops.windows(2).any(|w| matches!(w, [p, q] if q - p < 0.8)) {
            return Err(DARTS.into());
        }
        let bits: Vec<Line> = stops.windows(2).filter_map(|w| if let [p, q] = w { part(seam, *p, *q) } else { None }).collect();
        let across = Vec2::new(-out * (wide * wide - drop * drop).sqrt(), drop);
        let mut made = vec![bits.first().cloned().ok_or(NO_ROOM)?];
        let mut tips = vec![];
        for (k, bit) in bits.iter().enumerate().skip(1) {
            let lower = open * k as f64;
            let (_, begin) = begins.get(k - 1).copied().ok_or(NO_ROOM)?;
            let tip = begin + across + Vec2::new(0.0, lower - open);
            let to = end(bit) + Vec2::new(0.0, lower);
            // As far from the tip as the upper leg, and from the next dart as it was.
            let chord = start(bit).distance(end(bit));
            let near = start(bit) + Vec2::new(0.0, lower);
            let found = circles(tip, wide, to, chord).ok_or(DARTS)?;
            let [p, q] = found;
            let m = if p.distance(near) < q.distance(near) { p } else { q };
            tips.push(tip);
            made.push(turned_to(bit, m, to));
        }
        Ok((made, tips, [a, b]))
    };
    let (side, inner) = (one(0)?, one(1)?);
    if side.1.iter().zip(&inner.1).any(|(a, b)| a.x > b.x - 1.0) {
        return Err("The darts meet in the middle: make them shorter".into());
    }
    let edge = |(made, tips, _): &(Vec<Line>, Vec<Point>, [f64; 2])| {
        let mut all = vec![];
        for (k, l) in made.iter().enumerate() {
            if let (Some(tip), Some(before)) = (k.checked_sub(1).and_then(|k| tips.get(k)), k.checked_sub(1).and_then(|k| made.get(k))) {
                all.push(Line::polyline([end(before), *tip, start(l)]));
            }
            all.push(l.clone());
        }
        chain(&all.iter().collect::<Vec<_>>())
    };
    let (left, right) = (edge(&side), edge(&inner));
    let upper = straight(start(&left), start(&right));
    let lower = straight(end(&right), end(&left));
    let knee = close(&[&upper, &right, &lower, &backwards(&left)]);
    let ends = |i: usize, [a, b]: [f64; 2]| -> Res<[Line; 2]> { Ok([halved(t.seam(i), a)?[0].clone(), halved(t.seam(i), b)?[1].clone()]) };
    let ([s0, s1], [i0, i1]) = (ends(0, side.2)?, ends(1, inner.2)?);
    let above = close(&[&t.top, &i0, &backwards(&upper), &backwards(&s0)]);
    let last = straight(start(&s1), start(&i1));
    let leg = close(&[&last, &i1, &t.hem, &backwards(&s1)]);
    let moves = (0..=count)
        .map(|k| {
            let from = if k == 0 { -300.0 } else { level(k - 1) + drop };
            let to = if k == count { 300.0 } else { level(k) + drop };
            (strip(from, to), low(open * k as f64))
        })
        .collect();
    let whole = || vec![(strip(-300.0, 300.0), Affine::IDENTITY)];
    Ok(Knee {
        parts: vec![
            ("Vorderhose oben", above, whole(), vec![upper.clone()]),
            ("Knieteil vorne", knee, moves, vec![upper, lower]),
            ("Vorderhose unten", leg, whole(), vec![last]),
        ],
    })
}

/// `line` from `a` to `b`, which are as far from each other as its own ends.
fn turned_to(line: &Line, a: Point, b: Point) -> Line {
    let (v, u) = (end(line) - start(line), b - a);
    let turn = Affine::rotate(v.cross(u).atan2(v.dot(u)));
    line.turned(Affine::translate(a.to_vec2()) * turn * Affine::translate(-start(line).to_vec2()))
}

/// The back in two parts, and the lengths of the edges that are sewn to each other.
fn hollow(w: &Work<'_>, t: &Tube<'_>) -> Res<(Vec<Part>, [f64; 2])> {
    let y = t.knee.ok_or(NO_KNEE)? + w.get("hollowLow");
    let deep = w.get("hollowDeep");
    let ((a, p), (b, q)) = (on(t, 0, y)?, on(t, 1, y)?);
    let ([s0, s1], [i0, i1]) = (halved(&t.side, a)?, halved(&t.inseam, b)?);
    let lens = w.count(HOLLOW) == 0;
    let above = arched(p, q, if lens { 0.5 * deep } else { deep });
    let (begin, s1, i1) = if lens {
        (arched(p, q, -0.5 * deep), s1, i1)
    } else {
        // The straight edge gets as long as the bent one, by half at each seam.
        let more = 0.5 * (long(&above) - p.distance(q));
        let wide = |l: &Line, by: Vec2| -> Res<Line> {
            let [upper, rest] = cut(l, (0.8 * long(l)).min(25.0)).ok_or(NO_ROOM)?;
            let upper = backwards(&stretched(&backwards(&pulled_at_start(&upper, by)), long(&upper)));
            Ok(chain(&[&upper, &rest]))
        };
        let way = (q - p).normalize();
        let (s, i) = (wide(&s1, -way * more)?, wide(&i1, way * more)?);
        (straight(start(&s), start(&i)), s, i)
    };
    let whole: Moves = vec![(strip(-300.0, 300.0), Affine::IDENTITY)];
    let upper = close(&[&t.top, &i0, &backwards(&above), &backwards(&s0)]);
    let lower = close(&[&begin, &i1, &t.hem, &backwards(&s1)]);
    let mut parts = vec![t.part("Hinterhose oben", &upper, &whole, &[&above])?, t.part("Hinterhose unten", &lower, &whole, &[&begin])?];
    for (part, l) in parts.iter_mut().zip([&above, &begin]) {
        part.notches.push(t.to.inverse() * at(l, 0.5 * long(l)).ok_or(NO_ROOM)?);
    }
    Ok((parts, [long(&above), long(&begin)]))
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let front = Tube::of(w, 0)?;
    let y = front.knee.ok_or(NO_KNEE)?;
    let form = w.count(FORM);
    let made = if form == 0 { corners(w, &front, y)? } else { darts(w, &front, y)? };
    let mut out = Outcome::default();
    let sewn = |i: usize| long(front.seam(i));
    out.say("Side seam of the front, darts closed", sewn(0), Unit::Cm);
    out.say("Inner seam of the front, darts closed", sewn(1), Unit::Cm);
    let more = if form == 0 { 2.0 * w.get("cornerOpen") } else { w.get("dartOpen") * w.count("dartCount") as f64 };
    out.say("Longer over the knee by", more, Unit::Cm);
    for (name, outline, moves, new) in &made.parts {
        let part = front.part(name, outline, moves, &new.iter().collect::<Vec<_>>())?;
        out.parts.push(part);
    }
    if let Some((t, _)) = w.taken(1).filter(|_| w.count(HOLLOW) < 2) {
        if t.piece == front.piece {
            return Err("Front and back must be two pieces".into());
        }
        let back = Tube::of(w, 1)?;
        out.say("Side seam of the back", long(&back.side), Unit::Cm);
        out.say("Inner seam of the back", long(&back.inseam), Unit::Cm);
        let (parts, [a, b]) = hollow(w, &back)?;
        out.say("New seam of the back, upper part", a, Unit::Cm);
        out.say("New seam of the back, lower part", b, Unit::Cm);
        out.parts.extend(parts);
    }
    out.notes.push("Sew the darts first: with them closed the seams are as long as before");
    Ok(out)
}
