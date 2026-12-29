//! Changes to a set-in sleeve alone: fuller, flared, with a lower cap, or divided along the arm.

use kurbo::{Affine, Point, Vec2};

use super::laid::{sewn, sleeve};
use super::set_in::{Arm, dart_in};
use super::walk::along;
use super::{BACK, CAP, FRONT, found, fuller, notches, share, swapped};
use crate::book::clicks::within;
use crate::book::{Ask, Drawn, Field, Kind, Look, NO_ROOM, Outcome, Part, Pick, Unit, Work};
use crate::cut::divide_at;
use crate::lay_on::run::{arrives, at, between, chain, close, curve, cut, end, far_along, long, pulled, pulled_at_start, solve, start, straight};
use crate::shape::{Line, Node, backwards, bowed, crosses_itself, inside};
use crate::split::meetings;

pub const FULLER: &str = "Fuller Sleeves";
pub const CHANGED: &str = "Changes to the Sleeve";
/// The elbow is about this far down the upper arm.
const ELBOW: f64 = 0.55;

pub fn asks() -> Vec<Ask> {
    // With the armholes, the ease of the cap is told as well.
    vec![Ask::one(Pick::Seam, CAP), Ask::maybe(Pick::Seam, FRONT), Ask::maybe(Pick::Seam, BACK)]
}

pub fn kinds() -> Vec<Kind> {
    let one = |key, label, about, fields| Kind { key, label, chapter: CHANGED, about, asks: asks(), fields };
    let mut all = fuller::kinds();
    all.extend([
        one(
            "trumpet",
            "Trumpet Sleeve",
            "Both seams swing out from the elbow to the hem.",
            vec![
                Field::cm("flare", "Flare at Each Seam", 3.0, 0.5, 15.0),
                Field::cm("begin", "Flare Begins Above the Hem", 22.0, 5.0, 45.0),
                Field::cm("drop", "Lower the Hem in the Middle by", 0.0, 0.0, 5.0),
            ],
        ),
        one(
            "capHeight",
            "Lower or Higher Cap",
            "The cap gets lower and the sleeve wider, or the other way round; the cap stays as long as it is.",
            vec![Field::cm("lower", "Lower the Cap by", 2.5, -4.0, 9.0), Field::tick("hem", "Widen the Hem as Well", true)],
        ),
        one(
            "elbowDart",
            "Elbow Dart into the Sleeve Seam",
            "The dart from the hem to the elbow is closed and opened in the back seam instead, or its width goes into the hem.",
            super::elbow::fields(),
        ),
        one(
            "twoPiece",
            "Sleeve in Two Parts",
            "A seam from the cap through the elbow to the hem takes up the elbow dart and gives room for the arm.",
            vec![
                Field::cm("above", "Seam Above the Back Notch", 3.5, 0.0, 9.0),
                Field::cm("bow", "Seam Bends Out at the Upper Arm by", 1.0, 0.0, 3.0),
                Field::number("behind", "Part of the Hem Behind the Seam, without a Dart", Unit::Percent, 30.0, 10.0, 60.0),
            ],
        ),
        one(
            "upperSeam",
            "Seam along the Upper Arm",
            "The sleeve is divided from the top to the hem, and the ease of the cap is taken out in the seam.",
            vec![
                Field::choice("fit", "How Much Is Taken Out", &[("take", "This Much"), ("ease", "As the Armholes Ask")]),
                Field::cm("take", "Take Out at the Cap", 2.5, 0.0, 6.0).with("fit", 0),
                Field::cm("ease", "Ease That Stays in the Cap", 1.5, 0.0, 6.0).with("fit", 1),
                Field::cm("bow", "Seam Bends Out at the Upper Arm by", 0.4, 0.0, 2.0),
                Field::cm("ahead", "Seam Ends Further Forward at the Hem by", 0.0, 0.0, 4.0),
            ],
        ),
    ]);
    all.push(super::pad::kind());
    for k in &mut all {
        k.fields.extend(notches(false));
        k.fields.push(swapped());
    }
    all
}

