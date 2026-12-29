//! The pieces while they are drawn: a front or back with its half of the sleeve laid on, and the pieces
//! that a seam makes of the two.

use kurbo::{Affine, ParamCurve, Point, Vec2};

use super::SleeveError;
use super::kind::{Key, Measures};
use super::made::{Joint, Note, Role};
use super::run::{arrives, at, chain, close, cut, end, long, part, solve, start};
use super::side::{Arm, Body, Sleeve, Torso, after, deepened, fitted, outer};
use crate::cut::divide_at;
use crate::shape::{Line, backwards, crosses_itself, inside};
use crate::split::meetings;

/// How far below the top of the cap the edge along the upper arm runs into the sleeve's own seam (cm).
const BLEND: f64 = 9.0;
/// Two seam allowances need this much room (cm).
pub(super) const ALLOWANCES: f64 = 1.5;

/// A piece that is being drawn.
#[derive(Clone, Debug)]
pub(super) struct Draft {
    pub role: Role,
    pub outline: Line,
    pub inner: Vec<Line>,
    /// The folds of its pleats.
    pub folds: Vec<Line>,
    /// Its grain, where that isn't as on the piece it comes from.
    pub way: Option<Vec2>,
    pub marks: Vec<Point>,
    /// Its seams by what they are sewn to: the same joint comes up twice among all pieces.
    pub seams: Vec<(Joint, Line)>,
}

impl Draft {
    pub fn new(role: Role, outline: Line, marks: Vec<Point>, seams: Vec<(Joint, Line)>) -> Self {
        Self { role, outline: outline.without_doubles(), inner: vec![], folds: vec![], way: None, marks, seams }
    }

    pub fn turned(&self, by: Affine) -> Self {
        Self {
            role: self.role,
            outline: self.outline.turned(by),
            inner: self.inner.iter().map(|l| l.turned(by)).collect(),
            folds: self.folds.iter().map(|l| l.turned(by)).collect(),
            way: self.way.map(|v| by * v.to_point() - by * Point::ZERO),
            marks: self.marks.iter().map(|p| by * *p).collect(),
            seams: self.seams.iter().map(|(j, l)| (*j, l.turned(by))).collect(),
        }
    }

    pub fn seam(&self, joint: Joint) -> Option<&Line> {
        self.seams.iter().find(|(j, _)| *j == joint).map(|(_, l)| l)
    }

    pub fn checked(self) -> Result<Self, SleeveError> {
        if crosses_itself(&self.outline) { Err(SleeveError::Overlaps) } else { Ok(self) }
    }
}

/// Front or back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Which {
    Front,
    Back,
}

impl Which {
    /// `front` for the front, `back` for the back.
    pub fn of<T>(self, front: T, back: T) -> T {
        match self {
            Self::Front => front,
            Self::Back => back,
        }
    }

    pub fn body(self) -> Role {
        self.of(Role::Front, Role::Back)
    }

    pub fn sleeve(self) -> Role {
        self.of(Role::FrontSleeve, Role::BackSleeve)
    }

    pub fn armhole(self) -> Joint {
        self.of(Joint::FrontArmhole, Joint::BackArmhole)
    }
}

/// Front or back with its half of the sleeve laid on.
#[derive(Clone, Debug)]
pub(super) struct Laid {
    pub which: Which,
    pub body: Torso,
    pub arm: Arm,
    /// The edge from the neck over the shoulder and down the upper arm.
    pub upper: Line,
    /// How long the curve is that leads from the shoulder into the sleeve's own seam.
    pub over: f64,
}

/// Without a seam along the arm the shoulder is sewn as a dart, which runs out within that curve.
const RUNS_OUT: f64 = 0.6;
/// A shorter dart is left out (cm).
const LEAST_DART: f64 = 1.5;

impl Laid {
    pub fn shoulder(&self) -> f64 {
        long(&self.body.shoulder)
    }
}

/// How long the dart is that takes the place of the shoulder seam, for a sleeve that begins `from` the
/// neck. At the back it differs only by what the shoulders do.
pub(super) fn darts(sides: &[Laid; 2], from: impl Fn(&Laid) -> f64) -> [f64; 2] {
    let [front, back] = sides;
    let over = RUNS_OUT * front.over.min(back.over);
    let dart = [front, back].map(|s| s.shoulder() + over - from(s));
    if dart.iter().any(|d| *d < LEAST_DART) { [0.0; 2] } else { dart }
}

/// Where the seam between piece and sleeve begins.
#[derive(Clone, Copy, Debug)]
pub(super) enum From {
    /// So far from the neck along the shoulder and the upper arm.
    Upper(f64),
    /// So far from the neck along the neckline and the centre.
    Rest(f64),
}

