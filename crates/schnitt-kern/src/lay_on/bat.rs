//! Bat sleeves: the sleeve is laid on beyond the side and goes over into the piece with a round seam under
//! the arm. That seam is drawn once, at the back, and is the same at the front.

use std::cell::Cell;

use kurbo::{Affine, Point, Vec2};

use super::kind::{Key, Kind, Measures};
use super::made::{Joint, Made, Note};
use super::parts::{Draft, From, Laid, Seam, Which, carry, darts, divided, finished, laid, on_rest};
use super::run::{arrives, at, bow_to, chain, close, cut, end, long, part, pulled, solve, start, straight};
use super::side::{Arm, Body, Sleeve, Torso};
use super::{Anchor, SleeveError, Turn, lay};
use crate::shape::{Line, Node, backwards};

/// The sleeve's upper edge is taken as straight from so far below its top (cm).
const STRAIGHT_FROM: f64 = 9.0;
/// How far the handles of the round seam reach towards the corner it goes around.
const REACH: f64 = 0.6;

pub(super) fn bat(front: &Body, back: &Body, sleeve: &Sleeve, m: &Measures) -> Result<Made, SleeveError> {
    let mut notes: Vec<Note> = vec![];
    let bodies = [Torso::of(front, m, &mut notes)?, Torso::of(back, &m.at_back(), &mut notes)?];
    let under_front = bodies[0].underarm();
    let wide = m.get(Key::Deepen) * m.get(Key::Widen);
    let [front, back] = bodies.map(|b| b.deepen(0.0, wide, m.get(Key::WidenHem)).ok_or(SleeveError::NoRoom));
    let bodies = [front?, back?];
    let square = m.kind == Kind::SquareBat;
    let begins = m.get(if square { Key::Deepen } else { Key::Start });
    let far = Cell::new(0.0);
    let sides = laid(bodies, Arm::pair(sleeve, m)?, -m.get(Key::Short), |which, body, arm, gap| {
        let turns = at(&body.side, begins).ok_or(SleeveError::NoRoom)?;
        let arm = beyond(body, arm, gap, |arm| match which {
            Which::Front => Some((arm.underarm() - under_front).dot(body.out) - m.get(Key::Apart)),
            // The seam is as long as at the front when its ends are as far from each other.
            Which::Back => Some(far.get() - end(&arm.hem).distance(turns)),
        })?;
        if which == Which::Front {
            far.set(end(&arm.hem).distance(turns));
        }
        Ok(arm)
    })?;
    if square {
        let [front, back] = sides.each_ref().map(|s| super::square::to_side(s, m).map(|d| (s.body.clone(), d)));
        let dart = darts(&sides, |s| super::square::begins(s, m));
        return Ok(Made::of(finished([front?, back?], m, dart)?, notes));
    }
    let [front, back] = &sides;
    let corner = at(&back.body.side, m.get(Key::Deepen)).filter(|_| m.get(Key::Deepen) < begins).ok_or(SleeveError::NoRoom)?;
    let round = under(&back.body.side, begins, corner, end(&back.arm.hem), None, m.get(Key::Round)).ok_or(SleeveError::NoRoom)?;
    let from = at(&front.body.side, begins).ok_or(SleeveError::NoRoom)?;
    let over = lay(&Anchor::new(start(&round), from), &Turn::ToPoint { point: end(&round), on: end(&front.arm.hem) })?;
    let round = [round.turned(over.by), round];
    let pairs = if m.kind == Kind::BatRaglan { raglan(sides.clone(), &round, m)? } else { whole(sides.clone(), &round, begins)? };
    Ok(Made::of(finished(pairs, m, darts(&sides, |_| 0.0))?, notes))
}

/// Lay the sleeve with the line of its upper edge through the end of the shoulder, its top `gap` beyond that,
/// and turn it until `off` is 0.
fn beyond(body: &Torso, arm: &Arm, gap: f64, off: impl Fn(&Arm) -> Option<f64>) -> Result<Arm, SleeveError> {
    let from = at(&arm.upper, STRAIGHT_FROM).ok_or(SleeveError::NoRoom)?;
    let along = (end(&arm.upper) - from).normalize();
    let top = from + along * (arm.top() - from).dot(along);
    let tip = body.tip();
    let way = body.out + body.down;
    let arm = arm.turned(lay(&Anchor::new(top - along * gap, tip), &Turn::ToPoint { point: end(&arm.upper), on: tip + way })?.by);
    let turned = |angle: f64| arm.turned(Affine::rotate_about(angle, tip));
    let angle = solve(|a| off(&turned(a)), 0.0, 0.05, [-1.2, 0.8]).ok_or(SleeveError::OutOfReach)?;
    Ok(turned(angle))
}

