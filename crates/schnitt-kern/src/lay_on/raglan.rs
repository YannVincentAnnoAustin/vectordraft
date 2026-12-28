//! Sleeves whose seam comes from the neck, the shoulder, the centre or the arm and runs into the armhole
//! at its notch. The sleeve is laid on there, so that below it both keep their own edge.

use kurbo::{CubicBez, Point, Vec2};

use super::SleeveError;
use super::kimono::narrow;
use super::kind::{Key, Kind, Measures};
use super::made::{Joint, Made, Note, Role};
use super::parts::{
    Draft, From, Laid, Seam, Which, beside_armhole, beyond, carry, darts, divided, finished, laid, neck_part, off, on_rest, on_upper,
    prepared_and_fitted,
};
use super::run::{arrives, at, bow_to, chain, close, curve, cut, end, far_along, hit, leaves, long, part, right, start, straight};
use super::side::{Body, Sleeve, swung};
use super::whole::gathered;
use crate::shape::{Line, Node, backwards, bowed};
use crate::split::crossings;

/// How far down the centre a yoke of the back lies lower than at the armhole (cm).
const DROPS: f64 = 0.5;
/// Where the seam below a yoke would begin at the neck, and how far it bows (cm).
const BELOW_YOKE: (f64, f64) = (3.0, 1.25);

pub(super) fn raglan(front: &Body, back: &Body, sleeve: &Sleeve, m: &Measures) -> Result<Made, SleeveError> {
    let mut notes = vec![];
    let (bodies, arms) = prepared_and_fitted([front, back], sleeve, m, &mut notes)?;
    let sides = laid(bodies, arms, m.get(Key::Gap), |_, body, arm, gap| swung(arm, arm.notch(), body.notch(), body, gap))?;
    let inside = m.get(Key::Shoulder) * sides[0].shoulder();
    let dart = darts(&sides, |s| match m.kind {
        Kind::PointedYoke | Kind::RoundYoke | Kind::CrossSeam => s.shoulder() + m.get(Key::From),
        _ => inside,
    });
    // A pleat takes the dart up.
    let dart = if m.get(Key::Pleat) > 0.0 { [0.0; 2] } else { dart };
    let mut pairs = vec![];
    for side in &sides {
        let drafts = match m.kind {
            Kind::PointedYoke | Kind::RoundYoke => yokes(side, m)?,
            Kind::HalfRaglan => into_armhole(side, From::Upper(inside), None, m)?,
            Kind::YokeSleeve => yoke_sleeve(side, m)?,
            Kind::Princess => princess(side, m, &mut notes)?,
            Kind::CrossSeam => cross_seam(side, m)?,
            _ => into_armhole(side, From::Rest(m.get(Key::Neck)), None, m)?,
        };
        pairs.push((side.body.clone(), drafts));
    }
    let pairs = <[_; 2]>::try_from(pairs).map_err(|_| SleeveError::NoRoom)?;
    Ok(Made::of(finished(pairs, m, dart)?, notes))
}

/// The seam from its beginning bowed to the notch, where it runs on as the armhole.
fn into_armhole(laid: &Laid, from: From, bow: Option<f64>, m: &Measures) -> Result<Vec<Draft>, SleeveError> {
    let begins = match from {
        From::Rest(s) => on_rest(&laid.body, s).filter(|_| s < laid.body.neckline - 0.5),
        From::Upper(s) => on_upper(laid, s),
    };
    let begins = begins.ok_or(SleeveError::NoRoom)?;
    let path = bow_to(begins, laid.body.notch(), arrives(&laid.body.upper), -bow.unwrap_or(m.get(Key::Bow)));
    at_notch(laid, from, path)
}

/// The two pieces that a seam makes which ends at the notch.
fn at_notch(laid: &Laid, from: From, path: Line) -> Result<Vec<Draft>, SleeveError> {
    let seam = Seam { from, path, body: laid.body.low.clone(), sleeve: laid.arm.low.clone() };
    divided(laid, &seam).map(Vec::from).ok_or(SleeveError::NoRoom)
}

/// From the place `at`, beside the armhole, which runs in direction `way` there, down to the notch.
fn down_to_notch(laid: &Laid, at: Point, way: Vec2) -> Line {
    curve(at, way, laid.body.notch(), arrives(&laid.body.upper))
}

