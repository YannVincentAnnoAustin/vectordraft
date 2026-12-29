//! Sleeves whose seam comes from the neck, the shoulder, the centre or the arm and runs into the armhole
//! at its notch. The sleeve is laid on there, so that below it both keep their own edge.

use kurbo::{CubicBez, Point, Vec2};

use super::SleeveError;
use super::kimono::narrow;
use super::kind::{Key, Kind, Measures};
use super::made::{Joint, Made, Note, Role};
use super::parts::{
    Draft, From, Laid, Seam, Which, beside_armhole, darts, divided, finished, laid, off, on_rest, on_upper,
    prepared_and_fitted,
};
use super::run::{arrives, bow_to, chain, curve, cut, end, long, quarter, right, start};
use super::side::{Body, Sleeve, swung};
use crate::shape::{Line, Node, bowed};
use crate::split::crossings;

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
            Kind::PointedYoke | Kind::RoundYoke => super::yokes::yokes(side, m)?,
            Kind::HalfRaglan => into_armhole(side, From::Upper(inside), None, m)?,
            Kind::YokeSleeve => yoke_sleeve(side, m)?,
            Kind::Princess => princess(side, m, &mut notes)?,
            Kind::CrossSeam => cross_seam(side, m)?,
            Kind::RaglanToCentre if side.which == Which::Back => to_centre(side, m, &mut notes)?,
            Kind::FloatingYoke => {
                notes.push(Note::Facings);
                super::yokes::floating(side, m)?
            }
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

/// The seam from the notch across to the centre, where it is square to it: the sleeve gets the neckline and
/// a piece of the centre.
fn to_centre(laid: &Laid, m: &Measures, notes: &mut Vec<Note>) -> Result<Vec<Draft>, SleeveError> {
    let body = &laid.body;
    let from = body.neckline + m.get(Key::Centre);
    let begins = on_rest(body, from).ok_or(SleeveError::NoRoom)?;
    notes.push(Note::AtCentre);
    at_notch(laid, From::Rest(from), quarter(begins, body.out, body.notch(), arrives(&body.upper)))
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
    let (from, edge, way) = super::yokes::strip(laid, m, None).ok_or(SleeveError::NoRoom)?;
    at_notch(laid, from, chain(&[&edge, &down_to_notch(laid, end(&edge), way)]))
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