pub fn run(w: &Work<'_>) -> Result<Outcome, String> {
    let of = |i: usize| w.taken(i).map(|(t, g)| found::body(t, g, i - 1, share(w), 0)).transpose();
    let holes = [of(1)?, of(2)?];
    let round = match &holes {
        [Some(f), Some(b)] => Some([f, b]),
        _ => None,
    };
    let arm = sleeve(w, 0, None)?;
    let mut arm = Arm::of(&arm)?;
    let around = round.map(|h| h.iter().map(|b| b.armhole).sum::<f64>());
    let key = w.kind.key;
    if fuller::has(key) {
        return fuller::run(w, &mut arm, around);
    }
    let before = arm.cap_length();
    let mut out = match key {
        "trumpet" => trumpet(w, &mut arm)?,
        "capHeight" => cap_height(w, &mut arm)?,
        "elbowDart" => super::elbow::run(w, &mut arm)?,
        super::pad::KEY => super::pad::run(w, &mut arm, around)?,
        "twoPiece" => two_piece(w, &arm)?,
        _ => upper_seam(w, &arm, around)?,
    };
    // The parts of a divided sleeve say how long their caps are themselves.
    let cap = if out.parts.is_empty() { arm.cap_length() } else { out.says.iter().find(|s| s.label == CAPS).map_or(before, |s| s.value) };
    if out.parts.is_empty() {
        out.say("Cap of the sleeve", cap, Unit::Cm);
        arm.seams_said(&mut out);
        arm.sound()?;
        out.changes.push(arm.change());
    }
    if let Some(around) = around {
        out.say("Both armholes", around, Unit::Cm);
        out.say("Ease of the cap", cap - around, Unit::Cm);
    }
    Ok(out)
}

const CAPS: &str = "Cap of both parts";

/// Below the elbow each seam swings out and stays as long as it is.
fn trumpet(w: &Work<'_>, arm: &mut Arm) -> Result<Outcome, String> {
    let (flare, begin) = (w.get("flare"), w.get("begin"));
    let mut out = Outcome::default();
    if Arm::fill(&mut arm.now.hem) {
        out.notes.push("The elbow dart was left out: its width goes into the hem");
    }
    let middle = arm.middle;
    // Down to the hem.
    let swung = |run: &Line| {
        let whole = long(run);
        let [upper, lower] =
            cut(run, whole - begin).filter(|_| begin < 0.95 * whole).ok_or("The sleeve is too short for this: begin the flare nearer to the hem")?;
        if dart_in(&lower).is_some() {
            return Err("A dart lies in the sleeve seam: close it or move it first".to_owned());
        }
        let (z, hem) = (end(&upper), end(&lower));
        let chord = hem - z;
        let square = Vec2::new(-chord.y, chord.x).normalize();
        let square = if square.dot(middle - hem) > 0.0 { -square } else { square };
        let (to, into) = ((chord + square * flare).normalize(), (chord + square * (2.0 * flare)).normalize());
        let along = arrives(&upper);
        let made = |far: f64| curve(z, along, z + to * far, into);
        let far =
            solve(|far| Some(long(&made(far)) - long(&lower)), chord.hypot(), 0.2, [0.3 * chord.hypot(), 1.5 * chord.hypot()]).ok_or(NO_ROOM)?;
        Ok(chain(&[&upper, &made(far)]))
    };
    out.say("Hem before", sewn(&arm.now.hem), Unit::Cm);
    let back = swung(&arm.now.back)?;
    let front = backwards(&swung(&backwards(&arm.now.front))?);
    arm.now.hem = straight(end(&back), start(&front));
    (arm.now.back, arm.now.front) = (back, front);
    // The hem hangs at least as low as it did.
    arm.new_hem(w.get("drop"));
    out.say("Hem", long(&arm.now.hem), Unit::Cm);
    Ok(out)
}

