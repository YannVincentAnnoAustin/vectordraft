//! Loose sleeves: pushed in at the shoulder and laid with a space beside the armhole, so that they hang
//! wide. The new seam may lie inside or outside the armhole; the square one goes down to a corner.

use kurbo::Affine;

use super::kind::{Key, Kind, Measures};
use super::made::Made;
use super::parts::{Draft, From, Laid, Seam, darts, divided, finished, laid, on_rest, on_upper, prepared};
use super::run::{arrives, at, bow_to, chain, close, curve, cut, end, leaves, long, pulled, right, solve, start, straight};
use super::side::{Arm, Body, Sleeve, Torso, swung};
use super::{Anchor, SleeveError, Turn, lay, yokes};
use crate::shape::{Line, backwards, inside};

/// How far below its corner a square sleeve is cut under the arm to open it (cm).
const CUT_BELOW: f64 = 6.0;
/// How far below its corner a sleeve opened there starts to run out, as a multiple of the opening.
const REACH: f64 = 4.0;
/// A sleeve may lose so much of its width under the arm (cm).
const NARROWER: f64 = 6.0;
/// How far the seam from a yoke to the notch bows, as a part of its length.
const BOW: f64 = 0.08;
/// How far a seam like that of a raglan sleeve bows (cm).
const RAGLAN: f64 = 1.0;

pub(super) fn loose(front: &Body, back: &Body, sleeve: &Sleeve, m: &Measures) -> Result<Made, SleeveError> {
    let mut notes = vec![];
    let (bodies, arms) = prepared([front, back], sleeve, m, &mut notes)?;
    let square = m.kind == Kind::Square;
    let lower = m.get(Key::Deepen) * m.get(Key::Share);
    let gap = -m.get(Key::Short);
    let more = long(&arms[1].under) - long(&arms[0].under);
    let sides = laid(bodies, arms, gap, |_, body, arm, gap| {
        if square {
            let arm = lowered(arm, lower)?;
            return swung(&arm, arm.underarm(), body.underarm(), body, gap);
        }
        let arm = apart(body, arm, gap, m.get(Key::Apart))?;
        slimmed(arm, 0.5 * m.get(Key::Slim)).ok_or(SleeveError::NoRoom)
    })?;
    let from = |s: &Laid| match m.kind {
        Kind::LooseOutside | Kind::LooseYokes => s.shoulder() + m.get(Key::From),
        Kind::LooseYoke => 0.0,
        _ => s.shoulder() - m.get(Key::From),
    };
    // Pushed in as they are, the halves go on almost straight from the shoulder: only that is a dart.
    let dart = match m.kind {
        Kind::LooseYoke => sides.each_ref().map(Laid::shoulder),
        Kind::LooseYokes => darts(&sides, |s| if m.get(Key::Form) < 1.5 { from(s) } else { 0.0 }),
        _ => [0.0; 2],
    };
    let [seam_f, seam_b] = sides.each_ref().map(|s| seam(s, from(s), m).ok_or(SleeveError::NoRoom));
    let [front, back] = sides;
    let ended = |s: &Laid, seam: &Path, by: f64| {
        if square { lifted(s, seam, m.get(Key::Lift) + by, m.get(Key::High) > 0.5) } else { bent(s, seam, lower + by) }
    };
    let (seam_f, seam_b) = (seam_f?, seam_b?);
    // Both change by the same, one more and one less, until the halves are as different as they were.
    let both = |by: f64| Some((ended(&front, &seam_f, -by)?, ended(&back, &seam_b, by)?));
    both(0.0).ok_or(SleeveError::OutOfReach)?;
    let by = solve(|by| both(by).map(|(f, b)| long(&b.0) - long(&f.0) - more), 0.0, 0.2, [-3.0, 3.0]).ok_or(SleeveError::Unequal)?;
    let (new_f, new_b) = both(by).ok_or(SleeveError::OutOfReach)?;
    let one = |side: Laid, path: Path, (under, low): (Line, Line)| {
        let side = Laid { arm: Arm { under, low: low.clone(), ..side.arm }, ..side };
        let seam = Seam { from: path.from, path: path.common, body: path.body, sleeve: low };
        let drafts = match path.yoke {
            Some(Yoke::Above(edge)) => yokes::below(&side, m, &edge, &seam.path, &seam.body)?,
            Some(Yoke::InOne(edge)) => yokes::folded(&side, divided(&side, &seam).ok_or(SleeveError::NoRoom)?, edge, m)?,
            None => divided(&side, &seam).ok_or(SleeveError::NoRoom)?.into(),
        };
        Ok::<(Torso, Vec<Draft>), SleeveError>((side.body, drafts))
    };
    Ok(Made::of(finished([one(front, seam_f, new_f)?, one(back, seam_b, new_b)?], m, dart)?, notes))
}

