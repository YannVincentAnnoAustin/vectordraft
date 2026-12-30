//! One size larger: where every point goes, and the seams that must come out right.

use kurbo::{Point, Vec2};

use super::Steps;
use super::anatomy::{Hand, at, is_straight, long};
use super::copy::Copied;
use super::field::Field;
use super::find::{Around, Lines, Tube, heights, width};
use super::follow::{Yoke, waist_of};
use super::plan::{Plan, Sewn, low, top, under};
use super::solve::{Level, Moving, Row, Rules, Unknowns, growth, settle};
use crate::shape::Line;

/// The lines of all pieces, and the heights of waist and hip of all tubes.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct State {
    pub lines: Vec<Line>,
    pub levels: Vec<[f64; 2]>,
    /// For each piece the height of the underarm on it.
    pub under: Vec<f64>,
}

/// Values at heights, straight between them, and beyond them as at the last.
struct Curve(Vec<(f64, f64)>);

impl Curve {
    fn at(&self, y: f64) -> f64 {
        let next = self.0.iter().position(|(k, _)| *k >= y);
        match next {
            None => self.0.last().map_or(0.0, |(_, v)| *v),
            Some(0) => self.0.first().map_or(0.0, |(_, v)| *v),
            Some(i) => {
                let ((a, v), (b, w)) = (self.0[i - 1], self.0[i]);
                v + (w - v) * (y - a) / (b - a).max(1e-9)
            }
        }
    }

    fn even(&self) -> bool {
        self.0.windows(2).all(|w| (w[0].1 - w[1].1).abs() < 1e-12)
    }
}

/// How a tube grows: how far each height goes down, and how much is added around it.
struct Growth {
    down: Curve,
    around: Curve,
    off: Vec<f64>,
    /// The share of each piece in what is added around.
    share: Vec<f64>,
    under: f64,
    waist: f64,
    /// The pieces end at the waist.
    ends: bool,
}

/// The way from the neck to the waist that the step of the back's length is meant for (cm).
const BACK: f64 = 41.0;
/// The crotch goes down by this share of what is added around the hip, and the hem of a leg gets that one.
const CROTCH: f64 = 0.125;
const LEG_HEM: f64 = 0.5;
/// The two long edges of a strip differ by less than this share.
const ALIKE: f64 = 0.2;

impl Growth {
    fn of(plan: &Plan, state: &State, k: usize, steps: &Steps) -> Self {
        let t = &plan.tubes[k];
        let lines = &state.lines;
        let (first, last, [mut waist, hip]) = (top(lines, t), low(lines, t), state.levels[k]);
        let ends = !plan.longer[k] && waist > last - 0.5;
        if ends {
            waist = last;
        }
        let deep = if t.under.is_empty() { first } else { under(lines, t) };
        let s = steps;
        let mut down = match t.shape {
            Around::Bodice => vec![(first, 0.0), (deep, s.armhole), (waist, s.back)],
            Around::Bustier => vec![(first, 0.0), (waist, s.back * ((waist - first) / BACK).min(1.0))],
            Around::Leg => vec![(first, 0.0), (deep, CROTCH * s.hip), (last, s.length)],
            Around::Skirt => vec![(first, 0.0), (last, if t.below.is_some() { s.length - s.back } else { s.length })],
            Around::Sleeve => vec![(deep, 0.0), (last, s.sleeve)],
        };
        let sewn_on = plan.tubes.iter().any(|o| o.below == Some(k));
        if matches!(t.shape, Around::Bodice | Around::Bustier) && plan.longer[k] && !sewn_on {
            down.push((last, s.length));
        }
        let around = match t.shape {
            Around::Bodice => vec![(deep, s.bust), (waist, s.waist), (hip, s.hip)],
            Around::Bustier => vec![(first, s.bust), (waist, s.waist), (hip, s.hip)],
            Around::Skirt => vec![(first, s.waist), (hip, s.hip)],
            Around::Leg => vec![(first, s.waist), (hip, s.hip), (deep, s.hip), (last, LEG_HEM * s.hip)],
            Around::Sleeve => vec![(deep, s.arm), (last, s.cuff)],
        };
        let part = if plan.whole || t.shape == Around::Sleeve { 1.0 } else { 0.5 };
        let off = heights(&t.hangs, lines);
        let level = match t.shape {
            Around::Bodice | Around::Sleeve => deep,
            Around::Bustier => first + 2.0,
            Around::Skirt | Around::Leg => hip.min(last - 0.1),
        };
        let l = Lines { lines, parts: &plan.parts };
        let mut share = vec![0.0; lines.len()];
        for i in &t.pieces {
            let own: Vec<f64> = t.under.iter().filter(|((p, _), _)| p == i).map(|(_, n)| at(&lines[*i], *n).y).collect();
            let y = if own.is_empty() { level - off[*i] } else { own.iter().sum::<f64>() / own.len() as f64 };
            share[*i] = width(&l, *i, if t.shape == Around::Leg { level - off[*i] } else { y });
        }
        let all: f64 = share.iter().sum::<f64>().max(1e-6);
        share.iter_mut().for_each(|v| *v *= part / all);
        Self { down: Curve(down), around: Curve(around), off, share, under: deep, waist, ends }
    }
}