/// The sleeve with a yoke: along the yoke's lower edge to a corner beside the armhole, then down to the
/// notch. In front the yoke ends at the neckline, at the back at the centre.
fn yoke_sleeve(laid: &Laid, m: &Measures) -> Result<Vec<Draft>, SleeveError> {
    let body = &laid.body;
    let (corner, way) = beside_armhole(body, m.get(Key::Yoke), m.get(Key::Inset)).ok_or(SleeveError::NoRoom)?;
    let whole = long(&body.rest);
    let (from, edge) = match laid.which {
        Which::Front => {
            let s = m.get(Key::Yoke);
            let p = on_rest(body, s).filter(|_| s < body.neckline - 0.5).ok_or(SleeveError::NoRoom)?;
            (s, straight(p, corner))
        }
        Which::Back => {
            let s = whole - hit(&body.rest, corner + body.down * DROPS, -body.out).ok_or(SleeveError::NoRoom)?;
            let p = on_rest(body, s).filter(|_| s > body.neckline).ok_or(SleeveError::NoRoom)?;
            // First square to the centre, then up to the armhole.
            (s, curve(p, body.out, corner, (corner - p).normalize() * 2.0 - body.out))
        }
    };
    at_notch(laid, From::Rest(from), chain(&[&edge, &down_to_notch(laid, corner, way)]))
}

/// The side panel: from the hem up past the bust to a corner beside the armhole, then down to the notch.
/// The rest of the piece stays with the sleeve.
fn princess(laid: &Laid, m: &Measures, notes: &mut Vec<Note>) -> Result<Vec<Draft>, SleeveError> {
    let body = &laid.body;
    let above = long(&body.upper) - m.get(Key::Above);
    let (corner, way) = beside_armhole(body, above, m.get(Key::Inset)).ok_or(SleeveError::NoRoom)?;
    let hem = m.get(Key::PanelHem);
    let [strip, _] = cut(&body.rest, hem).ok_or(SleeveError::NoRoom)?;
    let bust = body.underarm() - body.out * m.get(Key::Panel);
    let up = curve(end(&strip), -body.down, bust, -body.down);
    let round = curve(bust, -body.down, corner, body.out - body.down * 0.5);
    let edge = chain(&[&up, &round]);
    let room = off(&edge, laid.arm.underarm()).min(off(&laid.arm.under, bust));
    narrow(room, notes);
    // The seam meets the edge of the piece only where it begins.
    if crossings(&edge, &body.rest).iter().any(|p| p.distance(start(&edge)) > 0.1) {
        return Err(SleeveError::DartInTheWay);
    }
    let path = chain(&[&edge, &down_to_notch(laid, corner, way)]);
    let mut drafts = at_notch(laid, From::Rest(long(&body.rest) - hem), path)?;
    // Here the piece with the side is the panel, and the sleeve goes with the front or back.
    for (draft, role) in drafts.iter_mut().zip([laid.which.of(Role::FrontPanel, Role::BackPanel), laid.which.body()]) {
        draft.role = role;
        let joint = laid.which.of(Joint::FrontPanel, Joint::BackPanel);
        draft.seams.iter_mut().filter(|(j, _)| *j == laid.which.armhole()).for_each(|(j, _)| *j = joint);
    }
    Ok(drafts)
}

/// Across the arm below the shoulder to a corner beside the armhole, then down to the notch.
fn cross_seam(laid: &Laid, m: &Measures) -> Result<Vec<Draft>, SleeveError> {
    let body = &laid.body;
    let from = laid.shoulder() + m.get(Key::From);
    let begins = on_upper(laid, from).ok_or(SleeveError::NoRoom)?;
    let (corner, way) = beside_armhole(body, long(&body.upper) - m.get(Key::Above), m.get(Key::Inset)).ok_or(SleeveError::NoRoom)?;
    let across = CubicBez::new(begins, begins, corner, corner);
    let bow = bowed(&across, 0.5, begins.midpoint(corner) + right(corner - begins) * m.get(Key::Bow));
    let edge = Line { nodes: vec![Node::new(bow.p0, bow.p0, bow.p1), Node::new(bow.p3, bow.p2, bow.p3)], closed: false };
    at_notch(laid, From::Upper(from), chain(&[&edge, &down_to_notch(laid, corner, way)]))
}

