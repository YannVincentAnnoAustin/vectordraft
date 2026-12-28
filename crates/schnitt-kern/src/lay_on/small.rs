//! Short sleeves that are drawn from the sleeve alone: one of two parts that lie over each other like the
//! leaves of a tulip, and one with a cuff that is open in the middle.

use kurbo::{Affine, CubicBez, Point};

use super::kind::{Key, Kind, Measures};
use super::made::{Joint, Made, Role};
use super::parts::{Draft, carried};
use super::run::{close, cut, end, long, right, start, straight};
use super::side::{WholeSleeve, half_of, parts};
use super::{Ends, SleeveError, together};
use crate::shape::{Line, Node, Piece, backwards, bowed};

/// How far the cuff's upper edge hangs, as a part of its length.
const HANGS: f64 = 0.06;

/// The sleeve as its edge from the top by the back and the hem to the front, back on the right.
struct Edge {
    cap_b: Line,
    low_b: Line,
    under_b: Line,
    hem_b: Line,
    hem_f: Line,
    under_f: Line,
    low_f: Line,
    cap_f: Line,
    inner: Vec<Line>,
    back: Affine,
}

impl Edge {
    fn of(w: &WholeSleeve) -> Option<Self> {
        let ([nf, nb], [uf, ub], [hf, hb]) = (w.notches, w.underarms, w.hems);
        let (runs, by) = parts(&w.piece.outline, &[w.top, nb, ub, hb, hf, uf, nf])?;
        let [cap_b, low_b, under_b, hem, under_f, low_f, cap_f] = <[Line; 7]>::try_from(runs).ok()?;
        let half = w.middle.map_or_else(|| half_of(&hem), |p| super::run::far_along(&hem, by * p));
        let [hem_b, hem_f] = cut(&hem, half)?;
        let inner = w.piece.inner.iter().map(|l| l.turned(by)).collect();
        Some(Self { cap_b, low_b, under_b, hem_b, hem_f, under_f, low_f, cap_f, inner, back: by.inverse() })
    }

    fn top(&self) -> Point {
        start(&self.cap_b)
    }

    /// The middle of the hem, and the place `cm` above it.
    fn above(&self, cm: f64) -> (Point, Point) {
        let middle = end(&self.hem_b);
        (middle, middle + (self.top() - middle).normalize() * cm)
    }
}

/// The sleeve that `m` says, drawn from `sleeve` alone.
pub(super) fn small(sleeve: &WholeSleeve, m: &Measures) -> Result<Made, SleeveError> {
    let edge = Edge::of(sleeve).ok_or(SleeveError::SleeveMarks)?;
    let drafts = if m.kind == Kind::Cuff { cuff(&edge, m).ok_or(SleeveError::NoRoom)? } else { tulip(&edge, m)? };
    let drafts = drafts.into_iter().map(|d| Ok(d.checked()?.turned(edge.back))).collect::<Result<Vec<_>, SleeveError>>()?;
    Ok(Made::of(drafts, vec![]))
}

/// A curve from `a` to `b` through `middle`.
fn through(a: Point, middle: Point, b: Point) -> Line {
    let line = CubicBez::new(a, a, b, b);
    let t = ((middle - a).dot(b - a) / (b - a).hypot2()).clamp(0.2, 0.8);
    let c = bowed(&line, t, middle);
    Line { nodes: vec![Node::new(c.p0, c.p0, c.p1), Node::new(c.p3, c.p2, c.p3)], closed: false }
}

