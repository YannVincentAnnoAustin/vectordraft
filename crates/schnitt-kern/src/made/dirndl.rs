//! The dirndl bodice, down to the waist: a front with darts from the waist and the armhole or with a round
//! seam, and a back with a round seam from the armhole.

use kurbo::{Affine, Point, Vec2};

use super::bodice::{both, shares, take, without};
use super::curve::{along, bent, chain, pt, solved, straight};
use super::frame::{Bodice, Half, Mouth, NEAR, filled, index, replaced, run};
use super::panels::{Ends, Panel, Take, divided, evened, pieces, sides, waist};
use super::{Input, Made, MadeError, Measure, Set, cm, flag};
use crate::cut::Amount;
use crate::measure::length;
use crate::seam::round;
use crate::shape::{Line, Node, Piece};
use crate::split::split;

pub(super) const MEASURES: &[Measure] = &[
    cm("below", "Waist above the lower edge", 0.0, 0.0, 40.0),
    cm("waist", "Waist", 68.0, 40.0, 200.0),
    cm("waistEase", "Ease on half the waist", 1.25, 0.0, 6.0),
    cm("side", "Taken away at the side seam, front and back together", 3.0, 0.0, 6.0),
    flag("seam", "Round seam in front instead of darts", false),
    cm("up", "Round seam or dart above the underarm, along the front armhole", 4.0, 1.0, 14.0),
    cm("dart", "Width of the dart at the armhole", 2.0, 0.0, 4.0),
    cm("short", "Darts end before the bust point by", 1.5, 0.0, 5.0),
    cm("backUp", "Back seam above the underarm, along the armhole", 9.0, 3.0, 20.0),
    cm("backFrom", "Back seam from the centre at the waist", 5.0, 2.0, 15.0),
    cm("gap", "Taken away at the back armhole", 1.5, 0.0, 3.0),
    cm("neck", "Front neckline lower by, 0 as it is", 9.0, 0.0, 25.0),
    cm("neckBack", "Back neckline lower by, 0 as it is", 4.5, 0.0, 25.0),
    cm("strap", "Shoulder left, from the armhole", 6.0, 2.0, 14.0),
    flag("round", "Round neckline instead of a square one", false),
];

/// The waist is reached in a few steps; more than this off, it was not (cm).
const REACHED: f64 = 1e-6;

pub(super) fn make(set: &Set, input: &Input) -> Result<Vec<Made>, MadeError> {
    let [front, back] = both(input, set.get("below"), true)?;
    let goal = 0.25 * set.get("waist") - 1.0;
    let rest = 0.5 * set.get("waist") + set.get("waistEase") - goal;
    let ([front_side], _) = shares(front.half.side.x - goal, [0.5 * set.get("side")])?;
    let ([back_side], back_seam) = shares(back.half.side.x - rest, [0.5 * set.get("side")])?;
    let (front, back) = (front.with_side(0.0, front_side, 0.0)?, back.with_side(0.0, back_side, 0.0)?);

    // With darts the front is right at once; a seam shifts the lower edge a little.
    let fronts = if set.on("seam") { reached(goal, goal, |g| front_panels(set, &front, g))? } else { front_panels(set, &front, goal)? };
    let top_of = |b: Bodice| lowered(b, set.get("neckBack"), set);
    let back = Back::new(set, back)?;
    let back = Back { bodice: top_of(back.bodice)?, ..back };
    let sewn = fronts.clone();
    let backs = reached(rest, rest, |r| {
        let mut made = back.panels(set, back_seam + rest - r)?;
        sides(&mut sewn.clone(), &mut made)?;
        Ok(made)
    })?;
    let mut out = if fronts.len() > 1 {
        pieces(&fronts, &["Centre front", "Side front"], &[&[7.0, 14.0], &[7.0]])
    } else {
        pieces(&fronts, &["Front"], &[&[7.0]])
    };
    // The side panel in front was turned with the dart; its grain runs square to the waist.
    if let (Some(m), Some(low)) = (out.get_mut(1), fronts.get(1).and_then(Panel::lower)) {
        let ends = Ends::of(&low).ok_or(MadeError::NoRoom)?;
        *m = m.clone().grained(Vec2::new(ends.low.y - ends.top.y, ends.top.x - ends.low.x));
    }
    let mut backs = pieces(&backs, &["Centre back", "Side back"], &[&[7.0, 14.0], &[7.0]]);
    if let Some(b) = backs.first_mut() {
        b.cutting.count = 1;
        *b = b.clone().on_fold(back.bodice.half.top, Point::ORIGIN);
    }
    out.extend(backs);
    Ok(out)
}

