//! Sizes by a table: each point of the pieces that a table names gets a step of its own, across and up or down,
//! and all sizes are drawn from the pieces as they are.
//!
//! The level of the underarm stays where it is, and so do the centre of the back and, where the table says so, the
//! place of the front beside the armhole. Lines between the points go along so that they stay smooth. What is then
//! still missing for seams that are sewn together is spread over the corners that the table leaves most free.

use kurbo::{Point, Vec2};

use super::anatomy::{Hand, at, long};
use super::field::Field;
use super::plan::{Plan, Sewn};
use super::rule::{State, follows, legs, lies_on, sides};
use super::solve::{Moving, Row, Rules, Unknowns, growth, settle};
use super::{Class, GradeError, Graded, Model, Part, Told};
use crate::shape::Line;

mod chain;
mod corners;
mod ease;
mod goals;
mod ground;
mod inner;
mod levels;
mod shoulder;
mod sleeve;
mod strip;
mod warp;
mod yoke;

use chain::Chain;
pub use levels::{half, with_levels};

/// How far the points move for one size (cm). Up is towards the shoulder; outwards is towards the side seam, and
/// forwards towards the centre or the edge of the front.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Jumps {
    /// The front's end of the shoulder at the neck, forwards and up.
    pub neck: [f64; 2],
    /// The lower end of the front's neck, forwards and up.
    pub centre: [f64; 2],
    /// The front's shoulder gets steeper or flatter: its end rises by this more than that of the back.
    pub shoulder_up: f64,
    /// The front edge at the chest, the waist and the hem, forwards, and its lower end down.
    pub edge: [f64; 3],
    pub edge_down: f64,
    /// The front's armhole beside the chest, and its side at the underarm, the waist and the hem, outwards.
    pub notch: f64,
    pub side: [f64; 3],
    /// Darts, pockets and dividing seams of the front, forwards, and the upper end of a dart up.
    pub dart: [f64; 2],
    /// The upper edge of a pocket that is cut in from the side, up.
    pub pocket_up: f64,
    /// The same of the back, outwards and up.
    pub back_neck: [f64; 2],
    pub back_notch: [f64; 2],
    pub back_side: [f64; 3],
    pub back_dart: [f64; 2],
    pub yoke_up: f64,
    /// A panel between front and back gets wider; without one, front and back get half of it each.
    pub panel: f64,
    /// Along the shoulder.
    pub shoulder: f64,
    pub waist_up: f64,
    pub hem_down: f64,
    /// The top of a sleeve up, each of its sides outwards at the underarm and at the hem, and its hem down.
    pub cap_up: f64,
    pub arm: f64,
    pub cuff: f64,
    pub sleeve_down: f64,
    /// What a collar gets at the centre of the back; the rest goes to its front.
    pub collar_back: f64,
    /// Along a cuff that fits no seam.
    pub cuff_long: f64,
}

/// What somebody said about the pieces.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Said {
    pub front: bool,
    pub cuff: bool,
}

/// What was found out about a piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Front,
    Panel,
    Back,
    Yoke,
    /// It lies on another piece and goes along with it.
    Facing,
    Elsewhere,
}

/// A size by a table.
#[derive(Clone, Debug)]
pub struct Tabled {
    pub pieces: Vec<Graded>,
    pub told: Told,
    /// The sides would have bulged at the waist, so they went no farther than to a straight line.
    pub straightened: bool,
}

/// The way through a table: what has been worked out so far.
struct Sheet<'a> {
    plan: &'a Plan,
    chain: &'a Chain,
    lines: &'a [Line],
    said: &'a [Said],
    jumps: Jumps,
    /// So many sizes, less than 0 for smaller ones.
    count: f64,
}

/// A model that a table can be used on.
pub struct Table<'a> {
    model: &'a Model,
    chain: Chain,
    said: Vec<Said>,
}

impl<'a> Table<'a> {
    /// `panel`: a piece between front and back is a side panel that takes the width of the armhole, not a part of
    /// the back. The waist is `waist_at` below the underarm; 0 to find it.
    pub fn of(model: &'a Model, said: &[Said], panel: bool, waist_at: f64) -> Result<Self, GradeError> {
        let front = |i: usize| said.get(i).is_some_and(|s| s.front);
        let chain = Chain::of(&model.plan, &model.base.lines, &front, panel, waist_at)?;
        Ok(Self { model, chain, said: said.to_vec() })
    }