/// One piece of a tube, looked at for where its points go.
struct Look<'a> {
    plan: &'a Plan,
    tube: &'a Tube,
    line: &'a Line,
    /// As it was drawn.
    drawn: &'a Line,
    piece: usize,
    grow: &'a Growth,
}

impl Look<'_> {
    fn hand_of(&self, node: usize) -> Option<Hand> {
        let part = &self.plan.parts[self.piece];
        let n = self.line.nodes.len();
        let on = |h: &Hand| part.side(*h).iter().filter_map(|e| part.edges.get(*e)).any(|e| (0..=e.segs.len()).any(|k| (e.from + k) % n == node));
        Hand::BOTH.into_iter().find(on)
    }

    /// The height of the underarm on this piece.
    fn under(&self, hand: Option<Hand>) -> f64 {
        let own: Vec<f64> =
            self.tube.under.iter().filter(|((p, h), _)| *p == self.piece && hand.is_none_or(|x| x == *h)).map(|(_, k)| at(self.line, *k).y).collect();
        if own.is_empty() {
            return if hand.is_some() { self.under(None) } else { self.grow.under - self.grow.off[self.piece] };
        }
        own.iter().sum::<f64>() / own.len() as f64
    }

    /// How far across the piece `p` is, from 0 at its left side to 1 at its right one. Above the underarm it
    /// is measured there.
    fn across(&self, p: Point, hand: Option<Hand>) -> f64 {
        let part = &self.plan.parts[self.piece];
        let above = !self.tube.under.is_empty() && p.y < self.under(hand) - 1e-6;
        if let Some(h) = hand.filter(|_| !above) {
            return if h == Hand::Right { 1.0 } else { 0.0 };
        }
        let y = if above { self.under(None) } else { p.y };
        let (a, b) = (part.x_at(self.line, Hand::Left, y), part.x_at(self.line, Hand::Right, y));
        let share = (p.x - a) / (b - a).max(1e-6);
        if above && self.tube.shape != Around::Sleeve { share.clamp(-3.0, 4.0) } else { share.clamp(0.0, 1.0) }
    }

    /// `at` is the height a point counts as when it belongs to a seam that lies at the waist as a whole.
    fn goes(&self, p: Point, hand: Option<Hand>, wider: f64, at: Option<f64>) -> Vec2 {
        let y = p.y + self.grow.off[self.piece];
        let level = at.unwrap_or(if self.tube.under.is_empty() { y } else { y.max(self.grow.under) });
        let by = self.grow.around.at(level) * self.grow.share[self.piece] * wider;
        Vec2::new((self.across(p, hand) - self.plan.still[self.piece]) * by, self.grow.down.at(y))
    }

    fn rules(&self, grown: bool) -> Rules {
        let (line, part) = (self.line, &self.plan.parts[self.piece]);
        let hands: Vec<Option<Hand>> = (0..line.nodes.len()).map(|k| self.hand_of(k)).collect();
        // What a dart in the hem or in the waist takes for itself is added as well.
        let takes = |list: &[usize]| {
            let ends = list.first().zip(list.last()).and_then(|(a, b)| Some((part.edges.get(*a)?.from, part.edges.get(*b)?.to)));
            let inner = |d: &&super::anatomy::DartPoints| {
                list.iter().take(list.len().saturating_sub(1)).any(|e| part.edges.get(*e).is_some_and(|e| e.to == d.mouth[0]))
            };
            let open: f64 = part.darts.iter().filter(inner).map(|d| at(line, d.mouth[0]).distance(at(line, d.mouth[1]))).sum();
            let wide = ends.map_or(1.0, |(a, b)| at(line, a).distance(at(line, b)));
            1.0 / (1.0 - (open / wide.max(1e-6)).min(0.5))
        };
        let run = |list: &[usize]| -> Vec<usize> { list.iter().filter_map(|e| part.edges.get(*e)).flat_map(|e| [e.from, e.to]).collect() };
        let mut wider = vec![1.0; line.nodes.len()];
        if grown {
            let above = if self.tube.under.is_empty() { Some(&part.top) } else { None };
            for list in std::iter::once(&part.hem).chain(above) {
                let by = takes(list);
                run(list).into_iter().for_each(|k| wider[k] = by);
            }
        }
        let waist = match self.tube.shape {
            Around::Skirt => run(&part.top),
            Around::Bodice | Around::Bustier if self.grow.ends => run(&part.hem),
            _ => vec![],
        };
        let level = |k: usize| {
            let under = self.tube.under.iter().any(|((p, _), u)| *p == self.piece && *u == k);
            if under { Some(self.grow.under) } else { waist.contains(&k).then_some(self.grow.waist) }
        };
        let mut by: Vec<Vec2> = (0..line.nodes.len()).map(|k| self.goes(line.nodes[k].p, hands[k], wider[k], level(k))).collect();
        let mut tied = vec![];
        if !grown {
            for d in &part.darts {
                let [a, b] = d.mouth;
                let both = 0.5 * (by[a] + by[b]);
                (by[a], by[b]) = (both, both);
                tied.push((a, b));
            }
        }
        let first = Lines { lines: &self.plan.drawn, parts: &self.plan.parts };
        let upright = |h: Hand| first.upright((self.piece, h));
        let high = (0..hands.len()).filter(|k| hands[*k].is_none()).map(|k| at(self.drawn, k).y).fold(f64::MAX, f64::min);
        let own = self.plan.under_of(self.tube, self.piece);
        let deep = if own.is_empty() {
            under(first.lines, self.tube) - heights(&self.tube.hangs, first.lines)[self.piece]
        } else {
            own.iter().map(|k| at(self.drawn, *k).y).sum::<f64>() / own.len() as f64
        };
        let above = |k: usize, by: f64| at(self.drawn, k).y < deep - by;
        let ease = |k: usize| match hands[k] {
            // The neck stays at its height, so that the lengths are measured from it.
            None if at(self.drawn, k).y < high + 0.05 && self.tube.shape == Around::Bodice => Vec2::new(1.0, 0.0),
            None if matches!(self.tube.shape, Around::Bodice | Around::Leg) && above(k, 0.0) => Vec2::new(1.0, 0.1),
            // The top of a sleeve rather gets higher than leans to one side.
            None if self.tube.shape == Around::Sleeve => Vec2::new(0.02, 3.0),
            None => Vec2::new(1.0, 1.0),
            Some(_) if self.tube.under.iter().any(|((p, _), u)| *p == self.piece && *u == k) => Vec2::new(0.0, 0.3),
            Some(h) if self.tube.shape == Around::Bodice && above(k, 0.5) && !upright(h) => Vec2::new(0.3, 1.0),
            Some(h) if waist.contains(&k) && !upright(h) => Vec2::new(0.05, 1.0),
            Some(_) => Vec2::new(0.0, if self.tube.shape == Around::Sleeve { 3.0 } else { 1.0 }),
        };
        let even = self.grow.around.even();
        let own = part
            .left
            .iter()
            .chain(&part.right)
            .filter_map(|e| part.edges.get(*e))
            .filter(|e| !even || !is_straight(self.drawn, &e.segs))
            .map(|e| e.from);
        let deep = if self.tube.shape == Around::Sleeve { 1.0 } else { 0.5 };
        let depth = part.top.iter().map(|e| (*e, deep)).chain(part.hem.iter().map(|e| (*e, 0.3)));
        Rules {
            ease: (0..line.nodes.len()).map(ease).collect(),
            own: own.collect(),
            depth: depth.filter_map(|(e, d)| Some((part.edges.get(e)?.from, d))).collect(),
            by,
            tied,
        }
    }
}

