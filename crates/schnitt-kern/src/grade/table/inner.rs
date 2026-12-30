//! What is drawn on a piece goes along: darts and pockets by their steps, everything else with the outline.

use kurbo::{Affine, Point, Vec2};

use super::super::anatomy::at;
use super::Sheet;
use super::ground::share;
use crate::measure::length;
use crate::shape::{Line, Node};

/// Lines that reach so near to the edge belong to it (cm).
const TOUCHES: f64 = 0.3;
/// Shorter lines beside the edge of the front are buttonholes (cm).
const SIGN: f64 = 4.0;
/// So near to the centre, as a share of the width, lies what belongs to it.
const EDGE: f64 = 0.2;

impl Sheet<'_> {
    /// The lines on piece `i`, whose outline becomes `new`.
    pub fn inner(&self, i: usize, lines: &[Line], new: &Line) -> Vec<Line> {
        let field = self.ground(i, new);
        let own = |l: &Line| self.marked(i, l, new).unwrap_or_else(|| field.line(l, true));
        lines.iter().map(own).collect()
    }

    /// A dart, a pocket or a buttonhole on a front or a back.
    fn marked(&self, i: usize, l: &Line, new: &Line) -> Option<Line> {
        let link = self.chain.link(i).filter(|_| self.chain.panel != Some(i))?;
        let (line, part, j) = (self.line(i), self.plan.parts.get(i)?, &self.jumps);
        if l.nodes.iter().any(|n| line.nearest(n.p).is_none_or(|p| p.distance < TOUCHES)) {
            return None;
        }
        let front = self.chain.is_front(i);
        let (_, waist) = self.chain.levels(i);
        let ys = || l.nodes.iter().map(|n| n.p.y);
        let (high, low) = (ys().fold(f64::MAX, f64::min), ys().fold(f64::MIN, f64::max));
        let middle = l.nodes.iter().fold(Vec2::ZERO, |sum, n| sum + n.p.to_vec2()) / l.nodes.len().max(1) as f64;
        let across = share(part, line, middle.to_point());
        let from_centre = if (link.forward() > 0.0) == front { 1.0 - across } else { across };
        let [ahead, tip] = if front { j.dart } else { j.back_dart };
        let ahead = link.forward() * self.times(ahead);
        if from_centre < EDGE && front {
            if length(l) > SIGN {
                return None;
            }
            // Buttonholes stay as far from the edge, and share the way between neck and hem as they did.
            let hand = link.hands.first()?;
            let (a, b) = part.ends(*hand)?;
            let place = |of: &Line, y: f64| part.x_at(of, *hand, y);
            let (a, b, c, d) = (at(line, a).y, at(line, b).y, at(new, a).y, at(new, b).y);
            let y = c + (middle.y - a) * (d - c) / (b - a).max(1e-6);
            return Some(l.turned(Affine::translate((place(new, y) - place(line, middle.y), y - middle.y))));
        }
        if high > waist - 2.0 || low < waist - 2.0 {
            // It lies on one side of the waist: a pocket.
            let up = if high > waist - 2.0 { j.waist_up } else { tip };
            return Some(l.turned(Affine::translate((ahead, -self.times(up)))));
        }
        // A dart over the waist. One that ends in a pocket cut in from the side stays there with its lower end.
        let cut = part
            .darts
            .iter()
            .any(|d| at(line, d.mouth[0]).y > waist && at(line, d.tip).y > waist && at(line, d.tip).distance(Point::new(middle.x, low)) < 5.0);
        let foot = if cut { 0.0 } else { j.waist_up };
        let up = |y: f64| {
            if y <= waist {
                let t = ((y - high) / (waist - high).max(1e-6)).clamp(0.0, 1.0);
                tip + (j.waist_up - tip) * t
            } else {
                let t = ((y - waist) / (low - waist).max(1e-6)).clamp(0.0, 1.0);
                j.waist_up + (foot - j.waist_up) * t
            }
        };
        let moved = |p: Point| p + Vec2::new(ahead, -self.times(up(p.y)));
        let one = |n: &Node| {
            let p = moved(n.p);
            let handle = |h: Point| if h == n.p { p } else { moved(h) };
            Node { p, h_in: handle(n.h_in), h_out: handle(n.h_out), ..*n }
        };
        Some(Line { nodes: l.nodes.iter().map(one).collect(), closed: l.closed })
    }
}
