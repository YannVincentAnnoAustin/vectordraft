//! Yokes over the shoulders: the piece and the sleeve below them, and yokes in one with the sleeve.

use kurbo::Point;

use super::kind::{Key, Kind, Measures};
use super::made::{Joint, Role};
use super::parts::{Draft, From, Laid, Seam, beside_armhole, beyond, carry, divided, neck_part, on_rest};
use super::run::{arrives, at, bow_to, chain, close, curve, cut, end, far_along, hit, leaves, long, part, right, start, straight};
use super::whole::{gathered, moved};
use super::{SleeveError, parts::Which};
use crate::points::ON_LINE;
use crate::shape::{Line, Piece, backwards};
use crate::split::crossings;
use crate::spread::{Opening, spread};

/// Where the seam below a yoke would begin at the neck, and how far it bows (cm).
const BELOW_YOKE: (f64, f64) = (3.0, 1.25);
/// How far down the centre a yoke of the back lies lower than at the armhole (cm).
const DROPS: f64 = 0.5;

/// The lower edge of a yoke from the centre to the upper arm, and the upper arm below it.
#[derive(Clone, Debug)]
pub(super) struct Edge {
    pub line: Line,
    pub upper: Line,
}

pub(super) fn edge(laid: &Laid, m: &Measures, round: bool) -> Option<Edge> {
    let (body, which) = (&laid.body, laid.which);
    let centre = on_rest(body, body.neckline + which.of(m.get(Key::Yoke), m.get(Key::YokeBack)))?;
    let upper = beyond(laid, laid.shoulder() + m.get(Key::From))?;
    let ends = start(&upper);
    let line = if round { curve(centre, body.out, ends, -right(leaves(&upper))) } else { straight(centre, ends) };
    Some(Edge { line, upper })
}

/// A yoke from the centre to the upper arm. Below it, piece and sleeve have a seam as of a raglan sleeve
/// that ends at the yoke.
pub(super) fn yokes(laid: &Laid, m: &Measures) -> Result<Vec<Draft>, SleeveError> {
    let body = &laid.body;
    let edge = edge(laid, m, m.kind != Kind::PointedYoke).ok_or(SleeveError::NoRoom)?;
    let neck = on_rest(body, BELOW_YOKE.0.min(0.5 * body.neckline)).ok_or(SleeveError::NoRoom)?;
    let seam = bow_to(neck, body.notch(), arrives(&body.upper), -BELOW_YOKE.1);
    let meets = crossings(&seam, &edge.line).into_iter().next().ok_or(SleeveError::NoRoom)?;
    let [_, seam] = cut(&seam, far_along(&seam, meets)).ok_or(SleeveError::NoRoom)?;
    below(laid, m, &edge, &seam, &body.low)
}

/// The yoke above `edge`, and piece and sleeve below it. `seam` divides those two from the yoke down to
/// where they part, and `low` is how the piece goes on from there.
pub(super) fn below(laid: &Laid, m: &Measures, edge: &Edge, seam: &Line, low: &Line) -> Result<Vec<Draft>, SleeveError> {
    let (body, arm, which) = (&laid.body, &laid.arm, laid.which);
    let down = body.neckline + which.of(m.get(Key::Yoke), m.get(Key::YokeBack));
    let across = laid.shoulder() + m.get(Key::From);
    let Edge { line: edge, upper } = edge;
    let [inner, outer] = cut(edge, far_along(edge, start(seam))).ok_or(SleeveError::NoRoom)?;
    let whole = long(&body.rest);
    let below = part(&body.rest, 0.0, whole - down).ok_or(SleeveError::NoRoom)?;
    let above = neck_part(body, down).ok_or(SleeveError::NoRoom)?;
    let over = part(&laid.upper, 0.0, across).ok_or(SleeveError::NoRoom)?;
    let (yoke_b, yoke_s) = which.of((Joint::FrontYoke, Joint::FrontYokeSleeve), (Joint::BackYoke, Joint::BackYokeSleeve));
    let back = backwards(seam);
    let mut drafts = vec![
        Draft::new(
            which.body(),
            close(&[&inner, seam, low, &body.side, &below]),
            vec![end(seam)],
            vec![(yoke_b, inner.clone()), (which.armhole(), chain(&[seam, low])), (Joint::Side, body.side.clone())],
        ),
        Draft::new(
            which.of(Role::FrontYoke, Role::BackYoke),
            close(&[&above, &over, &backwards(edge)]),
            vec![start(seam), body.tip()],
            vec![(yoke_b, inner), (yoke_s, outer.clone()), (Joint::Shoulder, over)],
        ),
        Draft::new(
            which.sleeve(),
            close(&[upper, &arm.hem, &arm.under, &arm.low, &back, &outer]),
            vec![end(seam)],
            vec![
                (yoke_s, outer),
                (which.armhole(), backwards(&chain(&[&arm.low, &back]))),
                (Joint::UpperArm, upper.clone()),
                (Joint::UnderArm, arm.under.clone()),
            ],
        ),
    ];
    carry(laid, &mut drafts);
    gathers(laid, &mut drafts, [yoke_b, yoke_s], m.get(Key::Gather))?;
    Ok(drafts)
}

