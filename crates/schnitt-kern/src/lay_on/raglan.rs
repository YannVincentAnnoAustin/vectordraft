//! Sleeves whose seam comes from the neck, the shoulder, the centre or the arm and runs into the armhole
//! at its notch. The sleeve is laid on there, so that below it both keep their own edge.

use kurbo::{CubicBez, Point, Vec2};

use super::SleeveError;
use super::joined::joined;
use super::kimono::{narrow, waist_of};
use super::kind::{Key, Kind, Measures};
use super::made::{Joint, Made, Note, Role};
use super::pleated::pleated;
use super::parts::{
    Draft, From, Laid, Seam, Which, beside_armhole, carry, darts, divided, finished, laid, neck_part, off, on_rest, on_upper,
    prepared_and_fitted,
};
use super::run::{arrives, bow_to, chain, close, curve, cut, end, long, quarter, right, solve, start, straight};
use super::side::{Body, Sleeve, Torso, swung};
use crate::shape::{Line, Node, backwards, bowed};
use crate::split::crossings;

pub(super) fn raglan(front: &Body, back: &Body, sleeve: &Sleeve, m: &Measures) -> Result<Made, SleeveError> {
    let mut notes = vec![];
    let (bodies, arms) = prepared_and_fitted([front, back], sleeve, m, &mut notes)?;
    if m.kind == Kind::YokeSleeve && m.get(Key::Line) > 0.5 {
        return Ok(Made::of(joined(&bodies, &arms, m, &mut notes)?, notes));
    }
    let sides = laid(bodies, arms, m.get(Key::Gap), |_, body, arm, gap| swung(arm, arm.notch(), body.notch(), body, gap))?;
    if m.kind == Kind::PleatRaglan {
        return Ok(Made::of(pleated(&sides, m, &mut notes)?, notes));
    }
    let inside = m.get(Key::Shoulder) * sides[0].shoulder();
    let dart = darts(&sides, |s| match m.kind {
        Kind::PointedYoke | Kind::RoundYoke | Kind::CrossSeam => s.shoulder() + m.get(Key::From),
        _ => inside,
    });
    // A pleat takes the dart up; a sleeve that is divided across has none.
    let dart = if m.get(Key::Pleat) > 0.0 || m.get(Key::Divide) > 0.0 { [0.0; 2] } else { dart };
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
            _ => raglan_seam(side, m)?,
        };
        pairs.push((side.body.clone(), drafts));
    }
    let pairs = <[_; 2]>::try_from(pairs).map_err(|_| SleeveError::NoRoom)?;
    Ok(Made::of(finished(pairs, m, dart)?, notes))
}

/// How far from the neck the seam of a raglan sleeve begins on the neckline, and where that is.
pub(super) fn beginning(laid: &Laid, m: &Measures) -> Option<(f64, Point)> {
    let far = m.get(Key::Neck) + laid.which.of(0.0, m.get(Key::BackMore));
    on_rest(&laid.body, far).filter(|_| far > 0.0 && far < laid.body.neckline - 0.5).map(|p| (far, p))
}

/// The seam of a raglan sleeve in one of its ways, and the sleeve divided across at the notch if `m` says so.
fn raglan_seam(laid: &Laid, m: &Measures) -> Result<Vec<Draft>, SleeveError> {
    let body = &laid.body;
    let line = m.get(Key::Line).round();
    let (far, path) = if line < 1.0 {
        let (far, begins) = beginning(laid, m).ok_or(SleeveError::NoRoom)?;
        (far, bow_to(begins, body.notch(), arrives(&body.upper), -m.get(Key::Bow)))
    } else {
        let far = body.neckline * laid.which.of(m.get(Key::PartFront), m.get(Key::PartBack));
        let begins = on_rest(body, far).filter(|_| far < body.neckline - 0.5).ok_or(SleeveError::NoRoom)?;
        let bowed = line > 1.5 && laid.which == Which::Front;
        let path = if bowed { Some(bow_to(begins, body.notch(), arrives(&body.upper), -m.get(Key::Bow))) } else { straight_then_round(laid, begins) };
        (far, path.ok_or(SleeveError::NoRoom)?)
    };
    let from = From::Rest(far);
    let drafts = at_notch(laid, from, path.clone())?;
    if m.get(Key::Divide) > 0.0 { across(laid, drafts, far, &path, m.get(Key::Divide)).ok_or(SleeveError::NoRoom) } else { Ok(drafts) }
}

