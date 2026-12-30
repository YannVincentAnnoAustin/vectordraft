//! A finished model in other sizes. Nothing has to be known about the pieces but their outlines: which
//! sides are sewn together, where the armholes, the shoulders and the necks are, and what a collar or a
//! cuff belongs to is found from the shapes and from the lengths of the seams.
//!
//! Pieces that go around the body grow by their share in its girth, their sides moving apart; heights go
//! down by what is said for underarm, waist and hem. Each line goes along with its corners and stays as smooth
//! as it was. After that the seams are settled: two that are sewn together grow by exactly the same, so any
//! ease between them stays, and shoulders and necks by what is said.
//!
//! A smaller size is the one that would give the present size when made larger, so going back and forth
//! ends where it began.

use kurbo::{Affine, Point, Vec2};

use crate::shape::{Line, Piece, backwards, crosses_itself};

mod anatomy;
mod copy;
mod field;
mod find;
mod follow;
mod plan;
mod roles;
mod rule;
mod solve;
pub mod table;
mod told;

use field::{Field, along};
use plan::Plan;
use rule::{State, larger};

pub use told::Told;

/// Why a model can't be graded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum GradeError {
    #[error("Click at least one piece of the body or a sleeve")]
    NoBody,
    #[error("One of the pieces has no closed outline")]
    NoOutline,
    #[error("The steps are too large for these pieces")]
    TooLarge,
    #[error("Click the front among the fronts and the back among the backs, with side seams as long as each other")]
    NoSides,
    #[error("Click the pieces of one half: this needs a front with its centre and a back with its centre")]
    NoCentre,
    #[error("Skirts and trousers are no part of these tables; use Other Sizes for them")]
    NoBodice,
    #[error("No shoulder was found on the front or on the back; click a yoke that belongs to them as well")]
    NoShoulder,
}

/// What a piece is in the model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    /// Part of the way around the body.
    Body,
    /// A sleeve, or part of one.
    Sleeve,
    /// It goes along with a seam or a piece: a collar, a band, a cuff, a facing.
    Follows,
}

/// How much the measures grow from one size to the next (cm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Steps {
    /// Around the whole body.
    pub bust: f64,
    pub waist: f64,
    pub hip: f64,
    /// Along one shoulder.
    pub shoulder: f64,
    /// Around the whole neck.
    pub neck: f64,
    /// From the shoulder down to the underarm.
    pub armhole: f64,
    /// From the shoulder down to the waist.
    pub back: f64,
    /// From the shoulder, or from the waist of a skirt, down to the hem.
    pub length: f64,
    /// Around a sleeve at the underarm and at its hem, and its length.
    pub arm: f64,
    pub cuff: f64,
    pub sleeve: f64,
    /// Darts get wider with the piece; else their mouths stay as they are.
    pub darts: bool,
}

impl Default for Steps {
    /// Usual steps for women.
    fn default() -> Self {
        Self {
            bust: 4.0,
            waist: 4.0,
            hip: 4.0,
            shoulder: 0.3,
            neck: 0.8,
            armhole: 0.5,
            back: 0.5,
            length: 1.0,
            arm: 1.2,
            cuff: 0.5,
            sleeve: 0.5,
            darts: false,
        }
    }
}

impl Steps {
    /// Nothing changes.
    pub const NONE: Self = Self {
        bust: 0.0,
        waist: 0.0,
        hip: 0.0,
        shoulder: 0.0,
        neck: 0.0,
        armhole: 0.0,
        back: 0.0,
        length: 0.0,
        arm: 0.0,
        cuff: 0.0,
        sleeve: 0.0,
        darts: false,
    };

    fn all(&mut self) -> [&mut f64; 11] {
        [
            &mut self.bust,
            &mut self.waist,
            &mut self.hip,
            &mut self.shoulder,
            &mut self.neck,
            &mut self.armhole,
            &mut self.back,
            &mut self.length,
            &mut self.arm,
            &mut self.cuff,
            &mut self.sleeve,
        ]
    }

    /// Each step so many times.
    #[must_use]
    pub fn times(mut self, k: f64) -> Self {
        self.all().into_iter().for_each(|v| *v *= k);
        self
    }

    /// The largest of all.
    pub fn most(mut self) -> f64 {
        self.all().into_iter().map(|v| v.abs()).fold(0.0, f64::max)
    }
}