/// The pieces a sleeve is drawn from, prepared as `m` says.
pub(super) fn prepared(
    [front, back]: [&Body; 2],
    sleeve: &Sleeve,
    m: &Measures,
    notes: &mut Vec<Note>,
) -> Result<([Torso; 2], [Arm; 2]), SleeveError> {
    let bodies = deepened([Torso::of(front, m, notes)?, Torso::of(back, &m.at_back(), notes)?], m)?;
    Ok((bodies, Arm::pair(sleeve, m)?))
}

/// The same with the sleeve fitted to the armholes.
pub(super) fn prepared_and_fitted(
    bodies: [&Body; 2],
    sleeve: &Sleeve,
    m: &Measures,
    notes: &mut Vec<Note>,
) -> Result<([Torso; 2], [Arm; 2]), SleeveError> {
    let (bodies, arms) = prepared(bodies, sleeve, m, notes)?;
    let arms = fitted(&arms, &bodies, m)?;
    Ok((bodies, arms))
}

/// A piece and the half of the sleeve that was laid on it, with the edge over the shoulder.
pub(super) fn laid_on(which: Which, body: &Torso, arm: Arm) -> Result<Laid, SleeveError> {
    let (upper, over) = outer(body, &arm, BLEND).ok_or(SleeveError::NoRoom)?;
    Ok(Laid { which, body: body.clone(), arm, upper, over })
}

/// Lay both halves on with `put`, which gets the space at the shoulder, `gap` at the front. At the back it
/// is changed until the edges along the upper arm differ by no more than the shoulders did.
pub(super) fn laid(
    bodies: [Torso; 2],
    arms: [Arm; 2],
    gap: f64,
    put: impl Fn(Which, &Torso, &Arm, f64) -> Result<Arm, SleeveError>,
) -> Result<[Laid; 2], SleeveError> {
    let [body_f, body_b] = bodies;
    let [arm_f, arm_b] = arms;
    let made = |which: Which, body: &Torso, arm: &Arm, gap: f64| laid_on(which, body, put(which, body, arm, gap)?);
    let front = made(Which::Front, &body_f, &arm_f, gap)?;
    let wanted = long(&front.upper) + long(&body_b.shoulder) - long(&body_f.shoulder);
    // The back has to be possible as it is typed; only then is it changed.
    made(Which::Back, &body_b, &arm_b, gap)?;
    let missing = |g: f64| made(Which::Back, &body_b, &arm_b, g).ok().map(|l| long(&l.upper) - wanted);
    let by = solve(missing, gap, 0.25, [gap - 4.0, gap + 4.0]).ok_or(SleeveError::Unequal)?;
    let back = made(Which::Back, &body_b, &arm_b, by)?;
    Ok([front, back])
}

/// The seam that divides piece and sleeve: where it begins, its common part, and how each goes on
/// from there to its corner under the arm. `sleeve` runs from the corner to the end of `path`.
pub(super) struct Seam {
    pub from: From,
    pub path: Line,
    pub body: Line,
    pub sleeve: Line,
}

/// The two pieces that `seam` makes: the one with the side, and the one with the sleeve.
pub(super) fn divided(laid: &Laid, seam: &Seam) -> Option<[Draft; 2]> {
    let (body, arm, which) = (&laid.body, &laid.arm, laid.which);
    let whole = long(&body.rest);
    let (mut body_marks, mut sleeve_marks) = (vec![], vec![end(&seam.path)]);
    body_marks.push(end(&seam.path));
    let along_body = chain(&[&seam.path, &seam.body]);
    let back = backwards(&seam.path);
    let along_sleeve = backwards(&chain(&[&seam.sleeve, &back]));
    let mut seams_b = vec![(which.armhole(), along_body.clone()), (Joint::Side, body.side.clone())];
    let mut seams_s = vec![(which.armhole(), along_sleeve), (Joint::UnderArm, arm.under.clone())];
    let (outline_b, outline_s);
    match seam.from {
        From::Rest(s) => {
            let [stays, goes] = cut(&body.rest, whole - s)?;
            outline_b = close(&[&along_body, &body.side, &stays]);
            outline_s = close(&[&goes, &laid.upper, &arm.hem, &arm.under, &seam.sleeve, &back]);
            seams_s.push((Joint::UpperArm, laid.upper.clone()));
            sleeve_marks.push(body.tip());
        }
        From::Upper(s) => {
            let [stays, goes] = cut(&laid.upper, s)?;
            outline_b = close(&[&stays, &along_body, &body.side, &body.rest]);
            outline_s = close(&[&goes, &arm.hem, &arm.under, &seam.sleeve, &back]);
            seams_s.push((Joint::UpperArm, goes));
            seams_b.push((Joint::Shoulder, stays));
            if s < laid.shoulder() - 0.05 {
                sleeve_marks.push(body.tip());
            } else if s > laid.shoulder() + 0.05 {
                body_marks.push(body.tip());
            }
        }
    }
    let mut drafts = [Draft::new(which.body(), outline_b, body_marks, seams_b), Draft::new(which.sleeve(), outline_s, sleeve_marks, seams_s)];
    carry(laid, &mut drafts);
    Some(drafts)
}

