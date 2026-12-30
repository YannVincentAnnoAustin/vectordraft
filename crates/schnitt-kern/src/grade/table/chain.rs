//! The pieces around the body in their order, from the centre of the front to the centre of the back.

use super::super::GradeError;
use super::super::anatomy::{Hand, STEP, at};
use super::super::find::{Around, Lines, SideOf, Tube, heights, width};
use super::super::plan::{Plan, under};
use crate::shape::Line;

/// What a side of a piece is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    /// The centre or the edge of the front.
    Edge,
    /// A dividing seam of the front.
    FrontPart,
    FrontSide,
    PanelFront,
    PanelBack,
    BackSide,
    /// A dividing seam of the back.
    BackPart,
    Centre,
}

impl Role {
    pub fn is_front(self) -> bool {
        matches!(self, Self::Edge | Self::FrontPart | Self::FrontSide)
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Link {
    pub piece: usize,
    /// The side towards the front, and the other one.
    pub hands: [Hand; 2],
    pub roles: [Role; 2],
}

impl Link {
    /// 1 when forwards is to the right on the piece, -1 when it is to the left.
    pub fn forward(&self) -> f64 {
        if self.hands.first() == Some(&Hand::Right) { 1.0 } else { -1.0 }
    }

    /// The side towards the centre, of a piece of the front or of the back.
    pub fn inner(&self, front: bool) -> Hand {
        let [a, b] = self.hands;
        if front { a } else { b }
    }

    pub fn role(&self, hand: Hand) -> Role {
        let [a, b] = self.roles;
        if self.hands.first() == Some(&hand) { a } else { b }
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct Chain {
    pub links: Vec<Link>,
    pub panel: Option<usize>,
    /// The heights of the underarm and of the waist, and how far below that each piece lies.
    pub under: f64,
    pub waist: f64,
    pub off: Vec<f64>,
    /// How deep the armhole is.
    pub depth: f64,
}

impl Chain {
    pub fn of(plan: &Plan, lines: &[Line], front: &dyn Fn(usize) -> bool, panel: bool, waist_at: f64) -> Result<Self, GradeError> {
        if plan.around > 1 || plan.tubes.iter().take(plan.around).any(|t| t.shape != Around::Bodice) {
            return Err(GradeError::NoBodice);
        }
        let tube = plan.tubes.iter().take(plan.around).find(|t| t.shape == Around::Bodice).ok_or(GradeError::NoSides)?;
        let order = order(tube, front)?;
        if !order.iter().any(|(i, _)| !front(*i)) {
            return Err(GradeError::NoSides);
        }
        let first = order.iter().position(|(i, _)| !front(*i)).unwrap_or(0);
        if order.iter().skip(first).any(|(i, _)| front(*i)) {
            return Err(GradeError::NoSides);
        }
        let last = order.len() - 1;
        let between = panel && last > first;
        let role = |n: usize, back: bool| -> Role {
            // The seam before piece `n`, or the one behind it.
            let seam = n + usize::from(back);
            match () {
                () if seam == 0 => Role::Edge,
                () if seam > last => Role::Centre,
                () if seam < first => Role::FrontPart,
                () if seam == first && !back => {
                    if between {
                        Role::PanelFront
                    } else {
                        Role::BackSide
                    }
                }
                () if seam == first => Role::FrontSide,
                () if between && seam == first + 1 => {
                    if back {
                        Role::PanelBack
                    } else {
                        Role::BackSide
                    }
                }
                () => Role::BackPart,
            }
        };
        let links =
            order.iter().enumerate().map(|(n, (i, h))| Link { piece: *i, hands: [*h, h.other()], roles: [role(n, false), role(n, true)] }).collect();
        let l = Lines { lines, parts: &plan.parts };
        let high = |i: usize| l.lines.get(i).map_or(0.0, |l| (0..l.nodes.len()).map(|k| at(l, k).y).fold(f64::MAX, f64::min));
        let off = heights(&tube.hangs, lines);
        let below = |i: usize| off.get(i).copied().unwrap_or(0.0);
        let under = under(lines, tube);
        let top = tube.pieces.iter().map(|i| high(*i) + below(*i)).fold(f64::MAX, f64::min);
        let waist = waist(plan, lines, tube, waist_at);
        Ok(Self { links, panel: between.then(|| order.get(first).map(|(i, _)| *i)).flatten(), under, waist, off, depth: under - top })
    }

    pub fn link(&self, i: usize) -> Option<&Link> {
        self.links.iter().find(|l| l.piece == i)
    }

    pub fn is_front(&self, i: usize) -> bool {
        self.link(i).is_some_and(|l| l.roles.iter().any(|r| r.is_front()))
    }

    /// The height of the underarm on piece `i`, and of the waist.
    pub fn levels(&self, i: usize) -> (f64, f64) {
        let off = self.off.get(i).copied().unwrap_or(0.0);
        (self.under - off, self.waist - off)
    }
}

/// The height of the waist: `said` below the underarm, or else where the pieces are narrowest together. One with a
/// dart, a pocket or a step in its side tells nothing.
pub(super) fn waist(plan: &Plan, lines: &[Line], tube: &Tube, said: f64) -> f64 {
    let level = under(lines, tube);
    if said > 0.0 {
        return level + said;
    }
    let usual = plan.tubes.iter().position(|t| std::ptr::eq(t, tube)).and_then(|k| plan.levels.get(k)).map_or(level + 20.0, |[w, _]| *w);
    let cut = |i: &usize| {
        let (Some(part), Some(line)) = (plan.parts.get(*i), lines.get(*i)) else { return true };
        let edges = || part.left.iter().chain(&part.right).filter_map(|e| part.edges.get(*e));
        let steps = edges().any(|e| at(line, e.from).distance(at(line, e.to)) < STEP);
        steps || part.darts.iter().any(|d| edges().any(|e| e.from == d.mouth[1]) && edges().any(|e| e.to == d.mouth[0]))
    };
    let whole: Vec<usize> = tube.pieces.iter().copied().filter(|i| !cut(i)).collect();
    if whole.is_empty() || whole.len() == tube.pieces.len() {
        return usual;
    }
    let l = Lines { lines, parts: &plan.parts };
    let off = heights(&tube.hangs, lines);
    let wide = |y: f64| whole.iter().map(|i| width(&l, *i, y - off.get(*i).copied().unwrap_or(0.0))).sum::<f64>();
    let places = (0..=64).map(|k| level + 12.0 + 0.25 * f64::from(k));
    places.min_by(|a, b| wide(*a).total_cmp(&wide(*b))).filter(|y| wide(*y) < wide(level) - 0.5).unwrap_or(usual)
}

/// The pieces from the front's centre on, each with its side that is towards the front.
fn order(tube: &Tube, front: &dyn Fn(usize) -> bool) -> Result<Vec<SideOf>, GradeError> {
    let partner = |s: SideOf| tube.pairs.iter().find(|p| p.holds(s)).map(|p| if p.a == s { p.b } else { p.a });
    let free = |i: &usize| Hand::BOTH.into_iter().find(|h| partner((*i, *h)).is_none() && partner((*i, h.other())).is_some()).map(|h| (*i, h));
    if tube.pairs.is_empty() {
        return Err(GradeError::NoSides);
    }
    let mut out = vec![tube.pieces.iter().filter(|i| front(**i)).find_map(free).ok_or(GradeError::NoCentre)?];
    while let Some(next) = out.last().and_then(|(i, h)| partner((*i, h.other()))) {
        if out.iter().any(|(i, _)| *i == next.0) {
            return Err(GradeError::NoCentre);
        }
        out.push(next);
    }
    if out.len() < tube.pieces.len() { Err(GradeError::NoSides) } else { Ok(out) }
}