    /// A panel lies between front and back.
    pub fn has_panel(&self) -> bool {
        self.chain.panel.is_some()
    }

    pub fn place(&self, i: usize) -> Place {
        match self.chain.link(i) {
            Some(_) if self.chain.panel == Some(i) => Place::Panel,
            Some(_) if self.chain.is_front(i) => Place::Front,
            Some(_) => Place::Back,
            None if self.model.plan.yokes.iter().any(|y| y.piece == i) => Place::Yoke,
            None if self.model.plan.copies.get(i).is_some_and(Option::is_some) => Place::Facing,
            None => Place::Elsewhere,
        }
    }

    /// From the underarm down to the waist that was found (cm).
    pub fn waist(&self) -> f64 {
        self.chain.waist - self.chain.under
    }

    /// How the pieces are measured: the waist, which went `up`, is that of the table. The hip is left out where a
    /// hem that goes up may come to lie above it.
    fn state(&self, lines: Vec<Line>, up: f64) -> State {
        const NEAR: f64 = 3.0;
        let (plan, base) = (&self.model.plan, &self.model.base);
        let low = |i: usize, h: Hand| {
            let (_, k) = plan.parts.get(i)?.ends(h)?;
            Some(at(base.lines.get(i)?, k).y + self.chain.off.get(i).copied().unwrap_or(0.0))
        };
        let hem = self.chain.links.iter().flat_map(|l| Hand::BOTH.map(|h| low(l.piece, h))).flatten().fold(f64::MAX, f64::min);
        let hip = |y: f64| if y + NEAR > hem { f64::MAX } else { y };
        let levels = base.levels.iter().enumerate().map(|(t, [w, h])| if t < plan.around { [self.chain.waist - up, hip(*h)] } else { [*w, *h] });
        State { levels: levels.collect(), under: base.under.clone(), lines }
    }

    /// The pieces `count` sizes larger by `jumps`, or smaller when it is less than 0.
    pub fn grade(&self, jumps: &Jumps, count: i32) -> Result<Tabled, GradeError> {
        let (plan, base) = (&self.model.plan, &self.model.base);
        let old = &base.lines;
        let mut sheet = Sheet { plan, chain: &self.chain, lines: old, said: &self.said, jumps: *jumps, count: f64::from(count) };
        if count == 0 {
            let same = |p: &Part| Graded { piece: p.piece.clone(), notches: p.notches.clone() };
            let told = Told::of(plan, base, &self.state(old.clone(), 0.0));
            return Ok(Tabled { pieces: self.model.parts.iter().map(same).collect(), told, straightened: false });
        }
        let straightened = sheet.straighten();
        let mut new = old.clone();
        let body: Vec<usize> = sheet.body(&mut new)?;
        sheet.settled(&body, &sheet.body_rows(), &mut new);
        sheet.copied(&mut new, false);
        for t in plan.tubes.iter().skip(plan.around) {
            let rows = sheet.sleeve(t, &mut new);
            sheet.settled(&t.pieces, &rows, &mut new);
        }
        sheet.copied(&mut new, true);
        sheet.strips(&mut new);
        sheet.cuffs(&mut new);
        let state = self.state(new, sheet.times(jumps.waist_up));
        let made = (0..old.len()).map(|i| {
            let inner = sheet.inner(i, self.model.inner.get(i).map_or(&[], Vec::as_slice), state.lines.get(i).unwrap_or(&Line::default()));
            self.model.put_back(i, &state, &inner)
        });
        let pieces = made.collect::<Result<Vec<_>, _>>()?;
        Ok(Tabled { pieces, told: Told::of(plan, base, &state), straightened })
    }
}

