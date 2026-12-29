//! Kimono sleeves: piece and sleeve in one. The two are laid together at a corner inside the armhole. What
//! overlaps below it is cut off both and becomes a gusset, or a seam to the corner divides them.

use kurbo::{CubicBez, Point};

use super::gusset::{Edges, kite, panel, underside};
use super::kind::{Key, Kind, Measures};
use super::made::{Joint, Made, Note};
use super::parts::{ALLOWANCES, Draft, From, Laid, Seam, Which, carry, darts, divided, finished, laid, off, on_upper, prepared, prepared_and_fitted};
use super::run::{arrives, at, bow_to, chain, close, cut, end, hit, long, right, start, straight};
use super::side::{Arm, Body, Sleeve, Torso, swung};
use super::{SleeveError, square};
use crate::shape::{Line, Node, bowed};

/// On how much of the sleeve's seam the gusset's lean is measured (cm).
pub(super) const LEANS_ON: f64 = 20.0;
/// The gusset is at least this wide on either side (cm).
const NARROWEST: f64 = 1.5;

pub(super) fn kimono(front: &Body, back: &Body, sleeve: &Sleeve, m: &Measures) -> Result<Made, SleeveError> {
    let mut notes = vec![];
    let pieces = [front, back];
    let deeper = m.get(Key::Deepen) > 0.0;
    let (bodies, arms) = if deeper { prepared_and_fitted(pieces, sleeve, m, &mut notes)? } else { prepared(pieces, sleeve, m, &mut notes)? };
    let sides = laid(bodies, arms, m.get(Key::Gap), |which, body, arm, gap| {
        let (corner, width) = corner(body, which, m).ok_or(SleeveError::NoRoom)?;
        swung(arm, corner_on(arm, which, width, m).ok_or(SleeveError::NoRoom)?, corner, body, gap)
    })?;
    let along = m.get(Key::Along);
    let dart = darts(&sides, |s| if m.kind == Kind::SquareKimono { square::begins(s, m) } else { along });
    let mut edges = vec![];
    let mut pairs = vec![];
    for side in &sides {
        let (corner, width) = corner(&side.body, side.which, m).ok_or(SleeveError::NoRoom)?;
        let drafts = if m.kind == Kind::SeamToCorner {
            seam_to_corner(side, corner, m)?
        } else if m.kind == Kind::SquareKimono {
            square::to_gusset(side, corner, m)?
        } else {
            let (draft, edge) = with_gusset(side, corner, width, m, &mut notes)?;
            edges.push(edge);
            vec![draft]
        };
        pairs.push((side.body.clone(), drafts));
    }
    let pairs = <[_; 2]>::try_from(pairs).map_err(|_| SleeveError::NoRoom)?;
    let mut drafts = finished(pairs, m, dart)?;
    if let Ok(edges) = <[Edges; 2]>::try_from(edges) {
        let gusset = match m.kind {
            Kind::Kite => kite(&edges),
            Kind::Underarm => underside(&edges, m.get(Key::Lean) / LEANS_ON),
            _ => panel(&edges),
        };
        drafts.push(gusset.ok_or(SleeveError::NoRoom)?.checked()?.turned(sides[0].body.back));
    }
    Ok(Made::of(drafts, notes))
}

/// The gusset's corner on the piece: as high as the underarm, straight below the notch, at the back a
/// little outside of it. Also how far it is from the side.
pub(super) fn corner(body: &Torso, which: Which, m: &Measures) -> Option<(Point, f64)> {
    let width = (body.underarm() - body.notch()).dot(body.out) - which.of(0.0, m.get(Key::Corner));
    (width >= NARROWEST).then(|| (body.underarm() - body.out * width, width))
}

/// The same corner on the sleeve: as far from its underarm, square to the middle of the gusset, which
/// leans to the front against the sleeve's seam.
pub(super) fn corner_on(arm: &Arm, which: Which, width: f64, m: &Measures) -> Option<Point> {
    let whole = long(&arm.under);
    let down = (at(&arm.under, (whole - LEANS_ON).max(0.0))? - arm.underarm()).normalize();
    let lean = (m.get(Key::Lean) / LEANS_ON).atan() * which.of(1.0, -1.0);
    // Into the sleeve; the front leans towards it, so the angle there is less than a right one.
    let inward = right(-down);
    Some(arm.underarm() + (inward * lean.cos() + down * lean.sin()) * width)
}

/// A seam from the shoulder to the corner; below it both pieces keep what the gusset would replace.
fn seam_to_corner(laid: &Laid, corner: Point, m: &Measures) -> Result<Vec<Draft>, SleeveError> {
    let from = m.get(Key::Along);
    let begins = on_upper(laid, from).filter(|_| from < laid.shoulder()).ok_or(SleeveError::NoRoom)?;
    let path = bow_to(begins, corner, corner - begins, -m.get(Key::Bow));
    let path = if m.get(Key::Bow) > 0.0 { path } else { straight(begins, corner) };
    let seam = Seam { from: From::Upper(from), path, body: straight(corner, laid.body.underarm()), sleeve: straight(laid.arm.underarm(), corner) };
    divided(laid, &seam).map(Vec::from).ok_or(SleeveError::NoRoom)
}