/// The seam from the place `begins` down `side` up to `corner`, around it, and on to the hem of the sleeve
/// at `to`, where it arrives in direction `into`. It turns from `round` before the corner to `round` beyond.
pub(super) fn under(side: &Line, begins: f64, corner: Point, to: Point, into: Option<Vec2>, round: f64) -> Option<Line> {
    let deep = super::run::far_along(side, corner);
    let first = backwards(&part(side, (deep + round).min(begins), begins)?);
    // The last part runs on straight, or bends until it is square to the hem.
    let far = corner.distance(to);
    let last = into.map_or(to, |v| to - v.normalize() * (0.3 * far));
    let way = (last - corner).normalize();
    let turned = corner + way * round.min(0.9 * corner.distance(last));
    let from = end(&first);
    let bend =
        Line { nodes: vec![Node::new(from, from, from.lerp(corner, REACH)), Node::new(turned, turned.lerp(corner, REACH), turned)], closed: false };
    let rest = into.map_or_else(|| straight(turned, to), |v| super::run::curve(turned, way, to, v));
    (far > 1.0).then(|| chain(&[&first, &bend, &rest]))
}

type Pairs = [(Torso, Vec<Draft>); 2];

/// Front and back with their sleeves in one.
fn whole(sides: [Laid; 2], round: &[Line; 2], begins: f64) -> Result<Pairs, SleeveError> {
    let mut made = vec![];
    for (side, round) in sides.iter().zip(round) {
        let [_, rest] = cut(&side.body.side, begins).filter(|[_, r]| long(r) > 0.5).ok_or(SleeveError::NoRoom)?;
        let outline = close(&[&side.upper, &side.arm.hem, &backwards(round), &rest, &side.body.rest]);
        let seams = vec![(Joint::UpperArm, side.upper.clone()), (Joint::UnderArm, round.clone()), (Joint::Side, rest)];
        let mut drafts = [Draft::new(side.which.body(), outline, vec![side.body.tip(), start(round)], seams)];
        carry(side, &mut drafts);
        made.push((side.body.clone(), drafts.into()));
    }
    <[_; 2]>::try_from(made).map_err(|_| SleeveError::NoRoom)
}

/// The same with a seam from the neck into the round one. Below a turning point the sleeve goes on over the
/// piece, which gives it length for raising the arm.
fn raglan(sides: [Laid; 2], round: &[Line; 2], m: &Measures) -> Result<Pairs, SleeveError> {
    let [front, back] = &sides;
    let [round_f, round_b] = round;
    let sleeve = |s: &Laid, round: &Line, over: f64| into_round(s, round, over, m);
    let over = m.get(Key::Over);
    let (new_f, seam_f) = sleeve(front, round_f, over).ok_or(SleeveError::NoRoom)?;
    sleeve(back, round_b, over).ok_or(SleeveError::NoRoom)?;
    let wanted = long(&new_f.arm.under);
    let missing = |over: f64| sleeve(back, round_b, over).map(|(s, _)| long(&s.arm.under) - wanted);
    let by = solve(missing, over, 0.2, [over - 2.0, over + 2.0]).ok_or(SleeveError::Unequal)?;
    let (new_b, seam_b) = sleeve(back, round_b, by).ok_or(SleeveError::NoRoom)?;
    let one = |side: Laid, seam: &Seam| {
        let drafts = divided(&side, seam).ok_or(SleeveError::NoRoom)?;
        Ok::<_, SleeveError>((side.body, Vec::from(drafts)))
    };
    Ok([one(new_f, &seam_f)?, one(new_b, &seam_b)?])
}

fn into_round(laid: &Laid, round: &Line, over: f64, m: &Measures) -> Option<(Laid, Seam)> {
    let (neck, turn) = (m.get(Key::Neck), m.get(Key::Turn));
    let begins = on_rest(&laid.body, neck).filter(|_| neck < laid.body.neckline - 0.5)?;
    let [low, high] = cut(round, m.get(Key::Above))?;
    let ends = end(&low);
    let seam = bow_to(begins, ends, ends - begins, -m.get(Key::Bow));
    let [path, body] = cut(&seam, long(&seam) - turn).filter(|[p, _]| long(p) > 2.0)?;
    // The end goes `over` towards the piece around the turning point.
    let pivot = end(&path);
    let angle = 2.0 * (over / (2.0 * pivot.distance(ends))).clamp(-0.5, 0.5).asin();
    let turned = Affine::rotate_about(angle, pivot);
    let [_, side] = cut(&laid.body.side, m.get(Key::Start))?;
    let new = Laid {
        body: Torso { side: chain(&[&backwards(&low), &side]), ..laid.body.clone() },
        arm: Arm { under: pulled(&backwards(&high), turned * ends - ends), ..laid.arm.clone() },
        ..laid.clone()
    };
    let sleeve = backwards(&body.turned(turned));
    // The new end has to lie in the piece, not in the sleeve.
    let into = arrives(&path);
    ((turned * ends - ends).dot(super::run::right(into)) >= -1e-9 || over <= 0.0)
        .then_some((new, Seam { from: From::Rest(neck), path, body, sleeve }))
}
