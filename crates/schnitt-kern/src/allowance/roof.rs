//! Darts, and the "dart roof": the cutting line across a dart's mouth.
//!
//! The dart is closed by turning the second side about the tip until both legs lie on each other.
//! There the cutting line runs on as if there was no dart. The cloth of the dart itself lies folded
//! under one of the two sides: its half next to that side is folded back along the leg, a mirror
//! image; the other half lies flat beside its own side. So the roof is the edge of that one side,
//! once mirrored in its leg and once turned along with the dart.

use std::f64::consts::{PI, TAU};

use kurbo::{Affine, Point, Vec2};

use super::corner::{Arm, How, Join, Place, Spot, first_on_line, loose, solve};
use super::edge::{Seg, WELD, all_turned, reversed};
use super::{Corner, Fold};
use crate::measure::{directions, seams};
use crate::shape::Line;

/// The widest and the narrowest opening at the tip that count as a dart, as in `cut`.
const WIDEST: f64 = 75.0 * PI / 180.0;
const NARROWEST: f64 = 0.01 * PI / 180.0;
/// A dart's longer leg is at most this many times as long as the shorter one: otherwise it is an
/// ordinary inner corner between two seams.
const UNEQUAL: f64 = 1.5;
/// Legs that differ by less than this are equally long (cm).
const EQUAL: f64 = 0.005;

/// A dart in an outline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DartAt {
    /// The corner at the tip. The legs are the seams `corner` and the one after it.
    pub corner: usize,
    pub tip: Point,
    /// The opening at the tip (radians).
    pub opening: f64,
    /// The straight length of the first leg and of the second one (cm).
    pub legs: (f64, f64),
}

/// The darts of a closed outline, in the order of its seams.
pub fn darts(outline: &Line) -> Vec<DartAt> {
    let all = seams(outline);
    let n = all.len();
    if !outline.closed || n < 3 {
        return vec![];
    }
    let sense = outline.signed_area();
    let one = |(i, leg): (usize, &crate::measure::Seam)| {
        let next = all.get((i + 1) % n)?;
        let long = (leg.start - leg.end).hypot();
        // A dart that was closed but whose curved legs are still there: its mouth is shut.
        if n > 3 && long > EQUAL && leg.start.distance(next.end) < EQUAL {
            return Some(DartAt { corner: i, tip: leg.end, opening: 0.0, legs: (long, long) });
        }
        let (arrive, leave) = directions(outline, leg.to);
        if sense * arrive?.cross(leave?) >= 0.0 {
            return None;
        }
        let (back, out) = (leg.start - leg.end, next.end - next.start);
        let turn = if sense > 0.0 { back.cross(out) } else { out.cross(back) }.atan2(back.dot(out)).rem_euclid(TAU);
        let legs = (back.hypot(), out.hypot());
        let alike = legs.0.max(legs.1) <= UNEQUAL * legs.0.min(legs.1);
        (alike && (NARROWEST..=WIDEST).contains(&turn)).then_some(DartAt { corner: i, tip: leg.end, opening: turn, legs })
    };
    all.iter().enumerate().filter_map(one).collect()
}

/// What the roof found out about its dart.
pub(super) struct Roof {
    pub join: Join,
    /// How much longer one leg is, when they differ.
    pub step: Option<f64>,
    /// The edge beside the dart did not reach to its middle, and the mouth is bridged straight.
    pub straight: bool,
}

/// The dart in the outline as it is worked on, which turns from x to y.
struct Closing {
    tip: Point,
    /// Along the first leg, from the tip to the mouth.
    leg: Vec2,
    opening: f64,
    close: Affine,
}

/// The cutting line in the closed piece, divided where it crosses the closed dart.
struct Divided {
    a: Spot,
    /// From where arm `a` is left to the closed dart, and from there to arm `b`.
    before: Vec<Seg>,
    after: Vec<Seg>,
    b: Spot,
}

/// The roof between the edges `a` before the dart and `b` after it. `mouth` is the end of the first leg.
pub(super) fn roof(a: &Arm, b: &Arm, dart: &DartAt, mouth: Point, fold: Fold, limit: f64) -> Roof {
    let leg = (mouth - dart.tip).normalize();
    let c = Closing { tip: dart.tip, leg, opening: dart.opening, close: Affine::rotate_about(-dart.opening, dart.tip) };
    let shut = b.turned(c.close);
    let reach = limit * a.width.max(b.width);
    // Leaving along the closed second side, which `b` arrives from.
    let place = Place { p: mouth, convex: a.dir.cross(-shut.dir) >= 0.0, reach };
    let differ = (dart.legs.0 - dart.legs.1).abs();
    let step = (differ > EQUAL).then_some(differ);
    let divided = if step.is_some() { stepped(a, &shut, &c, reach + differ, fold) } else { joined(a, &shut, &c, place) };
    let flat = || {
        let outer = Place { p: mouth, convex: true, reach };
        Roof { join: loose(a, b, outer), step, straight: true }
    };
    let Some(d) = divided else { return flat() };
    let Some(across) = across(a, &shut, &d, &c, fold) else { return flat() };
    let mut between = d.before;
    between.extend(across);
    between.extend(all_turned(&d.after, c.close.inverse()));
    Roof { join: Join { a: d.a, b: d.b, between, how: How::AsAsked }, step, straight: false }
}

