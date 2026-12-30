//! The half kimono: one half of the sleeve is cut in one with the front or the back and gets half a gusset; the
//! other half is set into its armhole, with a cap that is as much lower.

use super::SleeveError;
use super::gusset::half as half_kite;
use super::kimono::{corner, corner_on, with_gusset};
use super::kind::{Key, Measures};
use super::made::{Joint, Made, Note};
use super::parts::{Draft, Which, carried, laid_on};
use super::run::{arrives, at, close, curve, cut, end, leaves, long, start};
use super::side::{Arm, Body, Sleeve, Torso, after, fitted, swung};
use crate::shape::backwards;

/// What the note calls the difference between the cap and the armhole.
pub const EASE: &str = "Ease of the half cap above the notch";

pub(super) fn half(bodies: [&Body; 2], sleeve: &Sleeve, m: &Measures) -> Result<Made, SleeveError> {
    let mut notes = vec![];
    let at_back = m.get(Key::On) > 0.5;
    let own = if at_back { Which::Back } else { Which::Front };
    // Only the armhole that goes is opened.
    let still = m.clone().with(Key::Loosen, 0.0).ok_or(SleeveError::NoRoom)?;
    let mut torso = |which: Which| Torso::of(which.of(bodies[0], bodies[1]), if which == own { m } else { &still }, &mut notes);
    let torsos = [torso(Which::Front)?, torso(Which::Back)?];
    let [front, back] = fitted(&Arm::pair(sleeve, m)?, &torsos, &still)?;
    let [body_f, body_b] = torsos;
    let (body, arm, body_o, arm_o) = if at_back { (body_b, back, body_f, front) } else { (body_f, front, body_b, back) };
    let to_front = if at_back { body_o.back } else { body.back };

    let (at_corner, width) = corner(&body, own, m).ok_or(SleeveError::NoRoom)?;
    let on_arm = corner_on(&arm, own, width, m).ok_or(SleeveError::NoRoom)?;
    let side = laid_on(own, &body, swung(&arm, on_arm, at_corner, &body, m.get(Key::Gap))?)?;
    let (mut piece, edges) = with_gusset(&side, at_corner, width, m, &mut notes)?;
    let lengths = [m.get(Key::Side), m.get(Key::Under)];
    let gusset = half_kite(&edges, lengths, at_back).ok_or(SleeveError::NoRoom)?;

    // The shoulder is sewn to the other piece, the rest of the upper edge to the other half.
    let upper = after(&side.upper, side.shoulder()).ok_or(SleeveError::NoRoom)?;
    let wanted = long(&upper);
    piece.seams.retain(|(j, _)| *j != Joint::UpperArm);
    piece.seams.extend([(Joint::Shoulder, side.body.shoulder.clone()), (Joint::UpperArm, upper)]);
    let other = if at_back { Which::Front } else { Which::Back };
    let set_in = capped(&body_o, arm_o, wanted).ok_or(SleeveError::OutOfReach)?;
    notes.push(Note::Length(EASE, long(&set_in.cap) - long(&body_o.upper)));
    let [body_o, arm_o] =
        [plain(other, &body_o, lengths[0]), whole_half(other, &set_in, body_o.back, lengths[1])].map(|d| d.ok_or(SleeveError::NoRoom));

    let piece = piece.checked()?.turned(side.body.back);
    let (body_o, arm_o) = (body_o?.checked()?, arm_o?.checked()?);
    // Front pieces first.
    let drafts = if at_back { vec![body_o, arm_o, piece] } else { vec![piece, body_o, arm_o] };
    let gusset = gusset.checked()?.turned(to_front);
    Ok(Made::of(drafts.into_iter().chain([gusset]).collect(), notes))
}

/// The half that is set in, with an upper arm that is `upper` long and a cap drawn anew from there to the notch.
fn capped(body: &Torso, arm: Arm, upper: f64) -> Option<Arm> {
    let less = long(&arm.upper) - upper;
    let [_, rest] = cut(&arm.upper, less.max(0.0))?;
    let cap = curve(arm.notch(), leaves(&arm.cap), start(&rest), arrives(&arm.cap));
    // An armhole that is much longer than the cap can't take it.
    (less >= 0.0 && long(&cap) > 0.7 * long(&body.upper)).then_some(Arm { upper: rest, cap, ..arm })
}

/// The seams of the piece that stays, whose uppermost `side` is sewn to the gusset.
fn plain(which: Which, body: &Torso, side: f64) -> Option<Draft> {
    let [first, rest] = cut(&body.side, side)?;
    let seams = vec![
        (Joint::Shoulder, body.shoulder.clone()),
        (which.of(Joint::FrontLow, Joint::BackLow), body.low.clone()),
        (which.of(Joint::FrontGusset, Joint::BackGusset), first),
        (Joint::Side, rest),
    ];
    let outline = close(&[&body.shoulder, &body.upper, &body.low, &body.side, &body.rest]);
    let mut drafts = [Draft::new(which.body(), outline, vec![body.notch(), at(&body.side, side)?], seams)];
    carried(&body.inner, &[], &mut drafts);
    let [draft] = drafts;
    Some(draft.turned(body.back))
}

fn whole_half(which: Which, arm: &Arm, back: kurbo::Affine, under: f64) -> Option<Draft> {
    let [rest, last] = cut(&arm.under, long(&arm.under) - under)?;
    let seams = vec![
        (which.of(Joint::FrontLow, Joint::BackLow), backwards(&arm.low)),
        (which.of(Joint::FrontGussetSleeve, Joint::BackGussetSleeve), last),
        (Joint::UnderArm, rest.clone()),
        (Joint::UpperArm, arm.upper.clone()),
    ];
    let outline = close(&[&arm.upper, &arm.hem, &arm.under, &arm.low, &arm.cap]);
    let mut drafts = [Draft::new(which.sleeve(), outline, vec![arm.notch(), end(&rest)], seams)];
    carried(&[], &arm.inner, &mut drafts);
    let [draft] = drafts;
    Some(draft.turned(back))
}