/// Each part begins in the cap above the notch of the other side and runs across the middle to its own
/// corner at the hem.
fn tulip(e: &Edge, m: &Measures) -> Result<Vec<Draft>, SleeveError> {
    let none = SleeveError::NoRoom;
    let above = m.get(Key::Above);
    let (_, crossing) = e.above(m.get(Key::Cross));
    let [_, over_f] = cut(&e.cap_f, above).ok_or(none)?;
    let [over_b, _] = cut(&e.cap_b, long(&e.cap_b) - above).ok_or(none)?;
    let (from_f, from_b) = (start(&over_f), end(&over_b));
    let to_back = through(end(&e.under_b), crossing, from_f);
    let to_front = through(from_b, crossing, start(&e.under_f));
    let back = close(&[&over_f, &e.cap_b, &e.low_b, &e.under_b, &to_back]);
    let front = close(&[&e.under_f, &e.low_f, &e.cap_f, &over_b, &to_front]);
    let notches = [end(&e.low_f), start(&e.low_b)];
    let part = |role, outline: Line, marks: Vec<Point>, seam: &Line| {
        let mut one = [Draft::new(role, outline, marks, vec![(Joint::UnderArm, seam.clone())])];
        carried(&e.inner, &[], &mut one);
        let [one] = one;
        one.checked()
    };
    // Where the other part begins is marked, too.
    let front = part(Role::FrontSleeve, front, vec![notches[0], from_f, e.top()], &backwards(&e.under_f))?;
    let back = part(Role::BackSleeve, back, vec![notches[1], from_b, e.top()], &e.under_b)?;
    if m.get(Key::Join) < 0.5 {
        return Ok(vec![front, back]);
    }
    let piece = |d: &Draft| Piece { outline: d.outline.clone(), inner: d.inner.clone() };
    let on = Ends { start: end(&e.under_f), end: start(&e.under_f) };
    let seam = Ends { start: start(&e.under_b), end: end(&e.under_b) };
    let (one, laid) = together(&piece(&front), on, &piece(&back), seam)?;
    let marks = front.marks.iter().copied().chain(back.marks.iter().map(|p| laid.by * *p)).collect();
    let mut draft = Draft::new(Role::Sleeve, one.outline, marks, vec![]);
    draft.inner = one.inner;
    Ok(vec![draft])
}

/// The cuff's two halves are copied off the lower end of the sleeve, which stays as it is. They meet at the
/// middle of the hem and lie over each other above it.
fn cuff(e: &Edge, m: &Measures) -> Option<Vec<Draft>> {
    let (middle, top) = e.above(m.get(Key::Middle));
    let ends = m.get(Key::Ends);
    let [end_f, _] = cut(&e.under_f, ends)?;
    let [_, end_b] = cut(&e.under_b, long(&e.under_b) - ends)?;
    // Along the hem to the back.
    let across = right(top - middle);
    let edge = |a: Point, b: Point| {
        let hangs = (middle - top).normalize() * (HANGS * a.distance(b));
        through(a, a.midpoint(b) + hangs, b)
    };
    let (lap_f, lap_b) = (top + across * m.get(Key::Lap), top - across * m.get(Key::Lap));
    let front = close(&[&e.hem_f, &end_f, &edge(end(&end_f), lap_f), &straight(lap_f, middle)]);
    let back = close(&[&end_b, &e.hem_b, &straight(middle, lap_b), &edge(lap_b, start(&end_b))]);
    let whole = close(&[&e.cap_b, &e.low_b, &e.under_b, &e.hem_b, &e.hem_f, &e.under_f, &e.low_f, &e.cap_f]);
    let seams = |under: &Line, hem: &Line, joint| vec![(Joint::UnderArm, under.clone()), (joint, hem.clone())];
    let mut own = seams(&e.under_f, &e.hem_f, Joint::FrontCuff);
    own.extend(seams(&e.under_b, &e.hem_b, Joint::BackCuff));
    let mut sleeve = Draft::new(Role::Sleeve, whole, vec![e.top(), end(&e.low_f), start(&e.low_b), middle], own);
    sleeve.inner.clone_from(&e.inner);
    Some(vec![
        sleeve,
        Draft::new(Role::FrontCuff, front, vec![], seams(&end_f, &e.hem_f, Joint::FrontCuff)),
        Draft::new(Role::BackCuff, back, vec![], seams(&end_b, &e.hem_b, Joint::BackCuff)),
    ])
}
