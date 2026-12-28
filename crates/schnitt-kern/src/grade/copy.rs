//! Pieces that lie on another piece, such as a facing: two of its edges that follow each other are edges of
//! that piece as well. They go wherever the ground below them goes.

use kurbo::{Affine, ParamCurve, Point, Vec2};

use super::Class;
use super::anatomy::{Anatomy, at, long};
use crate::shape::{Line, inside};

/// How well the edges lie on each other (cm).
const NEAR: f64 = 0.06;
/// How much smaller than the piece below it is.
const SMALLER: f64 = 0.6;

/// A piece that lies on another one.
#[derive(Clone, Debug)]
pub(super) struct Copied {
    pub on: usize,
    /// From its place to where it lies on the other piece.
    pub by: Affine,
    /// Its edges and those of the other piece they are the same as.
    pub same: Vec<(Vec<usize>, Vec<usize>)>,
}

pub(super) fn copies(lines: &[Line], parts: &[Anatomy], said: &[Option<Class>]) -> Vec<Option<Copied>> {
    let areas: Vec<f64> = lines.iter().map(|l| l.signed_area().abs()).collect();
    let one = |i: usize| {
        if said[i].is_some_and(|c| c != Class::Follows) {
            return None;
        }
        let small = |k: &usize| *k != i && (areas[i] < SMALLER * areas[*k] || said[i].is_some() && said[*k].is_none_or(|c| c != Class::Follows));
        (0..lines.len())
            .filter(small)
            .find_map(|k| lies_on((&lines[i], &parts[i]), (&lines[k], &parts[k])).map(|(by, same)| Copied { on: k, by, same }))
    };
    (0..lines.len()).map(one).collect()
}

type Same = Vec<(Vec<usize>, Vec<usize>)>;

fn lies_on(own: (&Line, &Anatomy), other: (&Line, &Anatomy)) -> Option<(Affine, Same)> {
    let (n, m) = (own.1.edges.len(), other.1.edges.len());
    if n < 3 || m < 3 {
        return None;
    }
    let lengths = |(line, part): (&Line, &Anatomy)| part.edges.iter().map(|e| long(line, &e.segs)).collect::<Vec<_>>();
    let (a, b) = (lengths(own), lengths(other));
    let equal = |x: f64, y: f64| x > 3.0 && (x - y).abs() < 0.5 * NEAR;
    for i in 0..n {
        let (k, l) = (i, (i + 1) % n);
        if a[k] + a[l] < 12.0 || own.1.turn(own.0, i) < 0.35 {
            continue;
        }
        for j in 0..m {
            let (p, q) = (j, (j + 1) % m);
            for over in [false, true] {
                let (p, q) = if over { (q, p) } else { (p, q) };
                if !(equal(a[k], b[p]) && equal(a[l], b[q])) {
                    continue;
                }
                let ends = |e: usize| (at(other.0, other.1.edges[e].from), at(other.0, other.1.edges[e].to));
                let (from, to) = if over { (ends(p).1, ends(q).0) } else { (ends(p).0, ends(q).1) };
                let (start, end) = (at(own.0, own.1.edges[k].from), at(own.0, own.1.edges[l].to));
                let Some(by) = laid(start, end, from, to, over) else { continue };
                if fits(own, other, by, &[(k, p), (l, q)]) {
                    let segs = |x: usize, y: usize| (own.1.edges[x].segs.clone(), other.1.edges[y].segs.clone());
                    return Some((by, vec![segs(k, p), segs(l, q)]));
                }
            }
        }
    }
    None
}

/// The way that takes `a` to `c` and the direction to `b` to the one to `d`, turned over when `over`.
fn laid(a: Point, b: Point, c: Point, d: Point, over: bool) -> Option<Affine> {
    let (v, w): (Vec2, Vec2) = (b - a, d - c);
    if v.hypot() < 1.0 || (v.hypot() - w.hypot()).abs() > NEAR {
        return None;
    }
    let flip = if over { Affine::FLIP_Y } else { Affine::IDENTITY };
    let u = if over { Vec2::new(v.x, -v.y) } else { v };
    Some(Affine::translate(c.to_vec2()) * Affine::rotate(w.atan2() - u.atan2()) * flip * Affine::translate(-a.to_vec2()))
}

fn fits(own: (&Line, &Anatomy), other: (&Line, &Anatomy), by: Affine, same: &[(usize, usize)]) -> bool {
    let places = |segs: &[usize]| -> Vec<Point> {
        segs.iter().filter_map(|s| own.0.segment(*s)).flat_map(|c| (0..=4).map(move |k| by * c.eval(f64::from(k) / 4.0))).collect()
    };
    let on = |(k, p): &(usize, usize)| {
        let edge = Line {
            nodes: other.1.edges[*p]
                .segs
                .iter()
                .chain(other.1.edges[*p].segs.last().map(|s| s + 1).as_ref())
                .filter_map(|s| other.0.nodes.get(s % other.0.nodes.len()).copied())
                .collect(),
            closed: false,
        };
        places(&own.1.edges[*k].segs).iter().all(|p| edge.nearest(*p).is_some_and(|n| n.distance < NEAR))
    };
    if !same.iter().all(on) {
        return false;
    }
    let ground = other.0.to_path();
    let all: Vec<Point> = places(&(0..own.0.segments()).collect::<Vec<_>>());
    let lies = |p: &&Point| inside(&ground, **p) || other.0.nearest(**p).is_some_and(|n| n.distance < 0.3);
    10 * all.iter().filter(lies).count() >= 8 * all.len()
}
