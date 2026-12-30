//! The short raglan sleeve with a deep pleat over the shoulder: both halves in one, without a seam along the
//! upper arm. The pleat is a cone: two folds run from its tip to the neck and to the raglan seam.

use kurbo::{Affine, Point, Vec2};

use super::kind::{Key, Measures};
use super::made::{Joint, Note, Role};
use super::parts::{Draft, From, Laid, Seam, divided};
use super::raglan::beginning;
use super::run::{arrives, at, bow_to, chain, close, cut, end, hit, long, right, start, straight};
use super::side::Torso;
use super::{SleeveError, circles};
use crate::shape::{Line, Node, backwards};

/// Half the sleeve, which ends at the notch.
struct Short {
    piece: Draft,
    /// From the notch up the raglan seam to the neckline, and along that to the neck.
    seam: Line,
    neckline: Line,
    upper: Line,
}

/// Front, back and sleeve.
pub(super) fn pleated([front, back]: &[Laid; 2], m: &Measures, notes: &mut Vec<Note>) -> Result<Vec<Draft>, SleeveError> {
    let (f, b) = (short(front, m)?, short(back, m)?);
    let sleeve = sleeve(front, &f, &b, m).ok_or(SleeveError::NoRoom)?.checked()?;
    notes.push(Note::Armhole);
    Ok(vec![f.piece.checked()?.turned(front.body.back), b.piece.checked()?.turned(back.body.back), sleeve.turned(front.body.back)])
}

fn short(laid: &Laid, m: &Measures) -> Result<Short, SleeveError> {
    let body: &Torso = &laid.body;
    let (far, begins) = beginning(laid, m).ok_or(SleeveError::NoRoom)?;
    let path = bow_to(begins, body.notch(), arrives(&body.upper), -m.get(Key::Bow));
    let [_, neckline] = cut(&body.rest, long(&body.rest) - far).ok_or(SleeveError::NoRoom)?;
    let seam = Seam { from: From::Rest(far), path: path.clone(), body: body.low.clone(), sleeve: laid.arm.low.clone() };
    let [mut piece, _] = divided(laid, &seam).ok_or(SleeveError::NoRoom)?;
    let armhole = laid.which.armhole();
    piece.seams.iter_mut().filter(|(j, _)| *j == armhole).for_each(|(_, l)| *l = path.clone());
    let [upper, _] = cut(&laid.upper, m.get(Key::Length)).ok_or(SleeveError::NoRoom)?;
    Ok(Short { piece, seam: backwards(&path), neckline, upper })
}

fn sleeve(front: &Laid, f: &Short, b: &Short, m: &Measures) -> Option<Draft> {
    let (neck, hem, notch) = (front.body.neck(), end(&f.upper), start(&f.seam));
    // The hem goes on beyond the upper arm; the pleat's tip lies square above the middle of that.
    let out = (hem - notch).normalize();
    let up = -right(out);
    let tip = hem + out * (0.5 * m.get(Key::Extend)) + up * m.get(Key::Tip);
    let ends = hem + out * m.get(Key::Extend);
    // Below the line from the tip to the notch the sleeve is opened there.
    let angle = 2.0 * (m.get(Key::Open) / (2.0 * tip.distance(notch))).clamp(-0.5, 0.5).asin();
    let lower = [angle, -angle]
        .map(|a| Affine::rotate_about(a, notch))
        .into_iter()
        .max_by(|p, q| (*p * ends).distance(neck).total_cmp(&(*q * ends).distance(neck)))?;
    let ends = lower * ends;
    // The folds: from the tip to the neck, and on in the line from the hem up to the raglan seam as it lies
    // folded over the first one.
    let first = Affine::reflect(tip, neck - tip);
    let (neckline, seam) = (backwards(&f.neckline).turned(first), backwards(&f.seam).turned(first));
    let far = hit(&seam, tip, up).filter(|s| *s > 0.2 && *s < long(&seam) - 0.5).or_else(|| nearest(&seam, tip, up))?;
    let [under, _] = cut(&seam, far)?;
    let turns = end(&under);
    let second = Affine::reflect(tip, turns - tip);
    let again = chain(&[&backwards(&under).turned(second), &backwards(&neckline).turned(second)]);
    let top = end(&again);

    // The back meets the neck and the hem at the upper arm; it opens above the hem for that.
    let (neck_b, hem_b, notch_b) = (start(&b.upper), end(&b.upper), start(&b.seam));
    let cut_b = at(&b.upper, long(&b.upper) - m.get(Key::OpenAbove))?;
    if cut_b.distance(notch_b) < 1.0 {
        return None;
    }
    let corner = circles(top, neck_b.distance(notch_b), ends, hem_b.distance(notch_b))?;
    let corner = corner.into_iter().max_by(|p, q| p.distance(notch).total_cmp(&q.distance(notch)))?;
    // Turned over, for the back is drawn like the front.
    let by = onto([neck_b, notch_b], [top, corner]);
    let around = chain(&[&backwards(&b.neckline), &backwards(&b.seam)]).turned(by);
    let hem = smooth(corner, ends, notch);
    let seam_b = backwards(&b.seam).turned(by);
    let outline = close(&[&f.seam, &f.neckline, &neckline, &under, &again, &around, &hem]);
    // Where the pleat lies on the raglan seam in the end.
    let lies = at(&f.seam, long(&f.seam) - far)?;
    let marks = vec![lies, turns, neck, top, end(&f.seam)];
    let mut draft = Draft::new(Role::Sleeve, outline, marks, vec![(Joint::FrontArmhole, backwards(&f.seam)), (Joint::BackArmhole, seam_b)]);
    draft.folds = vec![straight(neck, tip), straight(tip, turns)];
    draft.way = Some(-up);
    Some(draft)
}

/// How far along `seam` the fold from `tip` ends when the line on from the hem passes the neck: as near to that
/// line as it can.
fn nearest(seam: &Line, tip: Point, up: Vec2) -> Option<f64> {
    const LEAST: f64 = 3.0;
    let half = 0.5 * long(seam);
    let off = |s: f64| at(seam, s).map(|p| (p - tip).normalize().dot(up));
    let steps = (0..=20).map(|k| LEAST + (half - LEAST) * f64::from(k) / 20.0);
    steps.filter_map(|s| Some((s, off(s)?))).filter(|(_, c)| *c > 0.5).max_by(|a, b| a.1.total_cmp(&b.1)).map(|(s, _)| s)
}

/// The motion that turns a piece over and brings two of its places onto two others.
pub(super) fn onto([a, b]: [Point; 2], [p, q]: [Point; 2]) -> Affine {
    let over = Affine::reflect(a, b - a);
    let (v, w) = (b - a, q - p);
    Affine::translate(p - a) * Affine::rotate_about(v.cross(w).atan2(v.dot(w)), a) * over
}

/// The hem from the notch at the back over the upper arm to the one in front as one curve.
fn smooth(from: Point, over: Point, to: Point) -> Line {
    let way = (to - from).normalize();
    // Each half bends only one way: its handles meet on the line through the middle.
    let half = |a: Point, b: Point, first: bool| {
        let far = way * (0.5 * a.distance(b));
        let (p1, p2) = if first { (a.lerp(b - far, 0.6), b - far * 0.6) } else { (a + far * 0.6, b.lerp(a + far, 0.6)) };
        Line { nodes: vec![Node::new(a, a, p1), Node::new(b, p2, b)], closed: false }
    };
    chain(&[&half(from, over, true), &half(over, to, false)])
}
