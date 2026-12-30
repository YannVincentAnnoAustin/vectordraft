//! A yoke by the table.

use kurbo::Vec2;

use super::super::follow::Yoke;
use super::Sheet;
use super::corners::axes;
use super::goals::Goals;
use super::shoulder::Shoulder;
use super::warp::{Way, warped};
use crate::measure::{Seam, is_corner};
use crate::shape::Line;

impl Sheet<'_> {
    pub(super) fn yoke(&self, y: &Yoke, shoulder: &Shoulder) -> Line {
        let (line, j) = (self.line(y.piece), &self.jumps);
        let n = line.nodes.len().max(1);
        let front = self.chain.is_front(y.on.0);
        let mut to = Goals::new(line.nodes.len());
        for (k, v) in shoulder.moves(y.piece, line) {
            to.offer(k, v);
        }
        let hole = |k: usize| y.armhole.as_ref().is_some_and(|a| a.iter().any(|s| *s == k || (s + 1) % n == k));
        let (ahead, up, out) = if front { (j.centre[0], j.centre[1], -j.notch) } else { (0.0, j.back_neck[1], j.back_notch[0]) };
        // Behind the main seam's end at the centre comes the centre, up to the neck.
        for (k, step) in [(y.main.first().copied(), n - 1), (y.main.last().map(|s| (s + 1) % n), 1)] {
            let Some(k) = k else { continue };
            to.put(k, Vec2::new(if hole(k) { out } else { ahead }, j.yoke_up) * self.count);
            if !hole(k) {
                let top = (1..n).map(|m| (k + m * step) % n).find(|i| is_corner(line, *i));
                top.into_iter().for_each(|k| to.offer(k, Vec2::new(ahead, up) * self.count));
            }
        }
        let known = to.clone();
        (0..line.nodes.len()).for_each(|k| to.offer(k, known.between(line, k)));
        let goal = to.placed(self.yoke_forward(y));
        let neck = |s: &Seam| !y.shoulder.contains(&s.from) && !y.main.contains(&s.from);
        let way = |s: &Seam| -> Way<'_> {
            let ends = (goal.get(s.from).copied().unwrap_or_default(), goal.get(s.to).copied().unwrap_or_default());
            if neck(s) { axes(line, s, ends) } else { Box::new(|_, _| Vec2::ZERO) }
        };
        warped(line, &goal, &way)
    }
}