/// The sleeve without the uppermost `depth` of its seam under the arm.
fn lowered(arm: &Arm, depth: f64) -> Result<Arm, SleeveError> {
    let (under, _) = arm.shortened(depth).ok_or(SleeveError::NoRoom)?;
    Ok(Arm { under, ..arm.clone() })
}

/// Lay the sleeve's top `gap` beyond the end of the shoulder and turn it until its cap is `apart` from the
/// notch of the armhole.
fn apart(body: &Torso, arm: &Arm, gap: f64, apart: f64) -> Result<Arm, SleeveError> {
    let top = body.tip() + arrives(&body.shoulder) * gap;
    let notch = body.notch();
    let arm = arm.turned(lay(&Anchor::new(arm.top(), top), &Turn::ToPoint { point: arm.notch(), on: notch })?.by);
    let cap = chain(&[&arm.low, &arm.cap]);
    let whole = close(&[&arm.upper, &arm.hem, &arm.under, &arm.low, &arm.cap]);
    let off = |angle: f64| {
        let q = Affine::rotate_about(-angle, top) * notch;
        let far = cap.nearest(q)?.distance;
        Some(if inside(&whole.to_path(), q) { -far } else { far } - apart)
    };
    let angle = solve(off, 0.0, 0.03, [-0.8, 0.8]).ok_or(SleeveError::OutOfReach)?;
    Ok(arm.turned(Affine::rotate_about(angle, top)))
}

/// The sleeve made narrower by `cm` along the upper arm.
fn slimmed(arm: Arm, cm: f64) -> Option<Arm> {
    if cm <= 0.0 {
        return Some(arm);
    }
    let [_, hem] = cut(&arm.hem, cm)?;
    let by = right(end(&arm.upper) - start(&arm.upper)) * cm;
    let moved = arm.upper.turned(Affine::translate(by));
    Some(Arm { upper: pulled(&moved, start(&hem) - end(&moved)), hem, cap: pulled(&arm.cap, by), ..arm })
}

/// A yoke that the seam begins at: with its own edge, or in one with the sleeve and with an edge so long.
enum Yoke {
    Above(yokes::Edge),
    InOne(f64),
}

/// The new seam: where it begins, what piece and sleeve have in common, and how the piece goes on.
struct Path {
    from: From,
    common: Line,
    body: Line,
    yoke: Option<Yoke>,
}

fn seam(laid: &Laid, from: f64, m: &Measures) -> Option<Path> {
    if m.kind == Kind::LooseYokes {
        return with_yoke(laid, m);
    }
    let body = &laid.body;
    let beside = body.notch() - body.out * m.get(Key::Inset);
    let corner = body.underarm();
    let (from, begins, out) = if m.kind == Kind::LooseYoke {
        // First along the shoulder, then round into the armhole.
        let neck = m.get(Key::Neck) + laid.which.of(0.0, m.get(Key::BackMore));
        let begins = on_rest(body, neck).filter(|_| neck > 0.0 && neck < body.neckline - 0.5)?;
        (From::Rest(neck), begins, body.tip() - body.neck())
    } else {
        let begins = on_upper(laid, from)?;
        let [_, goes] = cut(&laid.upper, from)?;
        (From::Upper(from), begins, right(leaves(&goes)))
    };
    if m.kind == Kind::Square {
        let low = beside + body.down * (corner - beside).dot(body.down);
        let room = (corner - low).dot(body.out) > 1.0;
        let common = chain(&[&curve(begins, out, beside, body.down), &straight(beside, low)]);
        if m.get(Key::High) > 0.5 {
            // Sleeve and piece part beside the notch already.
            let body = chain(&[&straight(beside, low), &straight(low, corner)]);
            return room.then(|| Path { from, common: curve(begins, out, beside, laid.body.down), body, yoke: None });
        }
        return room.then(|| Path { from, common, body: straight(low, corner), yoke: None });
    }
    let way = arrives(&body.upper);
    let first_part =
        if m.kind == Kind::LooseYoke && m.get(Key::Line) > 0.5 { bow_to(begins, beside, way, -RAGLAN) } else { curve(begins, out, beside, way) };
    let rest = curve(beside, way, corner, body.out);
    let [first, second] = cut(&rest, m.get(Key::Lower)).filter(|[_, l]| long(l) > 2.0)?;
    Some(Path { from, common: chain(&[&first_part, &first]), body: second, yoke: None })
}

