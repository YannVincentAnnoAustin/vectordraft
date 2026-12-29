//! Bat sleeves that are drawn on at the back, without a sleeve to lay on. The front is the same but for
//! its neck.

use kurbo::{Affine, Point, Vec2};

use super::SleeveError;
use super::bat::under;
use super::bust::bust;
use super::kind::{Key, Kind, Measures};
use super::made::{Joint, Made, Note, Role};
use super::parts::{Draft, carried};
use super::run::{arrives, at, chain, close, curve, cut, end, hit, long, right, solve, start, straight};
use super::side::{Body, Torso};
use crate::shape::{Line, backwards};

/// What the note calls the length that the front gets at the centre.
const LONGER: &str = "Centre of the front, longer than the back by";

pub(super) fn drawn(front: &Body, back: &Body, m: &Measures) -> Result<Made, SleeveError> {
    let mut notes = vec![];
    let body = Torso::of(back, m, &mut notes)?;
    if m.kind == Kind::FoldBat {
        notes.push(Note::WaistSeam);
        let draft = folded(&body, m).ok_or(SleeveError::NoRoom)?.checked()?;
        return Ok(Made::of(vec![draft.turned(body.back)], notes));
    }
    let body = if m.get(Key::Straight) > 0.5 { body.straightened() } else { body };
    let wide = m.get(Key::Deepen) * m.get(Key::Widen);
    let body = body.deepen(0.0, wide, m.get(Key::WidenHem)).ok_or(SleeveError::NoRoom)?;
    let new = at_shoulder(&body, m).ok_or(SleeveError::NoRoom)?;
    let rest = front_neck(&body, m).ok_or(SleeveError::NoRoom)?;
    // The front goes to where the front lies.
    let place = Torso::of(front, m, &mut vec![])?;
    let to_front = place.back * Affine::translate(place.neck() - body.neck());
    let fuller = if m.kind == Kind::BustBat { Some(bust(&body, &new, &rest, m).ok_or(SleeveError::NoRoom)?) } else { None };
    let one = |role: Role, rest: &Line, by: Affine| {
        let outline = close(&[&new.upper, &new.hem, &backwards(&new.under), &new.side, rest]);
        let upper = match &fuller {
            // The dart divides the shoulder of the front.
            Some(b) => {
                let [a, z] = cut(&new.upper, b.shoulder).ok_or(SleeveError::NoRoom)?;
                vec![(Joint::Shoulder, a), (Joint::UpperArm, z)]
            }
            None => vec![(Joint::UpperArm, new.upper.clone())],
        };
        let sides = [(Joint::UnderArm, new.under.clone()), (Joint::Side, new.side.clone())];
        let seams = upper.into_iter().chain(sides).collect();
        let mut drafts = [Draft::new(role, outline, vec![body.tip(), start(&new.under)], seams)];
        carried(&body.inner, &[], &mut drafts);
        let [draft] = drafts;
        Ok::<_, SleeveError>(draft.checked()?.turned(by))
    };
    if let Some(b) = &fuller {
        let cm = m.get(Key::Fuller);
        let front = super::bust::fuller(&body, &new, &rest, b, cm).ok_or(SleeveError::NoRoom)?.checked()?;
        notes.push(Note::Length(LONGER, cm));
        return Ok(Made::of(vec![front.turned(to_front), one(Role::Back, &body.rest, body.back)?], notes));
    }
    Ok(Made::of(vec![one(Role::Front, &rest, to_front)?, one(Role::Back, &body.rest, body.back)?], notes))
}

/// What the sleeve adds: its upper edge from the neck, its hem, the seam under the arm from the side to the
/// hem, and what is left of the side.
pub(super) struct Added {
    pub upper: Line,
    pub hem: Line,
    pub under: Line,
    pub side: Line,
    /// The corner that the seam under the arm goes around.
    pub corner: Point,
}

/// The sleeve goes on straight from the shoulder, and its hem is square to that.
fn at_shoulder(body: &Torso, m: &Measures) -> Option<Added> {
    let (length, deep, begins) = (m.get(Key::Length), m.get(Key::Deepen), m.get(Key::Start));
    let along = arrives(&body.shoulder);
    let ends = body.tip() + along * (length - long(&body.shoulder));
    let low = ends + right(along) * m.get(Key::Hem);
    let corner = at(&body.side, deep).filter(|_| deep < begins)?;
    let [_, side] = cut(&body.side, begins)?;
    let under = under(&body.side, begins, corner, low, Some(along), m.get(Key::Round))?;
    // The sleeve has to reach out beyond the side.
    let far = (low - corner).dot(body.out);
    (far > 3.0 && length > long(&body.shoulder)).then(|| Added {
        upper: chain(&[&body.shoulder, &straight(body.tip(), ends)]),
        hem: straight(ends, low),
        under,
        side,
        corner,
    })
}

/// The edge of the back from the side round to the neck, with the neck of a front: as deep as it is wide,
/// and what `m` adds.
fn front_neck(body: &Torso, m: &Measures) -> Option<Line> {
    let whole = long(&body.rest);
    let top = at(&body.rest, whole - body.neckline)?;
    let wide = (body.neck() - top).dot(body.out);
    let level = body.neck() + body.down * (wide + m.get(Key::FrontNeck));
    let [rest, _] = cut(&body.rest, hit(&body.rest, level - body.out * 0.01, -body.out)?)?;
    Some(chain(&[&rest, &curve(end(&rest), body.out, body.neck(), -body.down)]))
}

/// Front and back in one down to the waist, with a fold under the arm that rises by 45 degrees from the
/// corner of side and waist. The upper edge swings up until it runs beside the fold.
fn folded(body: &Torso, m: &Measures) -> Option<Draft> {
    let corner: Point = at(&body.side, m.get(Key::Start))? + body.out * m.get(Key::WidenHem);
    let fold: Vec2 = (body.out - body.down).normalize();
    let along = arrives(&body.shoulder);
    let shoulder = long(&body.shoulder);
    let hem = |t: f64| {
        let on = corner + fold * t;
        (on - right(fold) * m.get(Key::Hem), on)
    };
    let edge = |t: f64| chain(&[&body.shoulder, &curve(body.tip(), along, hem(t).0, fold)]);
    let near = (m.get(Key::Length) - shoulder).max(1.0);
    let t = solve(|t| Some(long(&edge(t)) - m.get(Key::Length)), near, 1.0, [5.0, 120.0])?;
    let (upper, (_, low)) = (edge(t), hem(t));
    let half = |rest: &Line| {
        let level = hit(rest, corner, -body.out)?;
        let [_, above] = cut(rest, level)?;
        let waist = straight(corner, start(&above));
        Some(chain(&[&waist, &above, &upper, &straight(end(&upper), low)]))
    };
    let mirror = Affine::reflect(corner, fold);
    let (back, front) = (half(&body.rest)?, half(&front_neck(body, m)?)?.turned(mirror));
    let outline = close(&[&back, &backwards(&front)]);
    let seams = vec![(Joint::UpperArm, upper.turned(mirror)), (Joint::UpperArm, upper.clone())];
    let marks = vec![body.tip(), mirror * body.tip()];
    let mut drafts = [Draft::new(Role::Whole, outline, marks, seams)];
    carried(&body.inner, &[], &mut drafts);
    let [mut draft] = drafts;
    draft.inner.push(straight(corner, low));
    Some(draft)
}