/// The edge of a yoke that is in one with the sleeve, to its corner beside the armhole, and the way the armhole
/// runs there. In front it ends at the neckline; at the back at the centre, `centre` below the neckline or a
/// little lower than at the armhole.
pub(super) fn strip(laid: &Laid, m: &Measures, centre: Option<f64>) -> Option<(From, Line, kurbo::Vec2)> {
    let body = &laid.body;
    let (corner, way) = beside_armhole(body, m.get(Key::Yoke), m.get(Key::Inset))?;
    Some(match laid.which {
        Which::Front => {
            let s = m.get(Key::Yoke);
            let p = on_rest(body, s).filter(|_| s < body.neckline - 0.5)?;
            (From::Rest(s), straight(p, corner), way)
        }
        Which::Back => {
            let s = match centre {
                Some(down) => body.neckline + down,
                None => long(&body.rest) - hit(&body.rest, corner + body.down * DROPS, -body.out)?,
            };
            let p = on_rest(body, s).filter(|_| s > body.neckline)?;
            // First square to the centre, then up to the armhole.
            (From::Rest(s), curve(p, body.out, corner, (corner - p).normalize() * 2.0 - body.out), way)
        }
    })
}

/// The seam of such a sleeve told as the yoke's edge, which is `edge` long, and what follows; the sleeve is
/// opened from the yoke's corner down to the hem for a pleat.
pub(super) fn folded(laid: &Laid, drafts: [Draft; 2], edge: f64, m: &Measures) -> Result<Vec<Draft>, SleeveError> {
    let which = laid.which;
    let (armhole, yoke) = (which.armhole(), which.of(Joint::FrontYoke, Joint::BackYoke));
    let [mut piece, mut sleeve] = drafts;
    let mut corner = Point::ZERO;
    for draft in [&mut piece, &mut sleeve] {
        let [first, rest] = draft.seam(armhole).and_then(|l| cut(l, edge)).ok_or(SleeveError::NoRoom)?;
        corner = end(&first);
        draft.seams.retain(|(j, _)| *j != armhole);
        draft.seams.extend([(yoke, first), (armhole, rest)]);
    }
    let cm = m.get(Key::Folds);
    if cm <= 0.0 {
        return Ok(vec![piece, sleeve]);
    }
    let far = hit(&laid.arm.hem, corner, arrives(&laid.arm.upper)).ok_or(SleeveError::NoRoom)?;
    let low = at(&laid.arm.hem, far).ok_or(SleeveError::NoRoom)?;
    let hold = end(&laid.upper).lerp(low, 0.05).lerp(corner, 0.05);
    let opening = Opening { start: corner, end: low, at_start: cm, at_end: 0.0 };
    let whole = Piece { outline: sleeve.outline.clone(), inner: sleeve.inner.clone() };
    let made = spread(&whole, &[opening], Some(hold), true, ON_LINE).map_err(|_| SleeveError::NoRoom)?;
    let middle = |l: &Line| at(l, 0.5 * long(l)).unwrap_or(start(l));
    let seams: Vec<_> = sleeve.seams.iter().map(|(j, l)| (*j, l.turned(moved(&made, middle(l))))).collect();
    let other = seams.iter().find(|(j, _)| *j == armhole).map_or(corner, |(_, l)| start(l));
    let mut marks: Vec<Point> = sleeve.marks.iter().filter(|p| p.distance(corner) > 0.05).map(|p| moved(&made, *p) * *p).collect();
    marks.extend([corner, other]);
    let mut opened = Draft::new(sleeve.role, made.outline.clone(), marks, seams);
    opened.inner = made.inner.iter().map(|i| i.line.clone()).collect();
    opened.inner.extend([straight(corner, low), straight(other, low)]);
    Ok(vec![piece, opened])
}

/// The sleeve goes on above the notches as a yoke that lies loose on the piece, which keeps its shoulder and its
/// armhole. In front the yoke's edge runs down beside the centre to a corner and from there to the notch;
/// at the back it runs round to the centre.
pub(super) fn floating(laid: &Laid, m: &Measures) -> Result<Vec<Draft>, SleeveError> {
    let body = &laid.body;
    let (far, edge) = match laid.which {
        Which::Front => {
            let far = body.neckline - m.get(Key::Edge);
            let p = on_rest(body, far).filter(|_| far > 1.0).ok_or(SleeveError::NoRoom)?;
            let corner = p + body.down * m.get(Key::Yoke);
            (far, chain(&[&straight(p, corner), &straight(corner, body.notch())]))
        }
        Which::Back => {
            let far = body.neckline + m.get(Key::YokeBack);
            let p = on_rest(body, far).ok_or(SleeveError::NoRoom)?;
            (far, curve(p, body.out, body.notch(), (body.notch() - p).normalize() * 2.0 - body.out))
        }
    };
    let seam = Seam { from: From::Rest(far), path: edge, body: body.low.clone(), sleeve: laid.arm.low.clone() };
    let [_, mut sleeve] = divided(laid, &seam).ok_or(SleeveError::NoRoom)?;
    let armhole = laid.which.armhole();
    sleeve.seams.iter_mut().filter(|(j, _)| *j == armhole).for_each(|(_, l)| *l = backwards(&laid.arm.low));
    let mut piece = [Draft::new(
        laid.which.body(),
        close(&[&body.shoulder, &body.upper, &body.low, &body.side, &body.rest]),
        vec![body.notch()],
        vec![(armhole, body.low.clone()), (Joint::Side, body.side.clone()), (Joint::Shoulder, body.shoulder.clone())],
    )];
    super::parts::carried(&body.inner, &[], &mut piece);
    let [piece] = piece;
    // What is drawn on the piece stays there.
    sleeve.inner.clear();
    super::parts::carried(&[], &laid.arm.inner, std::slice::from_mut(&mut sleeve));
    Ok(vec![piece, sleeve])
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
