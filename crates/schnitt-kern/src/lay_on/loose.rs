//! Loose sleeves: pushed in at the shoulder and laid with a space beside the armhole, so that they hang
//! wide. The new seam may lie inside or outside the armhole; the square one goes down to a corner.

use kurbo::Affine;

use super::kind::{Key, Kind, Measures};
use super::made::Made;
use super::parts::{Draft, From, Laid, Seam, divided, finished, laid, on_rest, on_upper, prepared};
use super::run::{arrives, chain, close, curve, cut, end, leaves, long, pulled, right, solve, start, straight};
use super::side::{Arm, Body, Sleeve, Torso, swung};
use super::{Anchor, SleeveError, Turn, lay};
use crate::shape::{Line, backwards, inside};

/// How far below its corner a square sleeve is cut under the arm to open it (cm).
const CUT_BELOW: f64 = 6.0;
/// A sleeve may lose so much of its width under the arm (cm).
const NARROWER: f64 = 6.0;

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
        apart(body, arm, gap, m.get(Key::Apart))
    })?;
    let from = |s: &Laid| match m.kind {
        Kind::LooseOutside => s.shoulder() + m.get(Key::From),
        Kind::LooseYoke => 0.0,
        _ => s.shoulder() - m.get(Key::From),
    };
    // Pushed in as they are, the halves go on almost straight from the shoulder: only that is a dart.
    let dart = if m.kind == Kind::LooseYoke { sides.each_ref().map(Laid::shoulder) } else { [0.0; 2] };
    let [seam_f, seam_b] = sides.each_ref().map(|s| seam(s, from(s), m).ok_or(SleeveError::NoRoom));
    let [front, back] = sides;
    let ended = |s: &Laid, seam: &Path, by: f64| if square { lifted(s, seam, m.get(Key::Lift) + by) } else { bent(s, seam, lower + by) };
    let (seam_f, seam_b) = (seam_f?, seam_b?);
    // Both change by the same, one more and one less, until the halves are as different as they were.
    let both = |by: f64| Some((ended(&front, &seam_f, -by)?, ended(&back, &seam_b, by)?));
    both(0.0).ok_or(SleeveError::OutOfReach)?;
    let by = solve(|by| both(by).map(|(f, b)| long(&b.0) - long(&f.0) - more), 0.0, 0.2, [-3.0, 3.0]).ok_or(SleeveError::Unequal)?;
    let (new_f, new_b) = both(by).ok_or(SleeveError::OutOfReach)?;
    let one = |side: Laid, path: Path, (under, low): (Line, Line)| {
        let side = Laid { arm: Arm { under, low: low.clone(), ..side.arm }, ..side };
        let seam = Seam { from: path.from, path: path.common, body: path.body, sleeve: low };
        let drafts = divided(&side, &seam).ok_or(SleeveError::NoRoom)?;
        Ok::<(Torso, Vec<Draft>), SleeveError>((side.body, drafts.into()))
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

/// The new seam: where it begins, what piece and sleeve have in common, and how the piece goes on.
struct Path {
    from: From,
    common: Line,
    body: Line,
}

fn seam(laid: &Laid, from: f64, m: &Measures) -> Option<Path> {
    let body = &laid.body;
    let beside = body.notch() - body.out * m.get(Key::Inset);
    let corner = body.underarm();
    let (from, begins, out) = if m.kind == Kind::LooseYoke {
        // First along the shoulder, then round into the armhole.
        let neck = m.get(Key::Neck);
        let begins = on_rest(body, neck).filter(|_| neck < body.neckline - 0.5)?;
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
        return room.then(|| Path { from, common, body: straight(low, corner) });
    }
    let way = arrives(&body.upper);
    let rest = curve(beside, way, corner, body.out);
    let [first, second] = cut(&rest, m.get(Key::Lower)).filter(|[_, l]| long(l) > 2.0)?;
    Some(Path { from, common: chain(&[&curve(begins, out, beside, way), &first]), body: second })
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
/// under the arm to the inner corner and opened by `by` for raising the arm.
fn lifted(laid: &Laid, seam: &Path, by: f64) -> Option<(Line, Line)> {
    let turns = start(&seam.body);
    let under = &laid.arm.under;
    let [rest, piece] = cut(under, long(under) - CUT_BELOW)?;
    let low = backwards(&seam.body);
    let sine = by / (2.0 * turns.distance(end(&rest)));
    if sine.abs() > 0.5 {
        return None;
    }
    let angle = -2.0 * sine.asin();
    let turn = Affine::rotate_about(angle, turns);
    let into = arrives(&piece.turned(turn));
    let new = curve(end(&rest), arrives(&rest), turn * end(&piece), into);
    Some((chain(&[&rest, &new]), low.turned(turn)))
}