/// Give the lines drawn on piece and sleeve to the drafts they lie on. Where two drafts overlap, the
/// first one gets those of the piece, the last one those of the sleeve. What lies on none falls away.
pub(super) fn carry(laid: &Laid, drafts: &mut [Draft]) {
    carried(&laid.body.inner, &laid.arm.inner, drafts);
}

/// The same with the lines `on_piece` and `on_sleeve`.
pub(super) fn carried(on_piece: &[Line], on_sleeve: &[Line], drafts: &mut [Draft]) {
    let edges: Vec<Line> = drafts.iter().flat_map(|d| d.seams.iter().map(|(_, l)| l.clone())).collect();
    let regions: Vec<_> = drafts.iter().map(|d| d.outline.to_path()).collect();
    let count = drafts.len();
    for (line, sleeve) in on_piece.iter().map(|l| (l, false)).chain(on_sleeve.iter().map(|l| (l, true))) {
        let places: Vec<Point> = edges.iter().flat_map(|e| meetings(line, e)).collect();
        for part in divide_at(line, &places) {
            let looks: Vec<Point> = part.iter_segments().flat_map(|s| [0.2, 0.5, 0.8].map(|t| s.eval(t))).collect();
            let on = |i: &usize| regions.get(*i).is_some_and(|r| 2 * looks.iter().filter(|p| inside(r, **p)).count() > looks.len());
            let mut order: Vec<usize> = (0..count).collect();
            if sleeve {
                order.reverse();
            }
            if let Some(draft) = order.into_iter().find(on).and_then(|i| drafts.get_mut(i)) {
                draft.inner.push(part);
            }
        }
    }
}

/// How far `p` is from the nearest place of `line`.
pub(super) fn off(line: &Line, p: Point) -> f64 {
    line.nearest(p).map_or(f64::INFINITY, |n| n.distance)
}

/// Put the pieces back to where front and back lie, with both halves of the sleeve in one when `m` says so.
pub(super) fn finished(pairs: [(Torso, Vec<Draft>); 2], m: &Measures, dart: [f64; 2]) -> Result<Vec<Draft>, SleeveError> {
    let mut out: Vec<Draft> = vec![];
    let mut halves: Vec<Draft> = vec![];
    let one = m.kind.measures().iter().any(|k| k.key == Key::Seam) && (m.get(Key::Seam) < 0.5 || m.get(Key::Pleat) > 0.0);
    let to_front = pairs[0].0.back;
    for (body, drafts) in pairs {
        for draft in drafts {
            let draft = draft.checked()?;
            if one && matches!(draft.role, Role::FrontSleeve | Role::BackSleeve) { halves.push(draft) } else { out.push(draft.turned(body.back)) }
        }
    }
    if let Ok([front, back]) = <[Draft; 2]>::try_from(halves) {
        out.push(super::whole::whole(&front, &back, dart, m)?.checked()?.turned(to_front));
    }
    Ok(out)
}

/// The place in the armhole `cm` along it from the end of the shoulder, moved `inset` into the piece, and
/// the way the armhole runs there.
pub(super) fn beside_armhole(body: &Torso, cm: f64, inset: f64) -> Option<(Point, kurbo::Vec2)> {
    let [above, _] = cut(&body.upper, cm)?;
    let way = arrives(&above);
    Some((end(&above) + super::run::right(way) * inset, way))
}

/// The part of the upper edge that goes with the sleeve when its seam begins at `from`.
pub(super) fn beyond(laid: &Laid, from: f64) -> Option<Line> {
    after(&laid.upper, from)
}

/// The place `cm` along the upper edge.
pub(super) fn on_upper(laid: &Laid, cm: f64) -> Option<Point> {
    at(&laid.upper, cm)
}

/// The part of the neckline and centre up to `cm` from the neck, towards the neck.
pub(super) fn neck_part(body: &Torso, cm: f64) -> Option<Line> {
    let whole = long(&body.rest);
    part(&body.rest, whole - cm, whole)
}

/// The place `cm` from the neck along neckline and centre.
pub(super) fn on_rest(body: &Torso, cm: f64) -> Option<Point> {
    neck_part(body, cm).map(|l| start(&l))
}