/// All pieces a step larger.
pub(super) fn larger(plan: &Plan, state: &State, steps: &Steps) -> State {
    let old = &state.lines;
    let mut new = old.clone();
    let grows: Vec<Growth> = (0..plan.tubes.len()).map(|k| Growth::of(plan, state, k, steps)).collect();
    let mut rows = body_rows(plan, state, &grows, steps);
    let around: Vec<usize> = (0..plan.around).collect();
    tubes(plan, &around, &grows, steps, &mut rows, (old, &mut new));
    plan.yokes.iter().for_each(|y| yoke(plan, y, steps, old, &mut new));
    let copied = |new: &mut Vec<Line>, sleeve: bool| {
        for (i, c) in plan.copies.iter().enumerate().filter_map(|(i, c)| Some((i, c.as_ref()?))) {
            if plan.tube_of(c.on).is_some_and(|t| t >= plan.around) == sleeve {
                lies_on(plan, i, c, old, new);
            }
        }
    };
    copied(&mut new, false);
    for k in plan.around..plan.tubes.len() {
        let mut rows = sleeve_rows(plan, k, steps, old, &new);
        tubes(plan, &[k], &grows, steps, &mut rows, (old, &mut new));
    }
    copied(&mut new, true);
    for s in &plan.strips {
        let by = -growth(&Plan::strip(s)[1..], old, &new);
        follows(plan, s.piece, &s.main, by, &[], old, &mut new);
    }
    let levels = state.levels.iter().zip(&grows).map(|(l, g)| l.map(|y| y + g.down.at(y))).collect();
    let mut under = state.under.clone();
    for (t, g) in plan.tubes.iter().zip(&grows) {
        t.pieces.iter().for_each(|i| under[*i] += g.down.at(under[*i] + g.off[*i]));
    }
    State { lines: new, levels, under }
}

