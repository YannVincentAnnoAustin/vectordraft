//! A sleeve in one with the whole yoke of the back, which reaches a little over the shoulder to the front. A seam
//! from the yoke's corner at the back runs down to the hem.

use kurbo::{Affine, CubicBez, Point};

use super::SleeveError;
use super::kind::{Key, Measures};
use super::made::{Joint, Note};
use super::parts::{Draft, Which, carried, neck_part, on_rest};
use super::pleated::onto;
use super::run::{chain, close, cut, end, hit, long, right, solve, start, straight};
use super::side::{Arm, Torso};
use crate::shape::{Line, Node, backwards, bowed};

/// How far both edges of the new seam bow outwards (cm).
const BOWS: f64 = 0.7;
/// What the note calls the difference between the cap and the armhole of the yoke.
const EASE: &str = "Cap at the yoke, longer than the armhole of the yoke by";

/// Front or back without its yoke.
struct Below {
    piece: Draft,
    /// From the neckline or the centre to the armhole.
    edge: Line,
    /// How much of the armhole above the notch is left, and how much went.
    left: f64,
    went: f64,
}

fn below(which: Which, body: &Torso, far: f64, down: f64) -> Option<Below> {
    let (left, whole) = (long(&body.upper) - down, long(&body.rest));
    let [_, upper] = cut(&body.upper, down).filter(|_| left > 0.5)?;
    let edge = straight(on_rest(body, far)?, start(&upper));
    let [rest, _] = cut(&body.rest, whole - far)?;
    let armhole = chain(&[&upper, &body.low]);
    let outline = close(&[&edge, &armhole, &body.side, &rest]);
    let seams = vec![
        (which.of(Joint::FrontYoke, Joint::BackYoke), edge.clone()),
        (which.armhole(), armhole),
        (Joint::Side, body.side.clone()),
    ];
    let mut drafts = [Draft::new(which.body(), outline, vec![body.notch()], seams)];
    carried(&body.inner, &[], &mut drafts);
    let [piece] = drafts;
    Some(Below { piece, edge, left, went: down })
}

pub(super) fn joined([front, back]: &[Torso; 2], [arm_f, arm_b]: &[Arm; 2], m: &Measures, notes: &mut Vec<Note>) -> Result<Vec<Draft>, SleeveError> {
    let strip = m.get(Key::Yoke);
    let deep = back.neckline + m.get(Key::YokeBack);
    let level = on_rest(back, deep).and_then(|p| hit(&back.upper, p, back.out)).ok_or(SleeveError::NoRoom)?;
    let front_too = strip < front.neckline - 0.5;
    let f = below(Which::Front, front, strip, strip).filter(|_| front_too).ok_or(SleeveError::NoRoom)?;
    let b = below(Which::Back, back, deep, level).ok_or(SleeveError::NoRoom)?;
    let (sleeve_f, sleeve_b, ease) = sleeves([front, back], [arm_f, arm_b], [&f, &b], m).ok_or(SleeveError::OutOfReach)?;
    notes.extend([Note::Length(EASE, ease), Note::AtCentre]);
    let done = [
        f.piece.checked()?.turned(front.back),
        sleeve_f.checked()?.turned(front.back),
        b.piece.checked()?.turned(back.back),
        sleeve_b.checked()?.turned(back.back),
    ];
    Ok(done.into())
}

/// The sleeve with the yoke, the part behind it, and what the cap is longer than the armhole of the yoke.
fn sleeves([front, back]: [&Torso; 2], [arm_f, arm_b]: [&Arm; 2], [f, b]: [&Below; 2], m: &Measures) -> Option<(Draft, Draft, f64)> {
    let ([cap_f, over_f], [cap_b, over_b]) = (cut(&arm_f.cap, f.left)?, cut(&arm_b.cap, b.left)?);
    let (at_f, at_b) = (end(&cap_f), end(&cap_b));
    // The strip of the front lies at the shoulder of the back.
    let strip = onto([front.neck(), front.tip()], [back.neck(), back.tip()]);
    let corners = [end(&b.edge), strip * end(&f.edge)];
    let wide = corners[0].distance(corners[1]);
    // The back half of the sleeve lies along the front one, turned around the hem until the yoke fits between the
    // two places on the cap.
    let hem = end(&arm_f.upper);
    let beside = onto([end(&arm_b.upper), start(&arm_b.upper)], [hem, start(&arm_f.upper)]);
    let turned = |angle: f64| Affine::rotate_about(angle, hem) * beside;
    let angle = solve(|a| Some((turned(a) * at_b).distance(at_f) - wide), 0.0, 0.02, [-0.5, 0.5])?;
    let to_front = turned(angle);
    let yoke = onto(corners, [to_front * at_b, at_f]);

    let [near, far] = cut(&arm_b.hem, m.get(Key::Behind))?;
    let (seam, seam_b) = (bow(to_front * at_b, to_front * end(&near)), bow(at_b, end(&near)));
    let joint = |w: Which| w.of(Joint::FrontYoke, Joint::BackYoke);
    let edge_f = f.edge.turned(yoke * strip);
    let edge_b = b.edge.turned(yoke);
    let neck_f = neck_part(front, far_of(front, &f.edge))?.turned(yoke * strip);
    let neck_b = backwards(&neck_part(back, far_of(back, &b.edge))?).turned(yoke);
    let armhole_f = chain(&[&arm_f.low, &cap_f]);
    let armhole_b = chain(&[&arm_b.low, &cap_b]);
    let hem_b = backwards(&near).turned(to_front);
    let outline = close(&[&hem_b, &arm_f.hem, &arm_f.under, &armhole_f, &backwards(&edge_f), &neck_f, &neck_b, &edge_b, &seam]);
    let seams = vec![
        (joint(Which::Front), edge_f),
        (joint(Which::Back), edge_b),
        (Joint::FrontArmhole, backwards(&armhole_f)),
        (Joint::UnderArm, arm_f.under.clone()),
        (Joint::UpperArm, seam),
    ];
    let shoulder = yoke * back.neck();
    let mut first = Draft::new(Which::Front.sleeve(), outline, vec![arm_f.notch(), at_f, shoulder, to_front * at_b], seams);
    carried(&[], &arm_f.inner, std::slice::from_mut(&mut first));
    let outline = close(&[&seam_b, &far, &arm_b.under, &armhole_b]);
    let seams = vec![(Joint::BackArmhole, backwards(&armhole_b)), (Joint::UnderArm, arm_b.under.clone()), (Joint::UpperArm, seam_b)];
    let mut second = Draft::new(Which::Back.sleeve(), outline, vec![arm_b.notch(), at_b], seams);
    carried(&[], &arm_b.inner, std::slice::from_mut(&mut second));
    Some((first, second, long(&over_f) + long(&over_b) - f.went - b.went))
}

/// How far from the neck along neckline and centre an edge begins.
fn far_of(body: &Torso, edge: &Line) -> f64 {
    long(&body.rest) - super::run::far_along(&body.rest, start(edge))
}

/// From `a` to `b`, bowed out to the left.
fn bow(a: Point, b: Point) -> Line {
    let bow = bowed(&CubicBez::new(a, a, b, b), 0.5, a.midpoint(b) - right(b - a) * BOWS);
    Line { nodes: vec![Node::new(bow.p0, bow.p0, bow.p1), Node::new(bow.p3, bow.p2, bow.p3)], closed: false }
}
