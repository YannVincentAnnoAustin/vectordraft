//! The shoulders and the armholes by the table. All moves are forwards and up.

use kurbo::Vec2;

use super::super::anatomy::{Hand, at, long};
use super::super::follow::Yoke;
use super::Sheet;
use super::chain::Link;
use super::warp::Smooth;
use crate::shape::Line;

/// The place beside the armhole is this share of its depth above the underarm.
pub(super) const NOTCH: f64 = 0.2;
/// Levels nearer to each other than this are one (cm).
pub(super) const APART: f64 = 1.5;

/// The shoulders of front and back differ less than this (cm).
const ALIKE: f64 = 4.0;

/// A stretch of a shoulder on one piece.
#[derive(Clone, Debug)]
struct Stretch {
    piece: usize,
    segs: Vec<usize>,
    /// The segments begin at the neck.
    from_neck: bool,
    /// How much of the shoulder lies before it, from the neck on (cm).
    before: f64,
}

/// The shoulder of the front or of the back, over all its parts.
#[derive(Clone, Debug, Default)]
pub(super) struct Shoulder {
    parts: Vec<Stretch>,
    total: f64,
    /// How its end at the neck and the one at the armhole move.
    neck: Vec2,
    pub end: Vec2,
    /// The height of the end at the armhole below the underarm.
    height: f64,
}

pub(super) fn chord(line: &Line, segs: &[usize]) -> Vec2 {
    match (segs.first(), segs.last()) {
        (Some(a), Some(b)) => at(line, *b + 1) - at(line, *a),
        _ => Vec2::ZERO,
    }
}

impl Shoulder {
    pub fn pairs(&self, other: &Self) -> bool {
        (self.total - other.total).abs() < ALIKE
    }

    /// The segments of piece `i` that belong to it.
    pub fn segs(&self, i: usize) -> Vec<usize> {
        self.parts.iter().filter(|p| p.piece == i).flat_map(|p| p.segs.iter().copied()).collect()
    }

    /// How each of its points on piece `i` moves.
    pub fn moves(&self, i: usize, line: &Line) -> Vec<(usize, Vec2)> {
        let n = line.nodes.len().max(1);
        let mut out = vec![];
        for p in self.parts.iter().filter(|p| p.piece == i) {
            let own = long(line, &p.segs);
            let mut along = 0.0;
            for s in &p.segs {
                for k in [*s, s + 1] {
                    let way = p.before + if p.from_neck { along } else { own - along };
                    out.push((k % n, self.neck.lerp(self.end, way / self.total.max(1e-9))));
                    along += if k == *s { long(line, &[*s]) } else { 0.0 };
                }
            }
        }
        out
    }
}

impl Sheet<'_> {
    /// The shoulder of the front or of the back. The front's end rises as that of the back does by `rise`.
    pub fn shoulder(&self, front: bool, rise: Option<f64>) -> Option<Shoulder> {
        let (plan, j) = (self.plan, &self.jumps);
        let mut links: Vec<&Link> = self.chain.links.iter().filter(|l| self.chain.is_front(l.piece) == front).collect();
        if !front {
            links.reverse();
        }
        let mut parts: Vec<(Stretch, f64)> = vec![];
        for l in links.into_iter().filter(|l| self.chain.panel != Some(l.piece)) {
            // They are told from the armhole on.
            let own = plan.roles.shoulders.iter().flat_map(|(_, all)| all).filter(|(i, _)| *i == l.piece).rev();
            let from_neck = l.inner(front) == Hand::Left;
            parts.extend(own.map(|(i, s)| (Stretch { piece: *i, segs: s.clone(), from_neck, before: 0.0 }, l.forward())));
        }
        for y in plan.yokes.iter().filter(|y| self.chain.is_front(y.on.0) == front) {
            parts.push((Stretch { piece: y.piece, segs: y.shoulder.clone(), from_neck: self.begins_at_neck(y), before: 0.0 }, self.yoke_forward(y)));
        }
        let (mut out, mut along) = (Shoulder::default(), Vec2::ZERO);
        for (mut p, ahead) in parts {
            let line = self.line(p.piece);
            let v = chord(line, &p.segs) * if p.from_neck { 1.0 } else { -1.0 };
            along += Vec2::new(v.x * ahead, -v.y);
            let end = if p.from_neck { p.segs.last().map(|s| s + 1) } else { p.segs.first().copied() };
            out.height = end.map_or(0.0, |k| at(line, k).y) - self.chain.levels(p.piece).0;
            p.before = out.total;
            out.total += long(line, &p.segs);
            out.parts.push(p);
        }
        if along.hypot() < 1.0 {
            return None;
        }
        // A yoke is drawn apart from its piece; the height of the end is told from the depth of the armhole then.
        if out.parts.iter().any(|p| self.chain.link(p.piece).is_none()) {
            out.height = along.y.abs() - self.chain.depth;
        }
        let longer = along.hypot() * (1.0 + self.times(j.shoulder) / out.total.max(1.0));
        let [ahead, up] = if front { j.neck } else { j.back_neck };
        out.neck = Vec2::new(ahead, up) * self.count;
        let to = match rise.filter(|_| front) {
            Some(rise) => {
                // From the new end at the neck to the height the other end gets, as long as it must be.
                let up = along.y + rise + self.times(j.shoulder_up) - out.neck.y;
                Vec2::new((longer * longer - up * up).max(0.0).sqrt().copysign(along.x), up)
            }
            None => along * (longer / along.hypot()),
        };
        out.end = out.neck + to - along;
        Some(out)
    }

    /// How the armhole of the front or of the back moves at a height below the underarm.
    pub fn armhole(&self, front: bool, shoulder: &Shoulder, y: f64) -> Vec2 {
        let j = &self.jumps;
        let half = self.half_panel();
        let ([chest, ..], [back, ..]) = (j.side, j.back_side);
        let [out, up] = j.back_notch;
        let (notch, side) = if front { (Vec2::new(-j.notch, 0.0), -chest - half) } else { (Vec2::new(out, up), back + half) };
        let all = [(0.0, Vec2::new(side, 0.0) * self.count), (shoulder.height, shoulder.end), (-NOTCH * self.chain.depth, notch * self.count)];
        let one = |of: fn(&Vec2) -> f64| Smooth::new(&all.iter().map(|(y, v)| (*y, of(v))).collect::<Vec<_>>(), APART).value(y);
        Vec2::new(one(|v| v.x), one(|v| v.y))
    }

    /// What front and back get each of the width of the armhole, where no panel takes it.
    pub fn half_panel(&self) -> f64 {
        if self.chain.panel.is_none() { 0.5 * self.jumps.panel } else { 0.0 }
    }

    /// Does the shoulder of the yoke run from the neck, in the order of its outline?
    fn begins_at_neck(&self, y: &Yoke) -> bool {
        let n = self.line(y.piece).nodes.len().max(1);
        !y.armhole.as_ref().and_then(|a| a.last()).zip(y.shoulder.first()).is_some_and(|(a, s)| (a + 1) % n == *s)
    }

    /// 1 when forwards is to the right on the yoke. Its armhole lies forwards on a back, and backwards on a front.
    pub fn yoke_forward(&self, y: &Yoke) -> f64 {
        let v = chord(self.line(y.piece), &y.shoulder).x * if self.begins_at_neck(y) { 1.0 } else { -1.0 };
        if (v > 0.0) == self.chain.is_front(y.on.0) { -1.0 } else { 1.0 }
    }
}
