//! Pleats across a yoke, the piece below it and the sleeve that meet at every seam, so that they make diamonds.

use kurbo::{Point, Vec2};

use super::cloth::no_room;
use crate::book::darts::shared::{Res, said};
use crate::book::details::draw::kind;
use crate::book::pleats::common::{change, laid_length, say_cloth};
use crate::book::{Ask, Field, Given, Kind, NO_ROOM, Outcome, Pick, Taken, Unit, Work};
use crate::cut::dart_tips;
use crate::lay_on::run::{at, between, end, long, start};
use crate::measure::{Seam, seams};
use crate::pleats::{Hand, Kind as How, Pleat, Pleated, lay};
use crate::shape::{Line, backwards};
use crate::split::crossings;

const YOKE: &str = "A yoke needs a shoulder edge, a neck, a centre and a lower edge";
const BODY: &str = "The piece below the yoke needs an upper edge, a centre, a side seam and a hem";
const SLEEVE: &str = "The half of a sleeve needs the edge over the arm, a hem, an underarm seam and an upper edge";
const EARLY: &str = "Some pleats end in the armhole, because it reaches far down below the yoke";
const ALONG: &str = "A pleat runs along the armhole: put the first pleat farther from the armhole, or lay less cloth in each pleat";
const DARTED: &str = "An open dart is in the way of the pleats: use a loose front and back without darts, or close the dart first";

pub fn kind_of() -> Kind {
    kind(
        ("diamondPleats", "Diamond Pleats over Yoke, Body and Sleeve"),
        super::OVERLAID,
        "Pleats run up the yoke and slant down over body and sleeve; they meet at every seam, so that they make diamonds.",
        vec![
            Ask::one(Pick::Seam, "Edge of the front yoke over shoulder and arm"),
            Ask::one(Pick::Seam, "Upper edge of the front, below the yoke"),
            Ask::maybe(Pick::Seam, "Edge of the front sleeve half over the arm"),
            Ask::maybe(Pick::Seam, "Edge of the back yoke over shoulder and arm"),
            Ask::maybe(Pick::Seam, "Upper edge of the back, below the yoke"),
            Ask::maybe(Pick::Seam, "Edge of the back sleeve half over the arm"),
        ],
        vec![
            Field::count("overArm", "Pleats from the Yoke onto the Sleeve", 2.0, 1.0, 6.0),
            Field::count("overBody", "Pleats from the Yoke onto the Body", 4.0, 1.0, 12.0),
            Field::count("downArm", "More Pleats down the Sleeve", 3.0, 0.0, 10.0),
            Field::cm("pleatDeep", "Cloth in Each Pleat", 4.0, 0.4, 12.0),
            Field::cm("pastFront", "First Pleat beside the Front Armhole by", 2.0, 0.0, 15.0),
            Field::cm("pastBack", "First Pleat beside the Back Armhole by", 2.5, 0.0, 15.0),
            Field::cm("freeSide", "Side Seam without Pleats above the Hem", 9.2, 0.0, 60.0),
        ],
    )
}

/// The seams of a piece, walked from the one that was clicked.
struct Walk<'a> {
    outline: &'a Line,
    all: Vec<Seam>,
    at: usize,
}