/// The seam of a sleeve below a yoke, or in one with it: down to the notch, where sleeve and piece part.
fn with_yoke(laid: &Laid, m: &Measures) -> Option<Path> {
    let body = &laid.body;
    let (notch, way) = (body.notch(), arrives(&body.upper));
    let low = curve(notch, way, body.underarm(), body.out);
    let form = m.get(Key::Form).round();
    if form < 2.0 {
        let edge = yokes::edge(laid, m, form > 0.5)?;
        let meets = at(&edge.line, long(&edge.line) - m.get(Key::Meets))?;
        let common = bow_to(meets, notch, way, -BOW * meets.distance(notch));
        return Some(Path { from: From::Rest(0.0), common, body: low, yoke: Some(Yoke::Above(edge)) });
    }
    let (from, edge, along) = yokes::strip(laid, m, Some(m.get(Key::YokeBack)))?;
    let common = chain(&[&edge, &curve(end(&edge), along, notch, way)]);
    Some(Path { from, common, body: low, yoke: Some(Yoke::InOne(long(&edge))) })
}

/// The sleeve's seam under the arm without its uppermost `depth`, and its edge from there to the seam's
/// turning point: the edge of the piece turned over, so that it is as long.
fn bent(laid: &Laid, seam: &Path, depth: f64) -> Option<(Line, Line)> {
    let (rest, out) = laid.arm.shortened(depth)?;
    let (turns, corner) = (start(&seam.body), end(&seam.body));
    let far = turns.distance(corner);
    // Square out of the sleeve to where it is as far from the turning point as the corner of the piece, or
    // as near to that as it gets.
    let from = end(&rest) - turns;
    let half = from.dot(out);
    let x = -half + (half * half - from.hypot2() + far * far).max(0.0).sqrt();
    let to = turns + (from + out * x).normalize() * far;
    let middle = (corner - turns).normalize() + (to - turns).normalize();
    if middle.hypot() < 0.1 || (to - end(&rest)).dot(out) < -NARROWER {
        return None;
    }
    let low = backwards(&seam.body.turned(Affine::reflect(turns, middle)));
    Some((pulled(&rest, to - end(&rest)), low))
}

/// The same for a square sleeve, which lies with its corner on that of the piece: it is cut from the seam
/// under the arm to the inner corner and opened by `by` for raising the arm; `high` from the underarm up to the
/// place beside the notch.
fn lifted(laid: &Laid, seam: &Path, by: f64, high: bool) -> Option<(Line, Line)> {
    let turns = start(&seam.body);
    let under = &laid.arm.under;
    // Opened at the very top, the seam runs out to the turned tip in one long bow.
    let below = if high { (REACH * by).min(0.6 * long(under)) } else { CUT_BELOW };
    let [rest, piece] = cut(under, long(under) - below)?;
    let low = backwards(&seam.body);
    let sine = by / (2.0 * turns.distance(if high { end(under) } else { end(&rest) }));
    if sine.abs() > 0.5 {
        return None;
    }
    let angle = -2.0 * sine.asin();
    let turn = Affine::rotate_about(angle, turns);
    let (from, along, to) = (end(&rest), arrives(&rest), turn * end(&piece));
    let into = if high {
        let across = (to - from).normalize();
        across * (2.0 * along.dot(across)) - along
    } else {
        arrives(&piece.turned(turn))
    };
    let new = curve(from, along, to, into);
    Some((chain(&[&rest, &new]), low.turned(turn)))
}
