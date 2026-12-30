//! Trousers for strong calves: the back wider and longer below the knee, the front a little wider at the side.

use kurbo::{Point, Vec2};

use super::{BACK_LEG, FRONT_LEG, TOO_SHORT, TROUSERS};
use crate::book::arms::fitting::read::{bent, soft};
use crate::book::darts::shared::Res;
use crate::book::trousers::{both, pair};
use crate::book::{Field, Kind, Outcome, Unit, Work};
use crate::lay_on::run::at;
use crate::trousers::{Leg, Run, set_hem};

pub const KEY: &str = "strongCalves";

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Strong Calves",
        chapter: TROUSERS,
        about: "The back gets wider at both seams from the knee down and longer over the calf, the front a little wider at the side seam.",
        asks: vec![FRONT_LEG, BACK_LEG],
        fields: vec![
            Field::cm("atKnee", "Back Wider at the Knee, Each Side", 0.5, 0.0, 2.0),
            Field::cm("atCalf", "Back Wider below the Calf, Each Side", 0.75, 0.0, 3.0),
            Field::cm("atHem", "Back Wider at the Hem, Each Side", 0.5, 0.0, 2.0),
            Field::cm("longer", "Back Longer, to Ease In at the Calf", 0.5, 0.0, 1.5),
            Field::cm("front", "Front Wider at the Side Seam", 0.5, 0.0, 2.0),
        ],
    }
}

/// `run` with a point at each of these heights.
fn noded(run: &Run, heights: &[f64]) -> Run {
    heights.iter().fold(run.clone(), |r, y| match r.at_height(*y) {
        Some(at) if at.p.distance(r.start()) > 0.1 && at.p.distance(r.end()) > 0.1 && r.line.nodes.iter().all(|n| n.p.distance(at.p) > 0.05) => {
            let (a, b) = r.split(&at);
            a.then(b)
        }
        _ => r,
    })
}

/// `run` with every place moved by what `by` tells for it, its curves led along.
fn led(run: &Run, by: impl Fn(Point) -> Vec2) -> Run {
    let whole = |cm: f64| at(&run.line, cm).map_or(Vec2::ZERO, &by);
    Run { line: bent(&run.line, whole), from: run.from.clone() }
}

/// A curve through these places without a corner, flat before the first one.
fn through(marks: &[(f64, f64)], y: f64) -> f64 {
    let slope = |i: usize| {
        let (a, b) = (marks.get(i.wrapping_sub(1)), marks.get(i + 1));
        match (a, marks.get(i), b) {
            (Some(a), Some(_), Some(b)) => (b.1 - a.1) / (b.0 - a.0),
            (Some(a), Some(m), None) => (m.1 - a.1) / (m.0 - a.0),
            _ => 0.0,
        }
    };
    let first = marks.first().copied().unwrap_or_default();
    let last = marks.last().copied().unwrap_or_default();
    if y <= first.0 {
        return first.1;
    }
    for (i, p) in marks.windows(2).enumerate() {
        let [a, b] = p else { continue };
        if y <= b.0 {
            let long = b.0 - a.0;
            let t = (y - a.0) / long;
            let (u, s) = (t * t, t * t * t);
            return a.1 * (2.0 * s - 3.0 * u + 1.0) + slope(i) * long * (s - 2.0 * u + t) + b.1 * (3.0 * u - 2.0 * s) + slope(i + 1) * long * (s - u);
        }
    }
    last.1 + slope(marks.len().saturating_sub(1)) * (y - last.0)
}

/// Handles follow the edge only roughly: more points between the marks keep the curve true.
fn heights(marks: &[(f64, f64)]) -> Vec<f64> {
    marks.windows(2).flat_map(|p| if let [a, b] = p { vec![a.0, 0.5 * (a.0 + b.0), b.0] } else { vec![] }).collect()
}

struct Marks {
    top: f64,
    knee: f64,
    calf: f64,
    hem: f64,
}

fn marks(l: &Leg) -> Option<Marks> {
    let (top, knee, hem) = (l.crotch().y, l.knee()?, l.hem_height());
    let calf = 0.5 * (knee + hem);
    (knee > top + 8.0 && hem > knee + 14.0).then_some(Marks { top, knee, calf, hem })
}

/// The places of the seams at a height, for notches.
fn on_seams(l: &Leg, y: f64) -> Vec<Point> {
    [l.side.at_height(y), l.inseam.at_height(y)].into_iter().flatten().map(|p| l.home() * p.p).collect()
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let (pieces, before) = pair(w).map_err(|e| e.to_string())?;
    let mut now = before.clone();
    let (f, b) = (marks(&before.front).ok_or(TOO_SHORT)?, marks(&before.back).ok_or(TOO_SHORT)?);
    let (longer, front) = (w.get("longer"), w.get("front"));

    let wide = [(b.top, 0.0), (b.knee, w.get("atKnee")), (b.calf, w.get("atCalf")), (b.hem, w.get("atHem"))];
    let down = |y: f64| longer * soft((y - b.knee) / (b.calf - b.knee));
    let out = |way: f64| move |p: Point| Vec2::new(way * through(&wide, p.y), down(p.y));
    let side = led(&noded(&before.back.side, &heights(&wide)), out(-1.0));
    let inseam = led(&noded(&before.back.inseam, &heights(&wide)), out(1.0));
    now.back.hem = now.back.hem.moved(Vec2::new(0.0, longer));
    set_hem(&mut now.back, side, inseam);
    now.back.fit_lines();

    let middle = 0.5 * (f.knee + f.calf);
    let bump = [(f.knee, 0.0), (middle, front), (f.calf, 0.0)];
    let swell = |p: Point| {
        let t = if p.y < middle { (p.y - f.knee) / (middle - f.knee) } else { (f.calf - p.y) / (f.calf - middle) };
        Vec2::new(-front * soft(t), 0.0)
    };
    now.front.side = led(&noded(&before.front.side, &heights(&bump)), swell);
    now.front.fit_lines();

    let was = [before.back.side.length(), before.back.inseam.length()];
    let notches = [
        [on_seams(&now.front, f.knee), on_seams(&now.front, f.calf)].concat(),
        [on_seams(&now.back, b.knee), on_seams(&now.back, b.calf + longer)].concat(),
    ];
    let more = [now.back.side.length() - was[0], now.back.inseam.length() - was[1]];
    let mut made = both(w, pieces, &before, now);
    made.say("Back longer at the side seam by", more[0], Unit::Cm);
    made.say("Back longer at the inner seam by", more[1], Unit::Cm);
    for (c, n) in made.changes.iter_mut().zip(notches) {
        c.notches = n;
    }
    made.notes.push("Between the notches at the knee and below the calf the back is eased in to the front");
    Ok(made)
}