fn tubes(plan: &Plan, which: &[usize], grows: &[Growth], steps: &Steps, rows: &mut Vec<Row>, (old, new): (&[Line], &mut [Line])) {
    let mut unknowns = Unknowns::default();
    let mut moving = vec![];
    for k in which {
        let tube = &plan.tubes[*k];
        for i in &tube.pieces {
            let look = Look { plan, tube, line: &old[*i], drawn: &plan.drawn[*i], piece: *i, grow: &grows[*k] };
            moving.push(Moving::new(*i, &old[*i], &plan.drawn[*i], &look.rules(steps.darts), &mut unknowns));
            rows.extend(legs(plan, *i));
        }
        for p in &tube.pairs {
            rows.extend(sides(plan, p));
        }
    }
    settle(&moving, &unknowns, rows, old, new);
}

/// The legs of a dart stay as different as they are.
pub(super) fn legs(plan: &Plan, i: usize) -> Vec<Row> {
    let [a, b] = [0, 1];
    plan.parts[i].darts.iter().map(|d| Row::Length(vec![(1.0, i, d.legs[a].clone()), (-1.0, i, d.legs[b].clone())], 0.0)).collect()
}

/// Two sides that are sewn together grow alike, seam by seam where their seams are as long as each other.
pub(super) fn sides(plan: &Plan, p: &super::find::Pair) -> Vec<Row> {
    let down = |(i, h): (usize, Hand)| {
        let part = &plan.parts[i];
        let mut list: Vec<Vec<usize>> = part.side(h).iter().map(|e| part.edges[*e].segs.clone()).collect();
        if h == Hand::Left {
            list.reverse();
        }
        list
    };
    let (a, b) = (down(p.a), down(p.b));
    let alike = |(x, y): (&Vec<usize>, &Vec<usize>)| (long(&plan.drawn[p.a.0], x) - long(&plan.drawn[p.b.0], y)).abs() < super::find::EQUAL;
    if a.len() == b.len() && a.iter().zip(&b).all(alike) {
        return a.into_iter().zip(b).map(|(x, y)| Row::Length(vec![(1.0, p.a.0, x), (-1.0, p.b.0, y)], 0.0)).collect();
    }
    vec![Row::Length(plan.sides(p), 0.0)]
}

