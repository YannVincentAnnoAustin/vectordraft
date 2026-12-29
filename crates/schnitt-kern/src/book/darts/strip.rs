//! A seam that moves by not as much at both ends.

use kurbo::{Point, Vec2};

use crate::lay_on::run::{arrives, at, end, far_along, leaves, pulled, pulled_at_start, start};
use crate::measure::length;
use crate::shape::{Line, Node};
use crate::split::moved;

/// How a seam moves: in direction `n`, by `top` at its upper end and by `low` over the last `even` cm.
pub struct Slant {
    pub n: Vec2,
    pub up: Vec2,
    pub top: f64,
    pub low: f64,
    pub even: f64,
}

/// A seam moved by not as much at both ends.
pub fn slid(line: &Line, s: &Slant) -> Line {
    let mut line = line.clone();
    let whole = length(&line);
    let falls = line.nodes.first().zip(line.nodes.last()).is_some_and(|(a, b)| (b.p - a.p).dot(s.up) < 0.0);
    let long = (whole - s.even).max(0.1 * whole);
    if s.even > 0.0 && long < whole - 1e-6 {
        let p = at(&line, if falls { long } else { whole - long });
        if let Some(on) = p.and_then(|p| line.nearest(p)) {
            line.insert(on.seg, on.t);
        }
    }
    let old = line.clone();
    for n in &mut line.nodes {
        let cm = far_along(&old, n.p);
        let share = (if falls { cm } else { whole - cm } / long).min(1.0);
        *n = moved(*n, n.p + s.n * (s.top + (s.low - s.top) * share));
    }
    line
}

/// `outline` and the seam `edge` on it, whose lower end is drawn along the seam until it is `whole` long.
pub fn evened(outline: &mut Line, edge: &mut Line, up: Vec2, whole: f64) {
    for _ in 0..3 {
        let off = whole - length(edge);
        let falls = (end(edge) - start(edge)).dot(up) < 0.0;
        let new = if falls { pulled(edge, arrives(edge) * off) } else { pulled_at_start(edge, leaves(edge) * -off) };
        for (old, to) in edge.nodes.iter().zip(&new.nodes) {
            let near = |a: Point, b: Point| a.distance(b) < 1e-3;
            let goes = |h: Point| match h {
                h if near(h, old.p) => to.p,
                h if near(h, old.h_in) => to.h_in,
                h if near(h, old.h_out) => to.h_out,
                h => h + (to.p - old.p),
            };
            for n in outline.nodes.iter_mut().filter(|n| near(n.p, old.p)) {
                *n = Node { p: to.p, h_in: goes(n.h_in), h_out: goes(n.h_out), ..*n };
            }
        }
        *edge = new;
    }
}
