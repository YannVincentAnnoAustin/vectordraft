//! Collars and stands by the table: longer at the centre of the back and at the front, in the shape they have.

use kurbo::{Point, Vec2};

use super::super::anatomy::{at, is_straight, long};
use super::super::follow::Strip;
use super::super::plan::Plan;
use super::super::rule::{follows, legs};
use super::super::solve::{Moving, Row, Rules, Unknowns, growth, settle};
use super::Sheet;
use crate::shape::Line;

/// Of a collar on another one this share, from the centre of the back on, gets longer.
const BACK: f64 = 0.4;

impl Sheet<'_> {
    pub fn strips(&self, new: &mut [Line]) {
        for s in &self.plan.strips {
            let by = -growth(Plan::strip(s).get(1..).unwrap_or_default(), self.lines, new);
            if let Some(line) = self.collar(s, by) {
                self.fitted(s, by, line, new);
            } else {
                follows(self.plan, s.piece, &s.main, by, &[], self.lines, new);
            }
        }
    }

    /// The collar `s` when its seam grows by `by`; none for what is no collar.
    fn collar(&self, s: &Strip, by: f64) -> Option<Line> {
        let (line, plan) = (self.line(s.piece), self.plan);
        let part = plan.parts.get(s.piece)?;
        let whole = long(line, &s.main);
        // What of the seam it is sewn to belongs to the back.
        let neck = |i: usize, segs: &[usize]| {
            let body = plan.parts.get(i).filter(|_| self.chain.link(i).is_some());
            body.is_some_and(|p| p.segs(&p.top).iter().any(|k| segs.contains(k))) || plan.yokes.iter().any(|y| y.piece == i)
        };
        let is_front = |i: usize| self.chain.is_front(i) || plan.yokes.iter().any(|y| y.piece == i && self.chain.is_front(y.on.0));
        let necks: Vec<_> = s.on.iter().filter(|(_, i, segs)| neck(*i, segs)).collect();
        let (back, share) = if necks.is_empty() {
            // It sits on another collar.
            s.on.iter().find(|(_, i, _)| plan.strips.iter().any(|o| o.piece == *i && o.on.iter().any(|(_, k, segs)| neck(*k, segs))))?;
            (by, BACK)
        } else {
            let sum =
                |front: bool| necks.iter().filter(|(_, i, _)| is_front(*i) == front).map(|(k, i, segs)| k * long(self.line(*i), segs)).sum::<f64>();
            let (own, other) = (sum(false), sum(true));
            if own < 1.0 || other < 1.0 {
                return None;
            }
            let times = necks.iter().map(|(k, ..)| *k).fold(1.0, f64::max);
            (times * self.times(self.jumps.collar_back), own / (own + other))
        };
        // The centre of the back: a straight end square on the seam, or the middle of a whole collar.
        let (first, last) = (*s.main.first()?, *s.main.last()? + 1);
        let n = line.nodes.len().max(1);
        let square = |k: usize, along: Vec2| {
            part.edges.iter().filter(|e| (e.from == k % n || e.to == k % n) && !e.segs.iter().any(|q| s.main.contains(q))).any(|e| {
                let v = at(line, e.to) - at(line, e.from);
                v.dot(along).abs() < 0.03 * v.hypot() * along.hypot() && is_straight(line, &e.segs)
            })
        };
        let run = Run::of(line, &s.main);
        let (at_start, at_end) = (square(first, run.toward(0.0)), square(last, run.toward(whole)));
        let centre = match (at_start, at_end) {
            (true, false) => 0.0,
            (false, true) => whole,
            _ if s.on.iter().any(|(k, ..)| *k > 1.5) => 0.5 * whole,
            _ => return None,
        };
        let half = centre.max(whole - centre);
        let (near, sides) = (share * half, whole / half);
        let (back, front) = (back / sides, (by - back) / sides);
        let grows = |from_centre: f64| {
            let r = from_centre.abs();
            let own = back * (r / near).min(1.0) + front * ((r - near) / (half - near).max(1e-6)).max(0.0);
            own * from_centre.signum()
        };
        Some(run.stretched(line, &|along| grows(along - centre)))
    }

    /// `line` as the new shape of the strip `s`, whose seam then gets its length exactly.
    fn fitted(&self, s: &Strip, by: f64, line: Line, new: &mut [Line]) {
        let i = s.piece;
        let drawn = self.line(i);
        let Some(part) = self.plan.parts.get(i) else { return };
        if let Some(l) = new.get_mut(i) {
            *l = line;
        }
        let now = new.to_vec();
        let Some(line) = now.get(i) else { return };
        let mut unknowns = Unknowns::default();
        let rules = Rules {
            by: vec![Vec2::ZERO; line.nodes.len()],
            ease: vec![Vec2::new(0.02, 0.02); line.nodes.len()],
            own: vec![],
            depth: part.edges.iter().map(|e| (e.from, 0.1)).collect(),
            tied: vec![],
        };
        let moving = [Moving::new(i, line, drawn, &rules, &mut unknowns)];
        let mut rows = vec![self.missing(&Row::Length(vec![(1.0, i, s.main.clone())], by), &now)];
        rows.extend(legs(self.plan, i).iter().map(|r| self.missing(r, &now)));
        settle(&moving, &unknowns, &rows, &now, new);
    }
}