/// Straight towards the middle of the armhole above the notch, and round from a little before it into the notch.
fn straight_then_round(laid: &Laid, begins: Point) -> Option<Line> {
    let (more, before) = laid.which.of((1.0, 4.5), (0.0, 5.5));
    let body = &laid.body;
    let middle = super::run::at(&body.upper, 0.5 * long(&body.upper) + more)?;
    let way = middle - begins;
    let turns = begins + way * ((way.hypot() - before) / way.hypot()).max(0.2);
    Some(chain(&[&straight(begins, turns), &curve(turns, way, body.notch(), arrives(&body.upper))]))
}

/// The sleeve divided from the notch to the upper arm, `down` below the end of the shoulder: above that it is a
/// yoke, below a sleeve that is set in. `path` is the seam, which begins `far` from the neck.
fn across(laid: &Laid, drafts: Vec<Draft>, far: f64, path: &Line, down: f64) -> Option<Vec<Draft>> {
    let (body, arm, which) = (&laid.body, &laid.arm, laid.which);
    let [over, upper] = cut(&laid.upper, laid.shoulder() + down)?;
    if long(&upper) < 2.0 {
        return None;
    }
    let edge = straight(body.notch(), start(&upper));
    let mut piece = drafts.into_iter().next()?;
    let (armhole, low) = (which.armhole(), which.of(Joint::FrontLow, Joint::BackLow));
    let joint = which.of(Joint::FrontYokeSleeve, Joint::BackYokeSleeve);
    piece.seams.retain(|(j, _)| *j != armhole);
    piece.seams.extend([(armhole, path.clone()), (low, body.low.clone())]);
    let top = Draft::new(
        which.of(Role::FrontYoke, Role::BackYoke),
        close(&[&neck_part(body, far)?, &over, &backwards(&edge), &backwards(path)]),
        vec![body.notch(), body.tip()],
        vec![(armhole, path.clone()), (joint, edge.clone()), (Joint::Shoulder, over)],
    );
    let sleeve = Draft::new(
        which.sleeve(),
        close(&[&upper, &arm.hem, &arm.under, &arm.low, &edge]),
        vec![body.notch()],
        vec![(low, backwards(&arm.low)), (joint, edge), (Joint::UpperArm, upper), (Joint::UnderArm, arm.under.clone())],
    );
    piece.inner.clear();
    let mut all = vec![piece, top, sleeve];
    carry(laid, &mut all);
    Some(all)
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
    let round = curve(bust, -body.down, corner, body.out - body.down * 0.5);
    let up = curve(end(&strip), -body.down, bust, -body.down);
    let (up, other) = taken_in(body, up, m.get(Key::Waist)).ok_or(SleeveError::NoRoom)?;
    let edge = chain(&[&up, &round]);
    let room = off(&edge, laid.arm.underarm()).min(off(&laid.arm.under, bust));
    narrow(room, notes);
    // The seam meets the edge of the piece only where it begins.
    let meets = |l: &Line| crossings(l, &body.rest).iter().any(|p| p.distance(start(l)) > 0.1);
    if meets(&edge) || other.as_ref().is_some_and(meets) {
        return Err(SleeveError::DartInTheWay);
    }
    let seam = |up: &Line| at_notch(laid, From::Rest(long(&body.rest) - hem), chain(&[up, &round, &down_to_notch(laid, corner, way)]));
    let mut drafts = seam(&up)?;
    if let Some(other) = other {
        // The panel has its own edge at the waist, the piece with the sleeve another.
        drafts.truncate(1);
        drafts.extend(seam(&other)?.into_iter().nth(1));
    }
    // Here the piece with the side is the panel, and the sleeve goes with the front or back.
    for (draft, role) in drafts.iter_mut().zip([laid.which.of(Role::FrontPanel, Role::BackPanel), laid.which.body()]) {
        draft.role = role;
        let joint = laid.which.of(Joint::FrontPanel, Joint::BackPanel);
        draft.seams.iter_mut().filter(|(j, _)| *j == laid.which.armhole()).for_each(|(j, _)| *j = joint);
    }
    Ok(drafts)
}

/// The panel's edge `up` from the hem to the bust with half of `cm` taken in at the waist, and the edge of the
/// other piece, which takes in the rest and is as long.
fn taken_in(body: &Torso, up: Line, cm: f64) -> Option<(Line, Option<Line>)> {
    if cm <= 0.0 {
        return Some((up, None));
    }
    let whole = long(&up);
    let waist = super::run::at(&up, (whole - waist_of(body)).max(0.2 * whole))?;
    let through = |by: f64| {
        let p = waist + body.out * by;
        chain(&[&curve(start(&up), -body.down, p, -body.down), &curve(p, -body.down, end(&up), -body.down)])
    };
    let own = through(0.5 * cm);
    let by = solve(|x| Some(long(&through(-x)) - long(&own)), 0.5 * cm, 0.1, [0.0, cm + 4.0])?;
    Some((own, Some(through(-by))))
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
