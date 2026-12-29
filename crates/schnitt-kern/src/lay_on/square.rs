//! Square seams of sleeves cut in one with the piece: down from the shoulder, well inside the armhole, to a
//! corner, and straight across from there to the gusset's corner or to the side.

use kurbo::Point;

use super::SleeveError;
use super::kind::{Key, Measures};
use super::made::Joint;
use super::parts::{Draft, From, Laid, Seam, Which, divided, on_upper};
use super::run::{chain, curve, cut, end, leaves, long, right, start, straight};
use super::side::Arm;
use crate::shape::backwards;

/// How far the second notch at the back is from the first (cm).
const SECOND: f64 = 1.0;

/// How far from the neck the seam begins.
pub(super) fn begins(laid: &Laid, m: &Measures) -> f64 {
    laid.shoulder() - m.get(Key::From)
}

/// The seam from the shoulder down to its corner, which lies in from `inner` as far as `m` says.
fn down(laid: &Laid, inner: Point, m: &Measures) -> Option<(From, crate::shape::Line)> {
    let far = begins(laid, m);
    let from = on_upper(laid, far).filter(|_| far > 0.5)?;
    let [_, goes] = cut(&laid.upper, far)?;
    let corner = inner - laid.body.out * laid.which.of(m.get(Key::Reach), m.get(Key::ReachBack));
    Some((From::Upper(far), curve(from, right(leaves(&goes)), corner, laid.body.down)))
}

/// One notch in front and two at the back tell the halves of the sleeve apart: at `at`, and beside it
/// towards the corner.
fn marked(drafts: &mut [Draft], which: Which, at: Point, corner: Point) {
    let second = at + (corner - at).normalize() * SECOND;
    for draft in drafts {
        draft.marks.push(at);
        if which == Which::Back && at.distance(corner) > 2.0 * SECOND {
            draft.marks.push(second);
        }
    }
}

/// Across the gusset's `corner`: from there to the armhole both pieces keep their own edge.
pub(super) fn to_gusset(laid: &Laid, corner: Point, m: &Measures) -> Result<Vec<Draft>, SleeveError> {
    let (from, path) = down(laid, corner, m).ok_or(SleeveError::NoRoom)?;
    let inner = end(&path);
    let under = straight(laid.arm.underarm(), corner);
    let across = inner.distance(corner) > 0.05;
    let sleeve = if across { chain(&[&under, &straight(corner, inner)]) } else { straight(laid.arm.underarm(), inner) };
    let seam = Seam { from, body: straight(inner, laid.body.underarm()), sleeve, path };
    let mut drafts = divided(laid, &seam).map(Vec::from).ok_or(SleeveError::NoRoom)?;
    if across {
        // The sleeve turns back at the gusset's corner: what follows is a seam of its own.
        let (armhole, side) = (laid.which.armhole(), laid.which.of(Joint::FrontCorner, Joint::BackCorner));
        let far = long(&seam.path) + inner.distance(corner);
        for draft in &mut drafts {
            let [first, rest] = draft.seam(armhole).and_then(|l| cut(l, far)).ok_or(SleeveError::NoRoom)?;
            draft.seams.retain(|(j, _)| *j != armhole);
            draft.seams.extend([(armhole, first), (side, rest)]);
        }
        marked(&mut drafts, laid.which, corner, inner);
    }
    Ok(drafts)
}

/// Across to the side, where the sleeve's straight seam under the arm ends: nothing overlaps.
pub(super) fn to_side(laid: &Laid, m: &Measures) -> Result<Vec<Draft>, SleeveError> {
    let deep = m.get(Key::Deepen);
    let [_, side] = cut(&laid.body.side, deep).filter(|[_, l]| long(l) > 1.0).ok_or(SleeveError::NoRoom)?;
    let corner = start(&side);
    let (from, path) = down(laid, corner, m).ok_or(SleeveError::NoRoom)?;
    let across = straight(end(&path), corner);
    let mut new = laid.clone();
    new.body.side = side;
    new.arm = Arm { under: straight(end(&laid.arm.hem), corner), ..laid.arm.clone() };
    let seam = Seam { from, sleeve: backwards(&across), body: across, path };
    let mut drafts = divided(&new, &seam).map(Vec::from).ok_or(SleeveError::NoRoom)?;
    let inner = end(&seam.path);
    marked(&mut drafts, laid.which, inner.midpoint(corner), inner);
    Ok(drafts)
}