impl<'a> Walk<'a> {
    fn of((t, given): (&Taken, &'a Given), wrong: &str) -> Res<Self> {
        let outline = &given.piece.outline;
        let all = seams(outline);
        if !outline.closed || all.len() < 4 || t.seam >= all.len() {
            return Err(wrong.into());
        }
        Ok(Self { outline, all, at: t.seam })
    }

    /// The seam `k` further on, or back when `on` is not set, running that way.
    fn run(&self, on: bool, k: usize) -> Line {
        let n = self.all.len();
        let i = if on { self.at + k } else { self.at + n * (1 + k / n) - k } % n;
        let l = self.all.get(i).map_or_else(Line::default, |s| between(self.outline, s.from, s.to));
        if on { l } else { backwards(&l) }
    }

    /// Where a line from `p` on leaves the piece.
    fn across(&self, p: Point, v: Vec2) -> Option<Point> {
        let ray = Line::polyline([p, p + v.normalize() * 300.0]);
        crossings(self.outline, &ray).into_iter().filter(|q| q.distance(p) > 0.5).min_by(|a, b| a.distance(p).total_cmp(&b.distance(p)))
    }
}

/// Where the pleats meet the seams, given by the front.
struct Plan {
    arm: usize,
    body: usize,
    /// From the end of the yoke over the arm from one pleat to the next.
    step: f64,
    /// From the underarm down along the side seam.
    side: Vec<f64>,
}

type Lines = Vec<[Point; 2]>;

fn place(l: &Line, cm: f64) -> Res<Point> {
    at(l, cm).filter(|_| cm > 0.0 && cm < long(l)).ok_or_else(|| "The seams are too short for so many pleats".into())
}

/// How far the pleats of the body are from the armhole along its upper edge.
fn beside(top: f64, past: f64, count: usize) -> Vec<f64> {
    (0..count).map(|k| past + (top - past) * k as f64 / count as f64).collect()
}

/// The pleats of a yoke. `top` is the length of the edge of the body it is sewn to. They point to the arm.
fn yoke(w: &Walk<'_>, p: &Plan, top: f64, past: f64) -> Res<(Lines, Point, Line)> {
    let on = long(&w.run(true, 1)) > long(&w.run(false, 1));
    // Both from the end over the arm.
    let (upper, lower) = (backwards(&w.run(on, 0)), w.run(on, 1));
    let mark = long(&lower) - top;
    if mark < 0.5 {
        return Err("The upper edge of the body must be shorter than the lower edge of the yoke".into());
    }
    if p.step * p.arm as f64 > mark + past {
        return Err("The sleeve part of the yoke is too short for these pleats".into());
    }
    let low = (1..=p.arm).map(|i| p.step * i as f64).chain(beside(top, past, p.body).into_iter().map(|cm| mark + cm));
    let mut out: Lines = vec![];
    for (i, cm) in low.enumerate() {
        let from = place(&lower, cm)?;
        let to = if i + 1 < p.arm + p.body {
            place(&upper, p.step * (i + 1) as f64)?
        } else {
            // The last one lies beside the shoulder and runs up to the neck.
            let v = out.last().map_or(Vec2::ZERO, |[a, b]| *b - *a);
            w.across(from, v).ok_or(YOKE)?
        };
        out.push([from, to]);
    }
    Ok((out, start(&lower), lower))
}

/// The upper edge of a body from the armhole to the centre, and its side seam from the top down.
fn body(w: &Walk<'_>) -> Res<(Line, Line)> {
    let on = long(&w.run(true, 1)) < long(&w.run(false, 1));
    let top = backwards(&w.run(on, 0));
    let down = |l: &Line| (end(l) - start(l)).normalize();
    let centre = w.run(!on, 1);
    // Between the upper edge and the side seam can lie the rest of the armhole; after the side seam comes the hem.
    let second = w.run(on, 2);
    let side = if long(&second) > 5.0 && down(&second).dot(down(&centre)) > 0.7 { second } else { w.run(on, 1) };
    if long(&side) < 5.0 || down(&side).dot(down(&centre)) < 0.7 {
        return Err(if dart_tips(w.outline).is_empty() { BODY } else { DARTED }.into());
    }
    Ok((top, side))
}

/// The pleats of a body, and whether one ends in the armhole because a hollow armhole lies between it and the side seam.
fn body_lines(w: &Walk<'_>, (top, side): &(Line, Line), p: &Plan, past: f64) -> Res<(Lines, bool)> {
    let edge = beside(long(top), past, p.body);
    let mut early = false;
    let mut line = |a: f64, b: f64| {
        let (from, to) = (place(top, a)?, place(side, b)?);
        let out = w.across(from, to - from).filter(|q| q.distance(to) > 0.5 && q.distance(from) < to.distance(from));
        early |= out.is_some();
        Ok([from, out.unwrap_or(to)])
    };
    let lines = edge.iter().zip(&p.side).map(|(a, b)| line(*a, *b)).collect::<Res<Lines>>()?;
    Ok((lines, early))
}

/// The pleats of half a sleeve, and the upper end of its edge over the arm. `mark` is how much of the yoke its upper edge is
/// sewn to.
fn sleeve(w: &Walk<'_>, p: &Plan, more: usize, mark: Option<f64>) -> Res<(Lines, Point, f64)> {
    let on = match mark {
        Some(cm) => (long(&w.run(true, 1)) - cm).abs() < (long(&w.run(false, 1)) - cm).abs(),
        // Behind the upper edge comes the rest of the armhole, behind the hem the long underarm seam.
        None => long(&w.run(true, 2)) < long(&w.run(false, 2)),
    };
    let (over, top) = (backwards(&w.run(on, 0)), w.run(on, 1));
    let taken = p.step * p.arm as f64;
    let rest = (long(&over) - taken) / (more + 1) as f64;
    if rest < 1.0 {
        return Err("The edge over the arm is too short for so many pleats".into());
    }
    let mut out: Lines = vec![];
    for i in 1..=p.arm {
        let cm = p.step * i as f64;
        let to = at(&top, cm).filter(|_| cm < long(&top)).ok_or("The upper edge of the sleeve is too short for these pleats")?;
        out.push([place(&over, cm)?, to]);
    }
    let v = out.last().map_or(Vec2::ZERO, |[a, b]| *b - *a);
    for i in 1..=more {
        let from = place(&over, taken + rest * i as f64)?;
        out.push([from, w.across(from, v).ok_or(SLEEVE)?]);
    }
    Ok((out, start(&over), long(&top)))
}

/// Lay the pleats of a piece so that their arrows point to `to`; the part farthest from there stays.
fn laid(given: &Given, lines: &Lines, to: Point, deep: f64) -> Res<Pleated> {
    let pleats: Vec<Pleat> = lines.iter().map(|[a, b]| Pleat::new(*a, *b, How::OneWay { under: Hand::of(*a, *b, to).other() }, [deep; 2])).collect();
    let nodes = given.piece.outline.nodes.iter().map(|n| n.p);
    let last = lines.last().map_or(to, |[a, b]| a.midpoint(*b));
    let hold = nodes.max_by(|a, b| a.distance(to).total_cmp(&b.distance(to))).map(|p| p.lerp(last, 0.02));
    lay(&given.piece, &pleats, hold, 0.1).map_err(said)
}

const SAYS: [[&str; 3]; 2] = [
    ["Lower edge of the front yoke", "The same with its pleats laid", "Upper edges of front and sleeve"],
    ["Lower edge of the back yoke", "The same, back, with its pleats laid", "Upper edges of back and sleeve"],
];

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let walk = |i: usize, wrong: &str| w.taken(i).map(|t| Walk::of(t, wrong)).transpose();
    let (one, front) = (walk(0, YOKE)?.ok_or_else(no_room)?, walk(1, BODY)?.ok_or_else(no_room)?);
    let (arm, count) = (w.count("overArm"), w.count("overBody"));
    let (_, side) = body(&front)?;
    let down = long(&side) - w.get("freeSide");
    if down < 1.0 {
        return Err("The side seam is too short for this".into());
    }
    let plan = Plan {
        arm,
        body: count,
        step: long(&one.run(true, 0)) / (arm + count) as f64,
        side: (1..=count).map(|k| down * k as f64 / count as f64).collect(),
    };
    let deep = w.get("pleatDeep");
    let mut out = Outcome::default();
    let mut used: Vec<usize> = vec![];
    let mut add = |out: &mut Outcome, i: usize, lines: &Lines, to: Point| -> Res<Pleated> {
        let (t, given) = w.taken(i).ok_or_else(no_room)?;
        if used.contains(&t.piece) {
            return Err("Click each piece only once".into());
        }
        used.push(t.piece);
        let made = laid(given, lines, to, deep)?;
        out.changes.push(change(t.piece, &made));
        Ok(made)
    };
    let mut first = None;
    for (half, says) in SAYS.iter().enumerate() {
        let past = w.get(if half == 0 { "pastFront" } else { "pastBack" });
        let i = 3 * half;
        let (upper, below) = (walk(i, YOKE)?, walk(i + 1, BODY)?);
        let edges = below.as_ref().map(body).transpose()?;
        let mut mark = None;
        let mut tops = edges.as_ref().map(|e| long(&e.0));
        if let Some(yoke_walk) = &upper {
            let top = tops.ok_or("Click the upper edge of the back too: it says where the armhole meets the yoke")?;
            let (lines, to, lower) = yoke(yoke_walk, &plan, top, past)?;
            let made = add(&mut out, i, &lines, to)?;
            let seam = seams(yoke_walk.outline).into_iter().find(|s| {
                let ends = [s.start, s.end];
                ends.iter().any(|p| p.distance(start(&lower)) < 1e-9) && ends.iter().any(|p| p.distance(end(&lower)) < 1e-9)
            });
            mark = Some(long(&lower) - top);
            out.say(says[0], long(&lower), Unit::Cm);
            if let Some(s) = seam {
                out.say(says[1], laid_length(yoke_walk.outline, &s, &made.outline, &made.from, &made.pleats), Unit::Cm);
            }
            first.get_or_insert(made);
        }
        if let Some((walk, edges)) = below.as_ref().zip(edges.as_ref()) {
            let (lines, early) = body_lines(walk, edges, &plan, past)?;
            let darted = !dart_tips(walk.outline).is_empty();
            add(&mut out, i + 1, &lines, start(&edges.0)).map_err(|e| match (darted, early) {
                (true, _) => DARTED.into(),
                (_, true) if e == NO_ROOM => ALONG.into(),
                _ => e,
            })?;
            if early && !out.notes.contains(&EARLY) {
                out.notes.push(EARLY);
            }
        }
        if let Some(arm) = walk(i + 2, SLEEVE)? {
            let (lines, to, top) = sleeve(&arm, &plan, w.count("downArm"), mark)?;
            add(&mut out, i + 2, &lines, to)?;
            if let Some(all) = &mut tops {
                *all += top;
                out.say(says[2], *all, Unit::Cm);
            }
        }
    }
    out.say("From pleat to pleat along the shoulder", plan.step, Unit::Cm);
    say_cloth(&mut out, first.as_ref().map_or(&[], |m| &m.pleats));
    let long_of = |label: &str| out.says.iter().find(|s| s.label == label).map(|s| s.value);
    let apart = SAYS.iter().any(|[a, _, b]| matches!((long_of(a), long_of(b)), (Some(a), Some(b)) if (a - b).abs() > 0.2));
    if apart {
        out.notes.push("The upper edges of body and sleeve are not as long as the yoke: the pleats on the sleeve don't meet there");
    }
    out.notes.push("Lay the pleats before you cut the edges, and check at every seam that the folds meet");
    Ok(out)
}