/// The cap pressed down and pulled out to the sides, each half as long as it was.
fn cap_height(w: &Work<'_>, arm: &mut Arm) -> Result<Outcome, String> {
    let lower = w.get("lower");
    let mut out = Outcome::default();
    let up = arm.up();
    let a = start(&arm.now.cap);
    let across = (end(&arm.now.cap) - a).normalize();
    let high = (arm.top - a).dot(up);
    if high - lower < 2.0 {
        return Err(NO_ROOM.into());
    }
    let press = (high - lower) / high;
    let [front, back] = cut(&arm.now.cap, along(&arm.now.cap, arm.top).ok_or(NO_ROOM)?).ok_or(NO_ROOM)?;
    let top = arm.top - up * lower;
    // Seen from the top: `wide` to the sides and pressed up and down.
    let frame = Affine::new([across.x, across.y, up.x, up.y, 0.0, 0.0]);
    let by = |wide: f64| {
        Affine::translate(top.to_vec2()) * frame * Affine::scale_non_uniform(wide, press) * frame.inverse() * Affine::translate(-arm.top.to_vec2())
    };
    let half = |l: &Line| {
        let wide = solve(|x| Some(long(&l.turned(by(x))) - long(l)), 1.0, 0.05, [0.2, 3.0]).ok_or(NO_ROOM)?;
        Ok::<_, String>(by(wide))
    };
    let (of_front, of_back) = (half(&front)?, half(&back)?);
    let (out_f, out_b) = (of_front * a - a, of_back * end(&back) - end(&back));
    let far = |arm: &Arm| arm.top.distance(arm.middle);
    out.say("Top of the cap to the hem before", far(arm), Unit::Cm);
    out.say("Cap height before", high, Unit::Cm);
    out.say("Width at the underarm before", a.distance(end(&back)), Unit::Cm);
    arm.now.cap = chain(&[&front.turned(of_front), &back.turned(of_back)]);
    arm.notches = [of_front * arm.notches[0], of_back * arm.notches[1]];
    arm.top = top;
    if w.on("hem") {
        // Both seams go out as they are, and the hem goes along up to its dart or its middle.
        arm.now.back = arm.now.back.turned(Affine::translate(out_b));
        arm.now.front = arm.now.front.turned(Affine::translate(out_f));
        let hem = &arm.now.hem;
        arm.now.hem = match dart_in(hem) {
            Some(i) => {
                let n = hem.nodes.len() - 1;
                chain(&[&pulled_at_start(&open_part(hem, 0, i - 1), out_b), &open_part(hem, i - 1, i + 1), &pulled(&open_part(hem, i + 1, n), out_f)])
            }
            None => {
                let [first, last] = cut(hem, far_along(hem, arm.middle)).ok_or(NO_ROOM)?;
                chain(&[&pulled_at_start(&first, out_b), &pulled(&last, out_f)])
            }
        };
    } else {
        arm.now.back = pulled_at_start(&arm.now.back, out_b);
        arm.now.front = pulled(&arm.now.front, out_f);
    }
    out.say("Top of the cap to the hem", far(arm), Unit::Cm);
    out.say("Cap height", high - lower, Unit::Cm);
    out.say("Width at the underarm", start(&arm.now.cap).distance(end(&arm.now.cap)), Unit::Cm);
    if lower.abs() > 0.0 {
        out.notes
            .push("The sleeve changes in length by as much as its cap. Lengthen or shorten it at the hem if the shoulder does not change with it");
    }
    Ok(out)
}

/// The points `from` to `to` of an open line; one point when they are the same.
fn open_part(line: &Line, from: usize, to: usize) -> Line {
    if from == to {
        return Line { nodes: line.nodes.get(from).map(|n| Node::corner(n.p)).into_iter().collect(), closed: false };
    }
    between(&Line { closed: true, ..line.clone() }, from, to)
}

/// The straight line from `a` to `b` bent `by` to the side of `to`.
fn bent(a: Point, b: Point, by: f64, to: Vec2) -> Line {
    let v = b - a;
    let square = Vec2::new(-v.y, v.x).normalize();
    let square = if square.dot(to) < 0.0 { -square } else { square };
    if by <= 0.0 {
        return straight(a, b);
    }
    let c = bowed(&kurbo::CubicBez::new(a, a.lerp(b, 1.0 / 3.0), a.lerp(b, 2.0 / 3.0), b), 0.5, a.midpoint(b) + square * by);
    Line { nodes: vec![Node::new(c.p0, c.p0, c.p1), Node::new(c.p3, c.p2, c.p3)], closed: false }
}

/// A seam that divides the sleeve: its edge on the part with the front and on the one with the back, each
/// down from the cap, and what of the hem goes with each.
pub struct Seam {
    pub front: Line,
    pub back: Line,
    pub hem_front: Line,
    pub hem_back: Line,
}

fn two_piece(w: &Work<'_>, arm: &Arm) -> Result<Outcome, String> {
    let cap = &arm.now.cap;
    let from = along(cap, arm.notches[1]).ok_or(NO_ROOM)? - w.get("above");
    let begins = at(cap, from).filter(|_| from > 1.0).ok_or(NO_ROOM)?;
    let hem = &arm.now.hem;
    let across = end(cap) - start(cap);
    let bow = w.get("bow");
    let seam = if let Some(i) = dart_in(hem) {
        let n = hem.nodes.len() - 1;
        let tip = hem.nodes.get(i).map(|n| n.p).ok_or(NO_ROOM)?;
        let edge = |to: Vec2, leg: Line| chain(&[&bent(begins, tip, bow, to), &leg]);
        Seam {
            front: edge(across, open_part(hem, i, i + 1)),
            back: edge(-across, backwards(&open_part(hem, i - 1, i))),
            hem_front: open_part(hem, i + 1, n),
            hem_back: open_part(hem, 0, i - 1),
        }
    } else {
        let [hem_back, hem_front] = cut(hem, 0.01 * w.get("behind") * long(hem)).ok_or(NO_ROOM)?;
        let ends = end(&hem_back);
        let elbow = begins.lerp(ends, ELBOW);
        let edge = |to: Vec2| chain(&[&bent(begins, elbow, bow, to), &straight(elbow, ends)]);
        Seam { front: edge(across), back: edge(-across), hem_front, hem_back }
    };
    let [first, last] = cut(cap, from).ok_or(NO_ROOM)?;
    divided(arm, &seam, &first, &last, ["Ärmel vorderes Teil", "Ärmel hinteres Teil"])
}

