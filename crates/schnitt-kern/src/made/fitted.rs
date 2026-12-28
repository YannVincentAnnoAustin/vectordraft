//! The close-fitting bodice lining, down to the hip: three panels at the back, two in front with a dart in
//! the one at the side.

use kurbo::Point;

use super::bodice::{both, shares, take, without};
use super::curve::pt;
use super::frame::{Mouth, index, run};
use super::panels::{Ends, Panel, divided, evened, followed, pieces, sides};
use super::{Input, Made, MadeError, Measure, Role, Set, cm};
use crate::measure::length;
use crate::shape::{Line, Piece};
use crate::spread::{Opening, spread};

pub(super) const MEASURES: &[Measure] = &[
    cm("below", "Waist above the lower edge", 20.0, 8.0, 35.0),
    cm("waist", "Waist", 74.0, 40.0, 200.0),
    cm("waistEase", "Ease on half the waist", 1.5, 0.0, 6.0),
    cm("hip", "Hip", 104.0, 50.0, 220.0),
    cm("hipEase", "Ease on half the hip", 1.75, 0.0, 6.0),
    cm("sideDart", "Dart in the front's side panel", 1.25, 0.0, 3.0),
    cm("side", "Taken away at the side seam, front and back together", 0.5, 0.0, 4.0),
    cm("backSeam", "Taken away at the back seam", 3.0, 0.0, 3.5),
    cm("up", "Side back seam above the underarm, along the armhole", 5.0, 2.0, 15.0),
    cm("pinch", "Taken away at the back armhole", 1.5, 0.0, 3.0),
    cm("round", "Seams rounded over the bust", 3.0, 0.0, 8.0),
];

/// How much longer the back's shoulder is from the neck to the seam than the front's (cm).
const HELD: f64 = 0.4;

pub(super) fn make(set: &Set, input: &Input) -> Result<Vec<Made>, MadeError> {
    let below = set.get("below");
    let [front, back] = both(input, below, false)?;
    let bust = front.bust()?;
    let goal = 0.25 * set.get("waist") - 1.0;
    let whole = 0.5 * set.get("waist") + set.get("waistEase");
    let half_side = 0.5 * set.get("side");
    let ([dart, front_side], front_seam) = shares(front.half.width(-below)? - goal, [set.get("sideDart"), half_side])?;
    let ([back_seam, back_side], side_back) = shares(back.half.width(-below)? - (whole - goal), [set.get("backSeam"), half_side])?;
    // What is missing at the hip comes to the side seams.
    let missing = 0.5 * set.get("hip") + set.get("hipEase") - front.half.side.x - back.half.side.x;
    let front = front.with_side(below, front_side, 0.5 * missing)?;
    let back = back.with_side(below, back_side, 0.5 * missing)?;

    let shut = without(&front.half, &bust)?;
    let seam = take(&shut, [bust.first, bust.second], Some(bust.tip), (bust.tip.x, front_seam), below, set.get("round"))?;
    let from_neck = front.half.neck(front.shoulder).and_then(|n| run(&front.half.outline, n, bust.first)).map(|l| length(&l));
    let mut fronts = divided(&shut.outline, &[seam], Ends { top: front.under, low: front.half.side })?;
    evened(&mut fronts)?;

    // The back: one seam from the shoulder, one from the armhole.
    let shoulder = shoulder_place(&back, from_neck.ok_or(MadeError::NoRoom)? + HELD)?;
    let half = match shoulder {
        Start::Dart(m) => without(&back.half, &m)?,
        Start::At(_) => back.half.clone(),
    };
    let (tops, tip) = match shoulder {
        Start::Dart(m) => ([m.first, m.second], Some(m.tip)),
        Start::At(p) => ([p, p], None),
    };
    let first = back.breadth()? / 3.0;
    let inner = take(&half, tops, tip, (first + 0.5 * back_seam, back_seam), below, set.get("round"))?;
    let hole = back.on_hole(set.get("up"))?;
    let x = 0.5 * (first + back_seam + back.half.width(-below)?);
    let outer = take(&half, [hole, hole], None, (x, side_back), below, 0.0)?;
    let mut backs = divided(&half.outline, &[inner, outer], Ends { top: back.under, low: back.half.side })?;
    evened(&mut backs)?;
    if let Some(middle) = backs.get_mut(1) {
        pinched(middle, back.shoulder, set.get("pinch"))?;
    }
    sides(&mut fronts, &mut backs)?;

    let up: &[f64] = &[below, -bust.tip.y];
    let mut out = pieces(&fronts, &["Centre front", "Side front"], &[up; 2]);
    if let (Some(made), true) = (out.last_mut(), dart > 0.05) {
        let x = 0.5 * (bust.tip.x + 0.5 * front_seam + front.half.width(-below)?);
        let (high, low) = (front.under.y + 2.0, (13.5 - below).min(-1.0));
        let diamond = Line::polygon([pt(x, high), pt(x + 0.5 * dart, -below), pt(x, low), pt(x - 0.5 * dart, -below)]);
        made.lines.push((diamond, Role::Dart));
    }
    out.extend(pieces(&backs, &["Centre back", "Middle back", "Side back"], &[up; 3]));
    Ok(out)
}

enum Start {
    Dart(Mouth),
    At(Point),
}

/// Where the back's seam begins: at a dart in the shoulder, or as far from the neck as in front.
fn shoulder_place(back: &super::frame::Bodice, from_neck: f64) -> Result<Start, MadeError> {
    let neck = back.half.neck(back.shoulder).ok_or(MadeError::NoRoom)?;
    let between = |p: Point| back.half.after(p, neck) && back.half.after(back.shoulder, p);
    if let Some(m) = back.half.darts().into_iter().find(|m| between(m.first) && between(m.second)) {
        return Ok(Start::Dart(m));
    }
    let edge = run(&back.half.outline, neck, back.shoulder).ok_or(MadeError::NoRoom)?;
    let long = length(&edge);
    if long < 3.0 {
        return Err(MadeError::NoRoom);
    }
    Ok(Start::At(super::curve::along(&edge, from_neck.clamp(1.0, long - 1.0))))
}

/// Fold a wedge out of the panel, from the armhole to the seam opposite: the armhole lies closer then, and
/// the seam keeps its length.
fn pinched(panel: &mut Panel, shoulder: Point, by: f64) -> Result<(), MadeError> {
    let Some(left) = panel.left.filter(|_| by > 0.01) else { return Ok(()) };
    let hole = run(&panel.outline, shoulder, panel.right.top).ok_or(MadeError::NoRoom)?;
    let start = super::curve::along(&hole, 0.5 * length(&hole));
    let edge = panel.edge(true).ok_or(MadeError::NoRoom)?;
    let end = super::frame::ray(&edge, start, kurbo::Vec2::new(-1.0, 0.0)).ok_or(MadeError::NoRoom)?;
    let opening = Opening { start, end, at_start: -by, at_end: 0.0 };
    let made = spread(&Piece { outline: panel.outline.clone(), inner: vec![] }, &[opening], None, false, 0.01);
    let made = made.map_err(|_| MadeError::NoRoom)?;
    let moves: Vec<_> = made.parts.iter().map(|p| p.1).collect();
    let follow = |p| followed(&made.outline, &moves, p);
    let ends = |e: Ends| Ends { top: follow(e.top), low: follow(e.low) };
    (panel.left, panel.right) = (Some(ends(left)), ends(panel.right));
    panel.outline = made.outline;
    if index(&panel.outline, panel.right.top).is_none() { Err(MadeError::NoRoom) } else { Ok(()) }
}