/// A yoke from the centre to the upper arm. Below it, piece and sleeve have a seam as of a raglan sleeve
/// that ends at the yoke.
fn yokes(laid: &Laid, m: &Measures) -> Result<Vec<Draft>, SleeveError> {
    let (body, arm, which) = (&laid.body, &laid.arm, laid.which);
    let down = body.neckline + which.of(m.get(Key::Yoke), m.get(Key::YokeBack));
    let across = laid.shoulder() + m.get(Key::From);
    let centre = on_rest(body, down).ok_or(SleeveError::NoRoom)?;
    let upper = beyond(laid, across).ok_or(SleeveError::NoRoom)?;
    let ends = start(&upper);
    let edge = match m.kind {
        Kind::PointedYoke => straight(centre, ends),
        _ => curve(centre, body.out, ends, -right(leaves(&upper))),
    };
    let neck = on_rest(body, BELOW_YOKE.0.min(0.5 * body.neckline)).ok_or(SleeveError::NoRoom)?;
    let seam = bow_to(neck, body.notch(), arrives(&body.upper), -BELOW_YOKE.1);
    let meets = crossings(&seam, &edge).into_iter().next().ok_or(SleeveError::NoRoom)?;
    let [_, seam] = cut(&seam, far_along(&seam, meets)).ok_or(SleeveError::NoRoom)?;
    let [inner, outer] = cut(&edge, far_along(&edge, meets)).ok_or(SleeveError::NoRoom)?;
    let whole = long(&body.rest);
    let below = part(&body.rest, 0.0, whole - down).ok_or(SleeveError::NoRoom)?;
    let above = neck_part(body, down).ok_or(SleeveError::NoRoom)?;
    let over = part(&laid.upper, 0.0, across).ok_or(SleeveError::NoRoom)?;
    let (yoke_b, yoke_s) = which.of((Joint::FrontYoke, Joint::FrontYokeSleeve), (Joint::BackYoke, Joint::BackYokeSleeve));
    let back = backwards(&seam);
    let mut drafts = vec![
        Draft::new(
            which.body(),
            close(&[&inner, &seam, &body.low, &body.side, &below]),
            vec![body.notch()],
            vec![(yoke_b, inner.clone()), (which.armhole(), chain(&[&seam, &body.low])), (Joint::Side, body.side.clone())],
        ),
        Draft::new(
            which.of(Role::FrontYoke, Role::BackYoke),
            close(&[&above, &over, &backwards(&edge)]),
            vec![meets, body.tip()],
            vec![(yoke_b, inner), (yoke_s, outer.clone()), (Joint::Shoulder, over)],
        ),
        Draft::new(
            which.sleeve(),
            close(&[&upper, &arm.hem, &arm.under, &arm.low, &back, &outer]),
            vec![body.notch()],
            vec![
                (yoke_s, outer),
                (which.armhole(), backwards(&chain(&[&arm.low, &back]))),
                (Joint::UpperArm, upper),
                (Joint::UnderArm, arm.under.clone()),
            ],
        ),
    ];
    carry(laid, &mut drafts);
    gathers(laid, &mut drafts, [yoke_b, yoke_s], m.get(Key::Gather))?;
    Ok(drafts)
}

/// Open piece and sleeve below the yoke, from the middle of its edge down to the hem.
fn gathers(laid: &Laid, drafts: &mut [Draft], joints: [Joint; 2], cm: f64) -> Result<(), SleeveError> {
    if cm <= 0.0 {
        return Ok(());
    }
    let [piece, _, sleeve] = drafts else { return Ok(()) };
    let middle = |l: &Line| at(l, 0.5 * long(l)).ok_or(SleeveError::NoRoom);
    // The centre stays, and the upper arm.
    let top = middle(piece.seam(joints[0]).ok_or(SleeveError::NoRoom)?)?;
    let far = hit(&laid.body.rest, top + laid.body.down, laid.body.down).ok_or(SleeveError::NoRoom)?;
    let low = at(&laid.body.rest, far).ok_or(SleeveError::NoRoom)?;
    let centre = piece.seam(joints[0]).map_or(top, start);
    *piece = gathered(piece, joints[0], low, centre.lerp(low, 0.05), cm)?;
    let low = middle(&laid.arm.hem)?;
    *sleeve = gathered(sleeve, joints[1], low, start(&laid.arm.hem).lerp(low, 0.05).lerp(top, 0.01), cm)?;
    Ok(())
}