/// A seam by places on it, close to each other.
struct Run {
    /// How far along, where, and which way it goes.
    at: Vec<(f64, Point, Vec2)>,
}

impl Run {
    fn of(line: &Line, segs: &[usize]) -> Self {
        const PLACES: u32 = 24;
        let mut places: Vec<Point> = vec![];
        for c in segs.iter().filter_map(|s| line.segment(*s)) {
            places.extend((0..PLACES).map(|k| kurbo::ParamCurve::eval(&c, f64::from(k) / f64::from(PLACES))));
        }
        places.extend(segs.last().map(|s| at(line, s + 1)));
        let mut along = 0.0;
        let mut out: Vec<(f64, Point, Vec2)> = vec![];
        for (p, q) in places.iter().zip(places.iter().skip(1)) {
            let v = *q - *p;
            out.push((along, *p, v / v.hypot().max(1e-9)));
            along += v.hypot();
        }
        if let (Some(p), Some((_, _, v))) = (places.last(), out.last().copied()) {
            out.push((along, *p, v));
        }
        // The chords are a little shorter than the curves between them.
        let whole = long(line, segs);
        out.iter_mut().for_each(|(l, ..)| *l *= whole / along.max(1e-9));
        Self { at: out }
    }

    fn toward(&self, along: f64) -> Vec2 {
        self.at.iter().rfind(|(l, ..)| *l <= along + 1e-9).map_or(Vec2::new(1.0, 0.0), |(_, _, v)| *v)
    }

    /// How far along the place is that is nearest to `p`.
    fn foot(&self, p: Point) -> f64 {
        let mut best = (f64::MAX, 0.0);
        for ((l, a, _), (m, b, _)) in self.at.iter().zip(self.at.iter().skip(1)) {
            let v = *b - *a;
            let t = ((p - *a).dot(v) / v.hypot2().max(1e-12)).clamp(0.0, 1.0);
            let far = p.distance(a.lerp(*b, t));
            if far < best.0 {
                best = (far, l + (m - l) * t);
            }
        }
        best.1
    }

    /// `line` with the ground beside the seam pulled apart along it: a place `s` along goes on by `grows(s)`. The seam
    /// keeps its directions everywhere, so it keeps its shape.
    fn stretched(&self, line: &Line, grows: &dyn Fn(f64) -> f64) -> Line {
        let mut sum = Vec2::ZERO;
        let mut moved: Vec<(f64, Vec2)> = vec![];
        for ((l, _, v), next) in self.at.iter().zip(self.at.iter().skip(1).map(|(l, ..)| *l).chain([f64::NAN])) {
            moved.push((*l, sum));
            if next.is_finite() {
                sum += *v * (grows(next) - grows(*l));
            }
        }
        // Nothing moves where nothing grows: at the centre.
        let still = moved.iter().min_by(|a, b| grows(a.0).abs().total_cmp(&grows(b.0).abs())).map_or(Vec2::ZERO, |(_, v)| *v);
        let by = |along: f64| {
            let k = moved.iter().rposition(|(l, _)| *l <= along).unwrap_or(0);
            match (moved.get(k), moved.get(k + 1)) {
                (Some((a, v)), Some((b, w))) => v.lerp(*w, (along - a) / (b - a).max(1e-12)) - still,
                (Some((_, v)), None) => *v - still,
                _ => Vec2::ZERO,
            }
        };
        let feet: Vec<f64> = line.nodes.iter().map(|n| self.foot(n.p)).collect();
        let n = line.nodes.len().max(1);
        let foot = |k: usize| feet.get(k % n).copied().unwrap_or(0.0);
        // How much a handle grows: as the stretch between its point and the next one does.
        let speed = |a: f64, b: f64| if (b - a).abs() < 0.05 { 0.0 } else { (grows(b) - grows(a)) / (b - a) };
        let mut out = line.clone();
        for (k, o) in out.nodes.iter_mut().enumerate() {
            let old = *o;
            let here = foot(k);
            let to = old.p + by(here);
            let way = self.toward(here);
            let handle = |h: Point, other: f64| {
                if h == old.p {
                    to
                } else {
                    let v = h - old.p;
                    to + v + way * (v.dot(way) * speed(here, other))
                }
            };
            (o.p, o.h_in, o.h_out) = (to, handle(old.h_in, foot(k + n - 1)), handle(old.h_out, foot(k + 1)));
        }
        out
    }
}