/// A piece of the model.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    pub piece: Piece,
    pub notches: Vec<Point>,
    /// What it is; none to find it out.
    pub class: Option<Class>,
    /// The way up along its grain; none for up the page.
    pub up: Option<Vec2>,
}

/// A piece in another size. Its points and segments are in the order they were.
#[derive(Clone, Debug, PartialEq)]
pub struct Graded {
    pub piece: Piece,
    pub notches: Vec<Point>,
}

/// A model whose seams have been found.
pub struct Model {
    parts: Vec<Part>,
    /// How each piece is laid upright, and whether its outline was turned around.
    laid: Vec<(Affine, bool)>,
    base: State,
    inner: Vec<Vec<Line>>,
    plan: Plan,
}

/// Rounds in which a smaller size is found, and how exactly (cm).
const ROUNDS: usize = 80;
const EXACT: f64 = 1e-10;

impl Model {
    /// `whole`: the pieces are those of the whole body, not of one half.
    pub fn of(parts: &[Part], whole: bool) -> Result<Self, GradeError> {
        Self::by(parts, whole, false)
    }

    /// `keen`: see [`anatomy::Anatomy::keen`].
    fn by(parts: &[Part], whole: bool, keen: bool) -> Result<Self, GradeError> {
        let mut laid = vec![];
        let (mut lines, mut inner) = (vec![], vec![]);
        for p in parts {
            let outline = &p.piece.outline;
            let sound = outline.nodes.iter().all(|n| n.p.is_finite() && n.h_in.is_finite() && n.h_out.is_finite());
            if !outline.closed || outline.nodes.len() < 3 || !sound || outline.signed_area().abs() < 1.0 {
                return Err(GradeError::NoOutline);
            }
            let up = p.up.filter(|v| v.hypot() > 1e-6 && v.is_finite()).unwrap_or(Vec2::new(0.0, -1.0));
            let by = if up.x == 0.0 && up.y < 0.0 { Affine::IDENTITY } else { Affine::rotate(-std::f64::consts::FRAC_PI_2 - up.atan2()) };
            let line = if by == Affine::IDENTITY { outline.clone() } else { outline.turned(by) };
            let turned = line.signed_area() < 0.0;
            lines.push(if turned { backwards(&line) } else { line });
            inner.push(p.piece.inner.iter().map(|l| if by == Affine::IDENTITY { l.clone() } else { l.turned(by) }).collect());
            laid.push((by, turned));
        }
        let said: Vec<Option<Class>> = parts.iter().map(|p| p.class).collect();
        let plan = Plan::of(&lines, &said, whole, keen)?;
        let base = State { levels: plan.levels.clone(), under: plan.underarms(&lines), lines };
        Ok(Self { parts: parts.to_vec(), laid, base, inner, plan })
    }

    /// What each piece was found to be.
    pub fn class(&self, i: usize) -> Option<Class> {
        self.plan.classes.get(i).copied()
    }

    /// The piece has nothing to go by and stays as it is in all sizes.
    pub fn stays(&self, i: usize) -> bool {
        let p = &self.plan;
        p.tube_of(i).is_none()
            && p.copies.get(i).is_none_or(Option::is_none)
            && !p.yokes.iter().any(|y| y.piece == i)
            && !p.strips.iter().any(|s| s.piece == i)
    }

    /// A sleeve was found, but no armhole that its cap fits.
    pub fn loose_cap(&self) -> bool {
        let p = &self.plan;
        p.tubes.iter().zip(&p.caps).any(|(t, c)| t.shape == find::Around::Sleeve && c.is_empty()) && !p.roles.armholes.is_empty()
    }

    /// The numbers of the pieces whose sides were found to be sewn together.
    pub fn pairs(&self) -> Vec<(usize, usize)> {
        self.plan.tubes.iter().flat_map(|t| &t.pairs).map(|p| (p.a.0, p.b.0)).collect()
    }

