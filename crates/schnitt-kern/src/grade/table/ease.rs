//! Which corners may leave the place the table gives them, so that seams that are sewn together are as long as
//! each other.

use kurbo::Vec2;

use super::super::anatomy::{Hand, at};
use super::Sheet;
use super::chain::Role;
use super::ground::LEVEL;

impl Sheet<'_> {
    /// How easily each corner of piece `i` moves across and down, and the depths of its curves.
    pub fn ease(&self, i: usize) -> (Vec<Vec2>, Vec<(usize, f64)>) {
        let line = self.line(i);
        let n = line.nodes.len().max(1);
        let mut out = vec![Vec2::new(0.005, 0.005); line.nodes.len()];
        let Some(part) = self.plan.parts.get(i) else { return (out, vec![]) };
        if self.plan.tube_of(i).is_some_and(|t| t >= self.plan.around) {
            return self.sleeve_ease(i, part);
        }
        let mut put = |k: usize, v: Vec2| out.iter_mut().skip(k % n).take(1).for_each(|e| *e = v);
        if let Some(l) = self.chain.link(i) {
            // Sides get longer or shorter at the hem.
            let (under, _) = self.chain.levels(i);
            for hand in Hand::BOTH.into_iter().filter(|h| !matches!(l.role(*h), Role::Edge | Role::Centre)) {
                for k in part.side(hand).iter().filter_map(|e| part.edges.get(*e)).flat_map(|e| [e.from, e.to]) {
                    put(k, Vec2::new(0.02, if at(line, k).y > under + LEVEL { 1.0 } else { 0.1 }));
                }
            }
            part.darts.iter().flat_map(|d| d.mouth.into_iter().chain([d.tip])).for_each(|k| put(k, Vec2::new(0.05, 0.3)));
            for y in self.plan.yokes.iter().filter(|y| y.on.0 == i) {
                [y.on.1.first().copied(), y.on.1.last().map(|s| s + 1)].into_iter().flatten().for_each(|k| put(k, Vec2::new(0.1, 0.005)));
            }
            // A shoulder does so at the armhole, from where its parts are told.
            let from_left = l.inner(self.chain.is_front(i)) == Hand::Left;
            if let Some((_, s)) = self.plan.roles.shoulders.iter().flat_map(|(_, all)| all).find(|(p, _)| *p == i) {
                let end = if from_left { s.last().map(|s| s + 1) } else { s.first().copied() };
                end.into_iter().for_each(|k| put(k, Vec2::new(1.0, 0.1)));
            }
        }
        for y in self.plan.yokes.iter().filter(|y| y.piece == i) {
            let hole = |k: &usize| y.armhole.as_ref().is_some_and(|a| a.iter().any(|s| s == k || (s + 1) % n == *k));
            let ends = [&y.main, &y.shoulder].into_iter().flat_map(|s| [s.first().copied(), s.last().map(|s| (s + 1) % n)]);
            ends.flatten().filter(hole).for_each(|k| put(k, Vec2::new(1.0, 0.01)));
        }
        (out, vec![])
    }
}
