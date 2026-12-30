//! Trousers for hips that are pushed forward: the front gets wider and longer, the back narrower and shorter.

use kurbo::{Affine, Point, Vec2};

use super::{BACK_LEG, FRONT_LEG, TOO_SHORT, TROUSERS};
use crate::book::darts::shared::Res;
use crate::book::trousers::{both, pair};
use crate::book::{Field, Kind, NO_ROOM, Outcome, Unit, Work};
use crate::trousers::waist::{Dart, Waist};
use crate::trousers::{Leg, Run};

pub const KEY: &str = "hipForward";

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Hips Pushed Forward",
        chapter: TROUSERS,
        about: "The front gets wider at the hip and higher at the centre, the back as much narrower and lower; waist and seams stay as long.",
        asks: vec![FRONT_LEG, BACK_LEG],
        fields: vec![Field::cm("forwardBy", "Hips Pushed Forward by", 2.0, 0.2, 5.0)],
    }
}

/// The turn about `hold` that moves `p` across by `by`.
fn turn(hold: Point, p: Point, by: f64) -> Option<Affine> {
    let v = p - hold;
    let far = v.hypot();
    let to = v.x + by;
    if far < 20.0 || to.abs() > 0.6 * far {
        return None;
    }
    let high = -(far * far - to * to).sqrt();
    Some(Affine::rotate_about(v.cross(Vec2::new(to, high)).atan2(v.x * to + v.y * high), hold))
}

/// `run` turned by `by` up to the seat line; above it is led evenly to where its end moves by `top`.
fn led(run: &Run, seat: f64, by: Affine, top: Vec2) -> Option<Run> {
    let (below, above) = run.split(&run.at_height(seat)?);
    let last = above.end();
    let high = (seat - last.y).max(1.0);
    let rest = top - (by * last - last);
    let above = above.bent_by(|p| {
        let t = ((seat - p.y) / high).clamp(0.0, 1.5);
        (by * p - p) + rest * (t * t)
    });
    Some(below.turned(by).then(above))
}

/// The waist with its end at the side moved by `side` and that at the centre by `centre`. The darts stay as they are.
fn waist(w: &Waist, side: Vec2, centre: Vec2) -> Waist {
    let (Some(a), Some(b)) = (w.seams.first().map(Run::start), w.seams.last().map(Run::end)) else { return w.clone() };
    let by = |p: Point| {
        let t = ((p.x - a.x) / (b.x - a.x).max(1.0)).clamp(0.0, 1.0);
        side * (1.0 - t) + centre * t
    };
    let dart = |d: &Dart| {
        // The mouth goes up or down with the waist, the tip across only: the legs stay alike.
        let v = by(d.a.midpoint(d.b));
        let across = Vec2::new(v.x, 0.0);
        let (p, q) = (d.a + v, d.b + v);
        let tip = d.tip + across;
        let n = Vec2::new(d.a.y - d.b.y, d.b.x - d.a.x) / d.wide().max(1e-6);
        let lean = (d.tip - d.a.midpoint(d.b)).cross(n).abs();
        // Straight below the middle of its mouth as it was, or as far beside it.
        let tip = if lean < 0.05 { p.midpoint(q) + n * (tip - p.midpoint(q)).dot(n) } else { tip };
        Dart { a: p, tip, b: q }
    };
    let darts: Vec<Dart> = w.darts.iter().map(dart).collect();
    let mut ends = vec![a + side];
    ends.extend(darts.iter().flat_map(|d| [d.a, d.b]));
    ends.push(b + centre);
    let seams = ends.chunks(2).zip(&w.seams).map(|(p, old)| if let [a, b] = p { old.fitted(*a, *b) } else { old.clone() }).collect();
    Waist { seams, darts }
}

/// One leg: at the seat line `out` farther out on both sides, at the centre the waist `across` and `up`.
fn moved(before: &Leg, out: f64, across: f64, up: f64) -> Option<Leg> {
    let mut leg = before.clone();
    let parts = leg.parts_of_waist();
    let seat = leg.seat();
    let at_side = turn(leg.side.start(), leg.side.at_height(seat)?.p, -out)?;
    let at_centre = turn(leg.inseam.end(), leg.centre.at_height(seat)?.p, out)?;
    let side = led(&leg.side, seat, at_side, Vec2::ZERO)?.with_length(leg.side.length())?;
    let top = side.end() - leg.side.end();
    let centre = Vec2::new(across, -up);
    leg.centre = led(&leg.centre.back(), seat, at_centre, centre)?.back();
    leg.inseam = leg.inseam.turned(at_centre);
    leg.side = side;
    let legs = leg.dart_legs();
    leg.waist = waist(&parts, top, centre).edge(legs);
    leg.fit_lines();
    Some(leg)
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let (pieces, before) = pair(w).map_err(|e| e.to_string())?;
    let by = w.get("forwardBy");
    let mut now = before.clone();
    let was = [before.front.waist_width(), before.back.waist_width()];
    now.front = moved(&before.front, 0.5 * by, 0.25 * by, 0.5 * by).ok_or(TOO_SHORT)?;
    // The waist of both together stays as long, whatever the slant does to either.
    let mut across = -0.25 * by;
    for _ in 0..12 {
        now.back = moved(&before.back, -0.5 * by, across, -0.5 * by).ok_or(TOO_SHORT)?;
        across -= now.front.waist_width() + now.back.waist_width() - was[0] - was[1];
    }
    if (now.front.waist_width() + now.back.waist_width() - was[0] - was[1]).abs() > 1e-4 || across.abs() > by {
        return Err(NO_ROOM.into());
    }
    let wide = |l: &Leg| l.wide(l.seat());
    let hips = [wide(&before.front), wide(&now.front), wide(&before.back), wide(&now.back)];
    let centres = [&before.front, &before.back, &now.front, &now.back].map(|l| l.centre.length());
    let waists = [now.front.waist_width(), now.back.waist_width()];
    let mut out = both(w, pieces, &before, now);
    out.say("Front at the hip before", hips[0], Unit::Cm);
    out.say("Front at the hip", hips[1], Unit::Cm);
    out.say("Back at the hip before", hips[2], Unit::Cm);
    out.say("Back at the hip", hips[3], Unit::Cm);
    out.say("Waist before, front and back", was[0] + was[1], Unit::Cm);
    out.say("Waist, front and back", waists[0] + waists[1], Unit::Cm);
    out.say("Centre seam before", centres[0] + centres[1], Unit::Cm);
    out.say("Centre seam, front and back", centres[2] + centres[3], Unit::Cm);
    Ok(out)
}