/// The panels whose lower edges are `goal` long together: `make` is asked for a little more or less until
/// they are.
pub(super) fn reached(goal: f64, first: f64, make: impl Fn(f64) -> Result<Vec<Panel>, MadeError>) -> Result<Vec<Panel>, MadeError> {
    let mut ask = first;
    let mut made = make(ask)?;
    for _ in 0..12 {
        let off = waist(&made).ok_or(MadeError::NoRoom)? - goal;
        if off.abs() < REACHED {
            return Ok(made);
        }
        ask -= off;
        made = make(ask)?;
    }
    Err(MadeError::NoRoom)
}

/// The front, its lower edge as long as `goal`: one panel with darts, or two.
fn front_panels(set: &Set, front: &Bodice, goal: f64) -> Result<Vec<Panel>, MadeError> {
    let tip = front.bust()?.tip;
    let (mut body, mut low) = front.turned(front.half.lower(tip.x)?, tip, Amount::Percent(100.0))?;
    let hole = |b: &Bodice| b.on_hole(set.get("up"));
    let mut arm = None;
    if !set.on("seam") && set.get("dart") > 0.05 {
        let start = hole(&body)?;
        // The dart at the armhole takes no more than there is.
        let most = 0.9 * angle(&low);
        let wanted = 2.0 * (0.5 * set.get("dart") / start.distance(tip)).min(1.0).asin();
        let (made, at) = body.turned(start, tip, Amount::Degrees(wanted.min(most).to_degrees()))?;
        let low_dart = |m: &Mouth| m.tip.distance(tip) < NEAR && made.half.after(m.first, made.half.side);
        low = made.half.darts().into_iter().find(low_dart).ok_or(MadeError::DartStays)?;
        (body, arm) = (made, Some(at));
    }
    body = lowered(body, set.get("neck"), set)?;
    let (outline, low) = widened(&body.half, &low, goal)?;
    body.half.outline = outline;
    let side = Ends { top: body.under, low: body.half.side };
    if set.on("seam") {
        let shut = without(&body.half, &low)?;
        let start = hole(&body)?;
        let curve = bent(start, Vec2::new(0.5 * (tip.x - start.x), 0.0), tip, Vec2::new(0.0, 0.6 * (tip.y - start.y)));
        let edge = |to: Point| {
            let line = chain(&[curve.clone(), straight(tip, to)]);
            round(&line, 1, 2.0).unwrap_or(line)
        };
        let seam = Take { left: edge(low.second), right: edge(low.first) };
        let mut made = divided(&shut.outline, &[seam], side)?;
        evened(&mut made)?;
        return Ok(made);
    }
    // The darts end before the bust point.
    for m in [Some(low), arm].into_iter().flatten() {
        let middle = m.first.midpoint(m.second) - tip;
        let end = tip + middle.normalize() * set.get("short").min(0.5 * middle.hypot());
        body.half.outline = replaced(&body.half.outline, m.first, m.second, &Line::polyline([m.first, end, m.second])).ok_or(MadeError::NoRoom)?;
    }
    begin(&mut body.half.outline)?;
    Ok(vec![Panel { outline: body.half.outline, left: None, right: side }])
}

fn begin(line: &mut Line) -> Result<(), MadeError> {
    let first = index(line, Point::ORIGIN).ok_or(MadeError::NoRoom)?;
    line.start_at(first);
    Ok(())
}

/// The opening of a dart (radians).
fn angle(m: &Mouth) -> f64 {
    let (a, b) = (m.first - m.tip, m.second - m.tip);
    a.cross(b).atan2(a.dot(b)).abs()
}

/// The dart `m` at the lower edge opened further, both legs alike, until the edge is `goal` long without it.
fn widened(half: &Half, m: &Mouth, goal: f64) -> Result<(Line, Mouth), MadeError> {
    // Seen from the tip, the first end lies towards the side and moves farther that way.
    let at = |by: f64| {
        let turned = |p: Point, by: f64| Affine::rotate_about(by, m.tip) * p;
        Mouth { first: turned(m.first, -by), tip: m.tip, second: turned(m.second, by) }
    };
    let drawn = |by: f64| {
        let new = at(by);
        let mut line = replaced(&half.outline, m.first, m.second, &Line::polyline([new.first, new.tip, new.second]))?;
        begin(&mut line).ok()?;
        Some((line, new))
    };
    let edge = |by: f64| {
        let made = drawn(by).and_then(|(l, new)| Some(length(&run(&l, half.side, new.first)?) + length(&run(&l, new.second, Point::ORIGIN)?)));
        made.unwrap_or(f64::NAN)
    };
    let by = solved(-0.2, 0.5, |by| goal - edge(by)).ok_or(if edge(0.0) > goal { MadeError::Wide } else { MadeError::Narrow })?;
    drawn(by).ok_or(MadeError::NoRoom)
}

