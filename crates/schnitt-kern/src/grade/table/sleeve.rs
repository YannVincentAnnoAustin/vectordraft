//! A sleeve by the table: its top, its sides and its hem.

use kurbo::Vec2;

use super::super::anatomy::{Anatomy, Hand, at};
use super::super::find::{Lines, Tube, heights, width};
use super::super::solve::Row;
use super::Sheet;
use super::ground::share;
use super::warp::{Smooth, Way, warped};
use crate::measure::Seam;
use crate::shape::Line;

impl Sheet<'_> {
    /// Move the pieces of the sleeve `t`. Returns what its seams must come to.
    pub fn sleeve(&self, t: &Tube, new: &mut [Line]) -> Vec<Row> {
        let (plan, j) = (self.plan, &self.jumps);
        let off = heights(&t.hangs, self.lines);
        let below = |i: usize| off.get(i).copied().unwrap_or(0.0);
        let l = Lines { lines: self.lines, parts: &plan.parts };
        let ends = |i: usize| Hand::BOTH.map(|h| plan.parts.get(i).and_then(|p| p.ends(h)).unwrap_or_default());
        let y = |i: usize, k: usize| self.place(i, k).y + below(i);
        // The level of the underarm is that of the lowest upper end of a side.
        let under = t.pieces.iter().flat_map(|i| ends(*i).map(|(k, _)| y(*i, k))).fold(f64::MIN, f64::max);
        let hem = t.pieces.iter().flat_map(|i| ends(*i).map(|(_, k)| y(*i, k))).fold(f64::MIN, f64::max);
        let top = y(t.top.0, t.top.1);
        let down = Smooth::new(&[(top, -self.times(j.cap_up)), (under, 0.0), (hem, self.times(j.sleeve_down))], 1.0);
        let wide: f64 = t.pieces.iter().map(|i| width(&l, *i, under - below(*i))).sum::<f64>().max(1e-6);
        for i in &t.pieces {
            let (Some(part), Some(l)) = (plan.parts.get(*i), new.get_mut(*i)) else { continue };
            let line = self.line(*i);
            let own = width(&Lines { lines: self.lines, parts: &plan.parts }, *i, under - below(*i)) / wide;
            // Each side gets half of what the piece gets, more at the underarm than at the hem.
            let out = Smooth::new(&[(under, self.times(j.arm) * own), (hem, self.times(j.cuff) * own)], 1.0);
            let moves = |p: kurbo::Point| {
                let y = p.y + below(*i);
                Vec2::new((2.0 * share(part, line, p) - 1.0) * out.value(y), down.value(y))
            };
            let to: Vec<Vec2> = line.nodes.iter().map(|n| moves(n.p)).collect();
            let moves = &moves;
            let way = |_: &Seam| -> Way<'_> { Box::new(move |p, _| moves(p)) };
            *l = warped(line, &to, &way);
        }
        let mut rows: Vec<Row> = t.pairs.iter().flat_map(|p| super::sides(plan, p)).collect();
        for cap in plan.tubes.iter().position(|o| std::ptr::eq(o, t)).and_then(|k| plan.caps.get(k)).into_iter().flatten() {
            // The armhole is done; the cap gets what that grew by.
            let (own, hole): (super::Sewn, super::Sewn) = cap.iter().cloned().partition(|(_, i, _)| t.pieces.contains(i));
            rows.push(Row::Length(own, -super::growth(&hole, self.lines, new)));
        }
        rows
    }

    /// The width at the underarm gives way first.
    pub fn sleeve_ease(&self, i: usize, part: &Anatomy) -> (Vec<Vec2>, Vec<(usize, f64)>) {
        let line = self.line(i);
        let mut out = vec![Vec2::new(0.02, 0.05); line.nodes.len()];
        let ends = Hand::BOTH.map(|h| part.ends(h));
        for (high, low) in ends.into_iter().flatten() {
            out.iter_mut().skip(high).take(1).for_each(|e| *e = Vec2::new(1.0, 0.1));
            out.iter_mut().skip(low).take(1).for_each(|e| *e = Vec2::new(0.02, 0.5));
        }
        let long = |e: &usize| part.edges.get(*e).filter(|e| at(line, e.from).distance(at(line, e.to)) > 5.0).map(|e| (e.from, 0.1));
        (out, part.top.iter().filter_map(long).collect())
    }
}