fn upper_seam(w: &Work<'_>, arm: &Arm, armholes: Option<f64>) -> Result<Outcome, String> {
    let cap = &arm.now.cap;
    let top = along(cap, arm.top).ok_or(NO_ROOM)?;
    let half = if w.count("fit") == 1 {
        let hole = armholes.ok_or("Click both armholes too: the cap is made to fit them")?;
        let much = long(cap) - hole - w.get("ease");
        if much < 0.0 {
            return Err("The cap has no more ease than that: nothing is left to take out".into());
        }
        0.5 * much
    } else {
        0.5 * w.get("take")
    };
    let elbow = at(&arm.upper(), ELBOW * long(&arm.upper())).ok_or(NO_ROOM)?;
    // So far beside the top that both edges are equally long.
    let ends = |by: f64| Some((at(cap, top - half + by)?, at(cap, top + half + by)?));
    let off = |by: f64| ends(by).map(|(f, b)| f.distance(elbow) - b.distance(elbow));
    let by = if half > 0.0 { solve(off, 0.0, 0.1, [-4.0 * half, 4.0 * half]).ok_or(NO_ROOM)? } else { 0.0 };
    let (front, back) = ends(by).ok_or(NO_ROOM)?;
    let across = end(cap) - start(cap);
    let bow = w.get("bow");
    let [hem_back, hem_front] = cut(&arm.now.hem, far_along(&arm.now.hem, arm.middle) + w.get("ahead")).ok_or(NO_ROOM)?;
    let low = straight(elbow, end(&hem_back));
    let edge = |from: Point, to: Vec2| chain(&[&bent(from, elbow, bow, to), &low]);
    let seam = Seam { front: edge(front, across), back: edge(back, -across), hem_front, hem_back };
    let [first, _] = cut(cap, top - half + by).ok_or(NO_ROOM)?;
    let [_, last] = cut(cap, top + half + by).ok_or(NO_ROOM)?;
    divided(arm, &seam, &first, &last, ["Ärmel vorne", "Ärmel hinten"])
}

/// The two parts, the one with the front first.
pub fn divided(arm: &Arm, seam: &Seam, cap_front: &Line, cap_back: &Line, names: [&str; 2]) -> Result<Outcome, String> {
    let front = close(&[cap_front, &seam.front, &seam.hem_front, &arm.now.front]);
    let back = close(&[cap_back, &arm.now.back, &seam.hem_back, &backwards(&seam.back)]);
    let edges = [&seam.front, &seam.back];
    let mut out = Outcome::default();
    out.say(CAPS, long(cap_front) + long(cap_back), Unit::Cm);
    out.say("New seam, front part", long(&seam.front), Unit::Cm);
    out.say("New seam, back part", long(&seam.back), Unit::Cm);
    out.say("Sleeve seam, front edge", sewn(&arm.now.front), Unit::Cm);
    out.say("Sleeve seam, back edge", sewn(&arm.now.back), Unit::Cm);
    let grain = (arm.middle - arm.top).normalize();
    for ((outline, name), edge) in [front, back].into_iter().zip(names).zip(edges) {
        if crosses_itself(&outline) {
            return Err(NO_ROOM.into());
        }
        let mut part = Part::new(name, outline);
        // The seam is new: it has no place on the old edge.
        let on_seam =
            |i: usize| part.outline.segment(i).is_some_and(|s| edge.nearest(kurbo::ParamCurve::eval(&s, 0.5)).is_some_and(|n| n.distance < 1e-4));
        let from = arm.origins(&part.outline).into_iter().enumerate().map(|(i, s)| s.filter(|_| !on_seam(i))).collect();
        part.from = Some((arm.number(), from));
        part.count = 2;
        part.grain = Some((within(&part.outline), grain));
        let region = part.outline.to_path();
        for l in &arm.inner {
            let pieces = divide_at(&l.line, &meetings(&l.line, edge));
            let on = |l: &Line| at(l, 0.5 * long(l)).is_some_and(|p| inside(&region, p));
            part.lines.extend(pieces.into_iter().filter(on).map(|line| Drawn { line, name: "Hilfslinie", look: Look::Plain }));
        }
        let near = |p: &Point| part.outline.nearest(*p).is_some_and(|n| n.distance < 0.01);
        part.notches = arm.notches.iter().chain([&arm.top]).copied().filter(near).collect();
        // Where the seam bends out, both edges are sewn together evenly.
        part.notches.extend([0.25, 0.6].into_iter().filter_map(|t| at(edge, t * long(edge))));
        out.parts.push(part);
    }
    Ok(out)
}