/// The neckline drawn anew, `deep` below the old one at the centre.
fn lowered(mut body: Bodice, deep: f64, set: &Set) -> Result<Bodice, MadeError> {
    if deep < 0.01 {
        return Ok(body);
    }
    let neck = body.half.neck(body.shoulder).ok_or(MadeError::NoRoom)?;
    let edge = run(&body.half.outline, neck, body.shoulder).ok_or(MadeError::NoRoom)?;
    let from = length(&edge) - set.get("strap");
    if from < 0.2 {
        return Err(MadeError::NoRoom);
    }
    let start = along(&edge, from);
    let low = pt(0.0, body.half.top.y + deep);
    if low.y <= start.y + 1.0 || low.y > -2.0 {
        return Err(MadeError::NoRoom);
    }
    let line = if set.on("round") {
        bent(start, Vec2::new(0.0, 0.6 * (low.y - start.y)), low, Vec2::new(-0.6 * start.x, 0.0))
    } else {
        Line { nodes: [start, pt(start.x - 0.5, low.y), low].map(Node::corner).to_vec(), closed: false }
    };
    let halves = split(&Piece { outline: body.half.outline.clone(), inner: vec![] }, &line, 0.01)?;
    let outline = halves.into_iter().map(|h| h.piece.outline).find(|o| index(o, Point::ORIGIN).is_some()).ok_or(MadeError::NoRoom)?;
    body.half.outline = outline;
    body.half.top = low;
    begin(&mut body.half.outline)?;
    Ok(body)
}

/// The back, with where its seam begins on either panel.
struct Back {
    bodice: Bodice,
    tops: [Point; 2],
}

impl Back {
    /// A dart at the shoulder is brought into the seam.
    fn new(set: &Set, back: Bodice) -> Result<Self, MadeError> {
        let up = set.get("backUp");
        let hole = |b: &Bodice, cm: f64| b.on_hole(cm);
        let upper = |b: &Bodice, m: &Mouth| b.half.after(b.half.side, m.first);
        let Some(m) = back.half.darts().into_iter().find(|m| upper(&back, m)) else {
            let tops = [hole(&back, up)?, hole(&back, (up - set.get("gap")).max(1.0))?];
            return Ok(Self { bodice: back, tops });
        };
        let (mut made, at) = back.turned(hole(&back, up)?, m.tip, Amount::Percent(100.0))?;
        made.half.outline = filled(&made.half.outline, &at).ok_or(MadeError::DartStays)?;
        begin(&mut made.half.outline)?;
        Ok(Self { bodice: made, tops: [at.first, at.second] })
    }

    fn panels(&self, set: &Set, wide: f64) -> Result<Vec<Panel>, MadeError> {
        if wide < 0.0 {
            return Err(MadeError::Narrow);
        }
        let half = &self.bodice.half;
        let from = set.get("backFrom");
        // At the waist as always, but the curve comes in from the armhole nearly level.
        let plain = take(half, self.tops, None, (from + 0.5 * wide, wide), 0.0, 0.0)?;
        let bow = |l: &Line, round: f64| {
            let e = Ends::of(l)?;
            let v = e.low - e.top;
            Some(bent(e.top, Vec2::new(round * v.x, 0.1 * v.y), e.low, Vec2::new(-0.15 * v.x.abs().min(6.0) * v.x.signum(), 0.6 * v.y)))
        };
        let left = bow(&plain.left, 0.45).ok_or(MadeError::NoRoom)?;
        // The other edge begins lower. It is drawn rounder, so that it becomes as long.
        let long = length(&left);
        let round = solved(0.1, 1.8, |r| bow(&plain.right, r).map_or(f64::NAN, |l| length(&l) - long)).unwrap_or(1.8);
        let right = bow(&plain.right, round).ok_or(MadeError::NoRoom)?;
        let mut made = divided(&half.outline, &[Take { left, right }], Ends { top: self.bodice.under, low: half.side })?;
        evened(&mut made)?;
        Ok(made)
    }
}