fn body_rows(plan: &Plan, state: &State, grows: &[Growth], steps: &Steps) -> Vec<Row> {
    let mut rows: Vec<Row> = plan.stacked().map(|s| Row::Length(s, 0.0)).into_iter().collect();
    let terms = |list: &[super::roles::On]| -> Sewn { list.iter().map(|(i, s)| (1.0, *i, s.clone())).collect() };
    for (count, own) in &plan.roles.shoulders {
        if own.len() == *count {
            rows.extend(own.iter().map(|s| Row::Length(terms(std::slice::from_ref(s)), steps.shoulder)));
        } else {
            rows.push(Row::Length(terms(own), *count as f64 * steps.shoulder));
        }
    }
    if !plan.roles.necks.is_empty() {
        let half = if plan.whole { 1.0 } else { 0.5 };
        rows.push(Row::Length(terms(&plan.roles.necks), half * plan.neck * steps.neck));
    }
    if let Some((t, g)) = plan.tubes.iter().zip(grows).find(|(t, _)| t.shape == Around::Bodice) {
        let level = |i: &usize| {
            let (part, from) = (&plan.parts[*i], state.under[*i]);
            let sides = Hand::BOTH.map(|h| part.segs(part.side(h)));
            Level { piece: *i, sides, from, to: from + g.down.at(from + g.off[*i]), at: plan.under_of(t, *i) }
        };
        rows.push(Row::Wide(t.pieces.iter().map(level).collect(), if plan.whole { 1.0 } else { 0.5 } * steps.bust));
    }
    // Where the pieces end at the waist, that seam is the waist.
    for (k, t) in plan.tubes.iter().enumerate().take(plan.around) {
        let list = |i: &usize| (1.0, *i, plan.parts[*i].segs(if t.shape == Around::Skirt { &plan.parts[*i].top } else { &plan.parts[*i].hem }));
        if t.shape == Around::Skirt || (t.shape == Around::Bodice && grows[k].ends) {
            rows.push(Row::Length(t.pieces.iter().map(list).collect(), if plan.whole { 1.0 } else { 0.5 } * steps.waist));
        }
    }
    let l = Lines { lines: &plan.drawn, parts: &plan.parts };
    for (k, (t, g)) in plan.tubes.iter().zip(grows).enumerate().filter(|(_, (t, _))| t.shape == Around::Leg) {
        for i in &t.pieces {
            let (part, waist) = (&plan.parts[*i], waist_of(&l, t, *i));
            let inner = part.segs(&part.top).into_iter().filter(|s| !waist.contains(s)).collect::<Vec<_>>();
            // The hip is measured from the centre seam to the outer side.
            let sides = Hand::BOTH.map(|h| if t.under.iter().any(|(s, _)| *s == (*i, h)) { inner.clone() } else { part.segs(part.side(h)) });
            let from = state.levels[k][1] - g.off[*i];
            rows.push(Row::Length(vec![(1.0, *i, waist)], steps.waist * g.share[*i]));
            rows.push(Row::Wide(
                vec![Level { piece: *i, sides, from, to: from + g.down.at(state.levels[k][1]), at: vec![] }],
                steps.hip * g.share[*i],
            ));
        }
    }
    rows
}

fn sleeve_rows(plan: &Plan, k: usize, steps: &Steps, old: &[Line], new: &[Line]) -> Vec<Row> {
    let t = &plan.tubes[k];
    let mut rows = vec![];
    for cap in &plan.caps[k] {
        // The armhole is done; the cap gets what that grew by.
        let (own, hole): (Sewn, Sewn) = cap.iter().cloned().partition(|(_, i, _)| t.pieces.contains(i));
        rows.push(Row::Length(own, -growth(&hole, old, new)));
    }
    let piece = t.top.0;
    let y = |k: usize| at(&plan.drawn[piece], k).y;
    let lowest = (0..old[piece].nodes.len()).map(y).fold(f64::MIN, f64::max);
    let low = (0..old[piece].nodes.len()).filter(|k| y(*k) > lowest - 0.3).collect();
    rows.push(Row::Reach { piece, top: t.top.1, low, by: steps.sleeve });
    rows
}