/// The piece with its sleeve and without what goes into the gusset, and the gusset's edges on its side.
pub(super) fn with_gusset(laid: &Laid, corner: Point, width: f64, m: &Measures, notes: &mut Vec<Note>) -> Result<(Draft, Edges), SleeveError> {
    let (body, arm, which) = (&laid.body, &laid.arm, laid.which);
    let mut edges = Edges { width, corner, ..Edges::default() };
    // Up the sleeve from its hem to the corner, and from there down the piece to its hem.
    let (hem, under, up) = match m.kind {
        Kind::Underarm => {
            let width = width - m.get(Key::Narrow);
            let elbow = at(&arm.under, 0.5 * long(&arm.under)).ok_or(SleeveError::NoRoom)?;
            let [below, _] = cut(&arm.under, 0.5 * long(&arm.under)).ok_or(SleeveError::NoRoom)?;
            let elbow = elbow + right(arrives(&below)) * width;
            let [hem, _] = cut(&arm.hem, long(&arm.hem) - width).filter(|_| width > 0.5).ok_or(SleeveError::NoRoom)?;
            edges.below = [width, width];
            let up = Line::polyline([end(&hem), elbow, corner]);
            (hem, None, up)
        }
        _ => {
            let [under, _] = cut(&arm.under, long(&arm.under) - m.get(Key::Under)).ok_or(SleeveError::NoRoom)?;
            let up = straight(end(&under), corner);
            (arm.hem.clone(), Some(under), up)
        }
    };
    let (down, side, rest) = if m.kind == Kind::SidePanel {
        let far = hit(&body.rest, corner, body.down * waist_of(body) - body.out * m.get(Key::Wider)).ok_or(SleeveError::NoRoom)?;
        let [strip, rest] = cut(&body.rest, far).ok_or(SleeveError::NoRoom)?;
        edges.below = [long(&strip); 2];
        let down = shaped(body, corner, end(&strip));
        narrow(off(&down, start(&up)), notes);
        (down, None, rest)
    } else {
        let [_, side] = cut(&body.side, m.get(Key::Side)).ok_or(SleeveError::NoRoom)?;
        let down = straight(corner, start(&side));
        // The gusset's end needs room beside the sleeve.
        let room = off(&up, end(&down)).min(under.as_ref().map_or(f64::INFINITY, |u| off(u, end(&down))));
        narrow(room, notes);
        (down, Some(side), body.rest.clone())
    };
    let mut around = vec![&laid.upper, &hem];
    around.extend(&under);
    around.extend([&up, &down]);
    around.extend(&side);
    around.push(&rest);
    let outline = close(&around);
    let mut seams = vec![
        (Joint::UpperArm, laid.upper.clone()),
        (which.of(Joint::FrontGussetSleeve, Joint::BackGussetSleeve), up.clone()),
        (which.of(Joint::FrontGusset, Joint::BackGusset), down.clone()),
    ];
    seams.extend(under.clone().map(|l| (Joint::UnderArm, l)));
    seams.extend(side.clone().map(|l| (Joint::Side, l)));
    let mut marks = vec![body.tip()];
    if which == Which::Back {
        // Tells the gusset's back from its front.
        marks.extend(at(&down, 0.5 * long(&down)));
    }
    (edges.up, edges.down) = (up, down);
    let mut drafts = [Draft::new(which.body(), outline, marks, seams)];
    carry(laid, &mut drafts);
    let [draft] = drafts;
    Ok((draft, edges))
}

/// How far below the underarm the waist is: where the side lies farthest in.
pub(super) fn waist_of(body: &Torso) -> f64 {
    let whole = long(&body.side);
    let places = (4..37).filter_map(|k| at(&body.side, f64::from(k) / 40.0 * whole));
    let deepest = places.min_by(|a, b| a.to_vec2().dot(body.out).total_cmp(&b.to_vec2().dot(body.out)));
    deepest.map_or(0.4 * whole, |p| (p - body.underarm()).dot(body.down)).max(1.0)
}

/// Say so when there is no room for two seam allowances.
pub(super) fn narrow(room: f64, notes: &mut Vec<Note>) {
    if room < ALLOWANCES {
        notes.push(Note::Narrow(room));
    }
}

/// The seam of the side panel from the corner to the hem. What the side is taken in at the waist goes
/// into it: half here, half on the panel, which has a straight middle.
fn shaped(body: &Torso, corner: Point, hem: Point) -> Line {
    let (a, b) = (start(&body.side), end(&body.side));
    let along = (b - a).normalize();
    let within = |p: Point| ((p - a).cross(along) * right(along).cross(along).signum(), (p - a).dot(along) / a.distance(b));
    let places = (1..40).filter_map(|k| at(&body.side, f64::from(k) / 40.0 * long(&body.side))).map(within);
    let (taken, t) = places.max_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((0.0, 0.5));
    let line = CubicBez::new(corner, corner, hem, hem);
    if taken < 0.05 {
        return straight(corner, hem);
    }
    let t = t.clamp(0.2, 0.8);
    let bow = bowed(&line, t, corner.lerp(hem, t) + right(hem - corner) * (0.5 * taken));
    chain(&[&Line { nodes: vec![Node::new(bow.p0, bow.p0, bow.p1), Node::new(bow.p3, bow.p2, bow.p3)], closed: false }])
}