/// The closed piece's edge as one line, divided at the closed dart.
fn joined(a: &Arm, b: &Arm, c: &Closing, at: Place) -> Option<Divided> {
    let j = solve(Corner::Extend, a, b, at);
    let least = 0.5 * (at.p - c.tip).hypot();
    let on = |segs: &[Seg], backwards: bool| first_on_line(segs, c.tip, c.leg, least, f64::MAX, backwards);
    if let Some((s, _)) = on(&j.between, false) {
        let (before, after) = split(&j.between, s);
        return Some(Divided { a: j.a, before, after, b: j.b });
    }
    let first = a.until(j.a);
    let meet = first.last()?.end();
    if j.between.is_empty() && (meet - c.tip).cross(c.leg).abs() < 1e-6 {
        return Some(Divided { a: j.a, before: vec![], after: vec![], b: j.b });
    }
    // One side reaches over the dart: its last stretch belongs to the other half.
    if let Some((s, _)) = on(&first, true) {
        let mut after = split(&first, s).1;
        after.extend(j.between);
        return Some(Divided { a: within(s, j.a), before: vec![], after, b: j.b });
    }
    let second = b.until(j.b);
    let (s, _) = on(&second, true)?;
    let mut before = j.between;
    before.extend(reversed(&split(&second, s).1));
    Some(Divided { a: j.a, before, after: vec![], b: within(s, j.b) })
}

/// A place on an arm that was cut off at `end`, as a place on the whole arm.
fn within(s: Spot, end: Spot) -> Spot {
    if s.seg == end.seg { Spot { u: s.u * end.u, ..s } } else { s }
}

/// Legs of different length: both edges run to the closed dart, with a step along it.
fn stepped(a: &Arm, b: &Arm, c: &Closing, reach: f64, fold: Fold) -> Option<Divided> {
    let mouth = |arm: &Arm| (arm.end() - c.tip).dot(c.leg);
    let far = 3.0 * reach.max(1.0) + mouth(a).max(mouth(b));
    let on = |arm: &Arm| first_on_line(&arm.longer(far), c.tip, c.leg, 0.5 * mouth(arm), far, true);
    let ((sa, p), (sb, q)) = (on(a)?, on(b)?);
    let ((sa, mut before), (sb, back)) = (a.left_at(sa, p), b.left_at(sb, q));
    let mut after = reversed(&back);
    if p.distance(q) > WELD {
        match fold {
            Fold::Start => after.insert(0, Seg::line(p, q)),
            Fold::End => before.push(Seg::line(p, q)),
        }
    }
    Some(Divided { a: sa, before, after, b: sb })
}

fn split(segs: &[Seg], s: Spot) -> (Vec<Seg>, Vec<Seg>) {
    let mut before: Vec<Seg> = segs.iter().take(s.seg).copied().collect();
    let mut after = vec![];
    if let Some(m) = segs.get(s.seg) {
        before.extend((s.u > 1e-9).then(|| m.part(0.0, s.u)));
        after.extend((s.u < 1.0 - 1e-9).then(|| m.part(s.u, 1.0)));
    }
    after.extend(segs.iter().skip(s.seg + 1));
    (before, after)
}

/// The cutting line from the first leg to the second one, over the open dart.
fn across(a: &Arm, b: &Arm, d: &Divided, c: &Closing, fold: Fold) -> Option<Vec<Seg>> {
    let fold_back = Affine::reflect(c.tip, c.leg);
    let open = c.close.inverse();
    // The edge the dart lies under, from the closed dart outwards.
    let (mut under, side) = match fold {
        Fold::Start => {
            let mut s = a.until(d.a);
            s.extend(&d.before);
            (reversed(&s), -1.0)
        }
        Fold::End => {
            let mut s = d.after.clone();
            s.extend(reversed(&b.until(d.b)));
            (s, 1.0)
        }
    };
    let last = *under.last()?;
    let far = (last.end() - c.tip).hypot() + 10.0;
    under.push(Seg::line(last.end(), last.end() + far * last.end_dir()));
    let middle = Affine::rotate(side * c.opening / 2.0) * c.leg.to_point();
    let (s, _) = first_on_line(&under, c.tip, middle.to_vec2(), 0.0, f64::MAX, false)?;
    let half = split(&under, s).0;
    let mut out = match fold {
        Fold::Start => all_turned(&half, fold_back),
        Fold::End => half.clone(),
    };
    let back = reversed(&half);
    out.extend(match fold {
        Fold::Start => all_turned(&back, open),
        Fold::End => all_turned(&all_turned(&back, fold_back), open),
    });
    Some(out)
}