impl Sheet<'_> {
    fn times(&self, step: f64) -> f64 {
        step * self.count
    }

    fn line(&self, i: usize) -> &Line {
        const NONE: &Line = &Line { nodes: vec![], closed: true };
        self.lines.get(i).unwrap_or(NONE)
    }

    /// What must be as long as something else around the body.
    fn body_rows(&self) -> Vec<Row> {
        let plan = self.plan;
        let pairs = plan.tubes.iter().take(plan.around).flat_map(|t| &t.pairs);
        let mut rows: Vec<Row> = pairs.flat_map(|p| sides(plan, p)).collect();
        let one = |i: usize, segs: &Vec<usize>, by: f64| Row::Length(vec![(1.0, i, segs.clone())], by);
        let by = self.times(self.jumps.shoulder);
        for (_, own) in &plan.roles.shoulders {
            // A shoulder in parts, by a dart or a dividing seam, grows as a whole.
            for front in [true, false] {
                let part: Sewn = own.iter().filter(|(i, _)| self.chain.is_front(*i) == front).map(|(i, s)| (1.0, *i, s.clone())).collect();
                if !part.is_empty() {
                    rows.push(Row::Length(part, by));
                }
            }
        }
        for y in &plan.yokes {
            rows.push(Row::Length(vec![(1.0, y.piece, y.main.clone()), (-1.0, y.on.0, y.on.1.clone())], 0.0));
            rows.push(one(y.piece, &y.shoulder, by));
        }
        rows
    }

    /// Move the corners of `pieces` a little, so that `rows` come true.
    fn settled(&self, pieces: &[usize], rows: &[Row], new: &mut [Line]) {
        let now = new.to_owned();
        let mut unknowns = Unknowns::default();
        let mut all: Vec<Row> = rows.iter().map(|r| self.missing(r, &now)).collect();
        let mut moving = vec![];
        for i in pieces {
            let Some(line) = now.get(*i) else { continue };
            let (ease, depth) = self.ease(*i);
            let rules = Rules {
                by: vec![Vec2::ZERO; line.nodes.len()],
                ease,
                own: vec![],
                depth,
                tied: self.plan.parts.get(*i).map(|p| p.darts.iter().map(|d| (d.mouth[0], d.mouth[1])).collect()).unwrap_or_default(),
            };
            moving.push(Moving::new(*i, line, self.line(*i), &rules, &mut unknowns));
            all.extend(legs(self.plan, *i).iter().map(|r| self.missing(r, &now)));
        }
        settle(&moving, &unknowns, &all, &now, new);
    }

    /// `row`, meant from the pieces as they were drawn, seen from `now`.
    fn missing(&self, row: &Row, now: &[Line]) -> Row {
        match row {
            Row::Length(terms, by) => Row::Length(terms.clone(), by - growth(terms, self.lines, now)),
            other => other.clone(),
        }
    }

    fn copied(&self, new: &mut [Line], sleeve: bool) {
        for (i, c) in self.plan.copies.iter().enumerate().filter_map(|(i, c)| Some((i, c.as_ref()?))) {
            if self.plan.tube_of(c.on).is_some_and(|t| t >= self.plan.around) == sleeve {
                lies_on(self.plan, i, c, self.lines, new);
            }
        }
    }

    /// Cuffs that are as long as no seam, because the sleeve is pleated into them.
    fn cuffs(&self, new: &mut [Line]) {
        for (i, part) in self.plan.parts.iter().enumerate() {
            let cuff = self.said.get(i).is_some_and(|s| s.cuff) && self.plan.classes.get(i) == Some(&Class::Follows);
            if !cuff || self.plan.strips.iter().any(|s| s.piece == i) {
                continue;
            }
            let line = self.line(i);
            let longest = [&part.top, &part.hem].into_iter().map(|e| part.segs(e)).max_by(|a, b| long(line, a).total_cmp(&long(line, b)));
            if let Some(main) = longest.filter(|m| !m.is_empty()) {
                follows(self.plan, i, &main, self.times(self.jumps.cuff_long), &[], self.lines, new);
            }
        }
    }

    /// Where the ground of piece `i` goes when its outline becomes `new`.
    fn ground<'b>(&'b self, i: usize, new: &'b Line) -> Field<'b> {
        Field::new(self.line(i), new)
    }

    fn place(&self, i: usize, node: usize) -> Point {
        at(self.line(i), node)
    }
}