    /// The pieces `count` sizes larger, or smaller when it is less than 0, and what there is to say about them.
    pub fn grade(&self, steps: &Steps, count: i32) -> Result<(Vec<Graded>, Told), GradeError> {
        if count == 0 || steps.most() == 0.0 {
            let same = self.parts.iter().map(|p| Graded { piece: p.piece.clone(), notches: p.notches.clone() }).collect();
            return Ok((same, Told::of(&self.plan, &self.base, &self.base)));
        }
        let (mut state, mut inner) = (self.base.clone(), self.inner.clone());
        for _ in 0..count.unsigned_abs() {
            let next = if count > 0 { larger(&self.plan, &state, steps) } else { self.smaller(&state, steps)? };
            for (i, lines) in inner.iter_mut().enumerate() {
                for l in lines {
                    *l = if count > 0 {
                        Field::new(&state.lines[i], &next.lines[i]).line(l, !steps.darts)
                    } else {
                        before(&Field::new(&next.lines[i], &state.lines[i]), l, !steps.darts)
                    };
                }
            }
            state = next;
        }
        let made = (0..self.parts.len()).map(|i| self.put_back(i, &state, &inner[i])).collect::<Result<_, _>>()?;
        Ok((made, Told::of(&self.plan, &self.base, &state)))
    }

    /// What becomes `state` when it is made larger.
    fn smaller(&self, state: &State, steps: &Steps) -> Result<State, GradeError> {
        let mut out = state.clone();
        for _ in 0..ROUNDS {
            let made = larger(&self.plan, &out, steps);
            let mut most = 0.0_f64;
            let mut mend = |x: &mut f64, is: f64, wanted: f64| {
                most = most.max((wanted - is).abs());
                *x += wanted - is;
            };
            for ((o, m), w) in out.lines.iter_mut().zip(&made.lines).zip(&state.lines) {
                for ((o, m), w) in o.nodes.iter_mut().zip(&m.nodes).zip(&w.nodes) {
                    let straight = (o.h_in == o.p, o.h_out == o.p);
                    for (o, m, w) in [(&mut o.p, m.p, w.p), (&mut o.h_in, m.h_in, w.h_in), (&mut o.h_out, m.h_out, w.h_out)] {
                        mend(&mut o.x, m.x, w.x);
                        mend(&mut o.y, m.y, w.y);
                    }
                    o.h_in = if straight.0 { o.p } else { o.h_in };
                    o.h_out = if straight.1 { o.p } else { o.h_out };
                }
            }
            for ((o, m), w) in out.levels.iter_mut().zip(&made.levels).zip(&state.levels) {
                o.iter_mut().zip(m).zip(w).for_each(|((o, m), w)| mend(o, *m, *w));
            }
            out.under.iter_mut().zip(&made.under).zip(&state.under).for_each(|((o, m), w)| mend(o, *m, *w));
            if most < EXACT {
                return Ok(out);
            }
            if !most.is_finite() || most > 1e3 {
                break;
            }
        }
        Err(GradeError::TooLarge)
    }

    /// Piece `i` of `state` as it lay, with its lines and notches.
    fn put_back(&self, i: usize, state: &State, inner: &[Line]) -> Result<Graded, GradeError> {
        let (part, (by, turned)) = (&self.parts[i], self.laid[i]);
        let (was, now) = (&self.base.lines[i], &state.lines[i]);
        let sound = now.nodes.iter().all(|n| n.p.is_finite() && n.h_in.is_finite() && n.h_out.is_finite());
        if !sound || now.signed_area() <= 0.0 || (crosses_itself(now) && !crosses_itself(was)) {
            return Err(GradeError::TooLarge);
        }
        let back = by.inverse();
        let place = |l: &Line| if by == Affine::IDENTITY { l.clone() } else { l.turned(back) };
        let outline = place(&if turned { backwards(now) } else { now.clone() });
        let notches = part.notches.iter().map(|p| back * along(was, now, by * *p)).collect();
        Ok(Graded { piece: Piece { outline, inner: inner.iter().map(place).collect() }, notches })
    }
}

/// The line that `field` makes `line` of.
fn before(field: &Field<'_>, line: &Line, rigid: bool) -> Line {
    let mut out = line.clone();
    for _ in 0..ROUNDS {
        let made = field.line(&out, rigid);
        let mut most = 0.0_f64;
        for ((o, m), w) in out.nodes.iter_mut().zip(&made.nodes).zip(&line.nodes) {
            let straight = (o.h_in == o.p, o.h_out == o.p);
            most = most.max((w.p - m.p).hypot());
            o.p += w.p - m.p;
            o.h_in = if straight.0 { o.p } else { o.h_in + (w.h_in - m.h_in) };
            o.h_out = if straight.1 { o.p } else { o.h_out + (w.h_out - m.h_out) };
        }
        if most < EXACT {
            break;
        }
    }
    out
}