/// A piece that goes along with the seam `main`, which grows by `by`: it gets longer along that seam and
/// keeps its width, and what reaches beyond the seam keeps its shape.
pub(super) fn follows(plan: &Plan, i: usize, main: &[usize], by: f64, more: &[Row], old: &[Line], new: &mut [Line]) {
    let (line, drawn) = (&old[i], &plan.drawn[i]);
    let (Some(first), Some(last)) = (main.first(), main.last()) else { return };
    let (a, chord) = (at(line, *first), at(line, *last + 1) - at(line, *first));
    let whole = long(line, main);
    if chord.hypot() < 1.0 || whole < 1.0 {
        return;
    }
    let share = |p: Point| ((p - a).dot(chord) / chord.hypot2()).clamp(0.0, 1.0);
    let part = &plan.parts[i];
    // A centre stands square on the seam at one of its ends; it stays where it is.
    let along = at(drawn, *last + 1) - at(drawn, *first);
    let centre = |k: usize| {
        let square = |e: &super::anatomy::Edge| {
            let v = at(drawn, e.to) - at(drawn, e.from);
            v.dot(along).abs() < 0.03 * v.hypot() * along.hypot() && is_straight(drawn, &e.segs)
        };
        part.edges.iter().any(|e| (e.from == k || e.to == k) && !e.segs.iter().any(|s| main.contains(s)) && square(e))
    };
    let still = match (centre(*first), centre((*last + 1) % line.nodes.len())) {
        (true, false) => 0.0,
        (false, true) => 1.0,
        _ => 0.5,
    };
    let free = if more.is_empty() { 0.02 } else { 0.5 };
    // A straight edge that is not sewn here is a centre; it stays straight and upright.
    let held = |k: usize| {
        let rows = |segs: &[usize]| {
            segs.iter().any(|s| main.contains(s))
                || more.iter().any(|r| matches!(r, Row::Length(t, _) if t.iter().any(|(_, p, s)| *p == i && s == segs)))
        };
        !more.is_empty() && part.edges.iter().any(|e| (e.from == k || e.to == k) && !rows(&e.segs) && is_straight(drawn, &e.segs))
    };
    let rules = Rules {
        by: line.nodes.iter().map(|n| chord * ((share(n.p) - still) * by / whole)).collect(),
        ease: (0..line.nodes.len()).map(|k| Vec2::new(if held(k) { 0.0 } else { free }, free)).collect(),
        own: vec![],
        depth: part.edges.iter().map(|e| (e.from, if e.segs.iter().any(|s| main.contains(s)) { 1.0 } else { 0.3 })).collect(),
        tied: part.darts.iter().map(|d| (d.mouth[0], d.mouth[1])).collect(),
    };
    let mut unknowns = Unknowns::default();
    let moving = [Moving::new(i, line, drawn, &rules, &mut unknowns)];
    let mut rows = vec![Row::Length(vec![(1.0, i, main.to_vec())], by)];
    // Its other long edge grows as much: it may be the one that is sewn on, or carry the next strip.
    let hem = part.segs(&part.hem);
    let other = if hem.iter().any(|s| main.contains(s)) { part.segs(&part.top) } else { hem };
    if more.is_empty() && !other.iter().any(|s| main.contains(s)) && (long(drawn, &other) / long(drawn, main) - 1.0).abs() < ALIKE {
        rows.push(Row::Length(vec![(1.0, i, other)], by));
    }
    rows.extend(legs(plan, i));
    rows.extend(more.iter().cloned());
    settle(&moving, &unknowns, &rows, old, new);
}

fn yoke(plan: &Plan, y: &Yoke, steps: &Steps, old: &[Line], new: &mut [Line]) {
    let by = growth(&[(1.0, y.on.0, y.on.1.clone())], old, new);
    let shoulder = Row::Length(vec![(1.0, y.piece, y.shoulder.clone())], steps.shoulder);
    follows(plan, y.piece, &y.main, by, &[shoulder], old, new);
}

/// A piece that lies on another one goes wherever that one goes below it.
pub(super) fn lies_on(plan: &Plan, i: usize, c: &Copied, old: &[Line], new: &mut [Line]) {
    let back = c.by.inverse();
    let (line, drawn) = (&old[i], &plan.drawn[i]);
    let part = &plan.parts[i];
    let field = Field::new(&old[c.on], &new[c.on]);
    let by = |p: Point| {
        let to = c.by * p;
        back * (to + field.by(to)) - p
    };
    let rules = Rules {
        by: line.nodes.iter().map(|n| by(n.p)).collect(),
        ease: vec![Vec2::new(1e-3, 1e-3); line.nodes.len()],
        own: part.edges.iter().filter(|e| !is_straight(drawn, &e.segs)).map(|e| e.from).collect(),
        depth: part.edges.iter().map(|e| (e.from, 1.0)).collect(),
        tied: vec![],
    };
    let mut unknowns = Unknowns::default();
    let moving = [Moving::new(i, line, drawn, &rules, &mut unknowns)];
    let same = c.same.iter().map(|(own, on)| Row::Length(vec![(1.0, i, own.clone())], growth(&[(1.0, c.on, on.clone())], old, new)));
    let rows: Vec<Row> = same.chain(legs(plan, i)).collect();
    settle(&moving, &unknowns, &rows, old, new);
}
