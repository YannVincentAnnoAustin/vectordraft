//! Which seams of the invented models are sewn together, told by places on them.

use kurbo::Point;
use schnitt_kern::collar::Kind;
use schnitt_kern::measure::{Seam, seam_line, seams};
use schnitt_kern::{Line, Piece};

use super::models::*;

/// Seams by the number of their piece and a place near their middle.
pub type Seams = Vec<(usize, (f64, f64))>;

pub struct Sewn {
    pub name: &'static str,
    pub pieces: Vec<Piece>,
    pub seams: Vec<(Seams, Seams)>,
}

/// The number of the seam of `p` that is nearest to `at`.
pub fn seam_at(p: &Piece, at: (f64, f64)) -> usize {
    let far = |s: &Seam| seam_line(&p.outline, s).nearest(Point::from(at)).unwrap().distance;
    let all = seams(&p.outline);
    (0..all.len()).min_by(|a, b| far(&all[*a]).total_cmp(&far(&all[*b]))).unwrap()
}

/// The seam that two parts of a piece that was cut have in common.
fn cut_seam(a: usize, b: usize, at: (f64, f64)) -> (Seams, Seams) {
    (vec![(a, at)], vec![(b, at)])
}

const FRONT_SIDE: (f64, f64) = (22.7, 31.0);
const BACK_SIDE: (f64, f64) = (21.5, 31.0);
const FRONT_SHOULDER: (f64, f64) = (13.0, 2.0);
const BACK_SHOULDER: (f64, f64) = (13.4, 1.8);
const FRONT_HOLE: (f64, f64) = (17.9, 12.0);
const BACK_HOLE: (f64, f64) = (18.0, 11.0);

/// Side, shoulder and neck of a front `f` and a back `b`.
fn bodice(f: usize, b: usize) -> Vec<(Seams, Seams)> {
    vec![(vec![(f, FRONT_SIDE)], vec![(b, BACK_SIDE)]), (vec![(f, FRONT_SHOULDER)], vec![(b, BACK_SHOULDER)])]
}

/// The top of a sleeve and its two sides.
fn places(p: &Piece) -> [(f64, f64); 3] {
    let n = &p.outline.nodes;
    let of = |by: fn(Point) -> f64| n.iter().map(|n| n.p).max_by(|a, b| by(*a).total_cmp(&by(*b))).unwrap();
    let (top, left, right) = (of(|p| -p.y), of(|p| -p.x), of(|p| p.x));
    [(top.x, top.y), (left.x + 0.5, left.y + 10.0), (right.x - 0.5, right.y + 10.0)]
}

pub fn all() -> Vec<Sewn> {
    let sleeve = arm();
    let [cap, inner, outer] = places(&sleeve);
    let set_in = |i: usize, holes: Seams| (vec![(i, cap)], holes);
    let closed = |i: usize| (vec![(i, inner)], vec![(i, outer)]);
    let mut out = vec![];

    let mut pieces = vec![front(), back(), sleeve.clone()];
    let mut seams = bodice(0, 1);
    seams.extend([set_in(2, vec![(0, FRONT_HOLE), (1, BACK_HOLE)]), closed(2)]);
    let collar = neckwear(Kind::StandStraight).remove(0);
    let low = collar.outline.nodes.iter().map(|n| n.p).max_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
    seams.push((vec![(3, (low.x + 0.1, low.y))], vec![(0, (5.0, 6.0)), (1, (4.0, 1.7))]));
    pieces.push(collar);
    out.push(Sewn { name: "sleeve and collar", pieces, seams });

    let [side_front, middle_front] = cut(&front(), &princess((18.0, 10.0)));
    let [side_back, middle_back] = cut(&back(), &princess((13.3, 1.7)));
    let seams = vec![
        cut_seam(0, 1, (8.0, 25.0)),
        cut_seam(2, 3, (8.0, 25.0)),
        (vec![(0, FRONT_SIDE)], vec![(2, BACK_SIDE)]),
        (vec![(1, FRONT_SHOULDER)], vec![(2, (16.0, 2.6)), (3, (10.0, 0.8))]),
        set_in(4, vec![(0, (19.0, 18.5)), (1, (18.2, 7.0)), (2, BACK_HOLE)]),
    ];
    out.push(Sewn { name: "dividing seams", pieces: vec![side_front, middle_front, side_back, middle_back, sleeve.clone()], seams });

    let mut seams = bodice(0, 1);
    seams.push((vec![(2, (24.6, 30.0))], vec![(3, (23.2, 30.0))]));
    seams.push((vec![(0, (4.0, 41.6)), (0, (17.0, 41.3)), (1, (10.0, 41.1))], vec![(2, (4.0, 1.0)), (2, (17.0, 0.0)), (3, (10.0, 0.0))]));
    out.push(Sewn { name: "bodice and skirt", pieces: vec![front(), back(), skirt(19.03, 3.0, 1.0), skirt(20.6, 0.0, 0.6)], seams });

    let [f, b] = legs();
    out.push(Sewn {
        name: "trousers",
        pieces: vec![f, b],
        seams: vec![(vec![(0, (25.5, 70.0))], vec![(1, (31.0, 70.0))]), (vec![(0, (3.0, 70.0))], vec![(1, (5.8, 70.0))])],
    });

    let [yoke, low] = cut(&back(), &Line::polyline([(0.0, 10.0), (17.5, 10.0)]));
    let seams = vec![
        (vec![(0, FRONT_SIDE)], vec![(1, BACK_SIDE)]),
        (vec![(0, FRONT_SHOULDER)], vec![(2, BACK_SHOULDER)]),
        cut_seam(1, 2, (9.0, 10.0)),
        set_in(3, vec![(0, FRONT_HOLE), (1, (18.2, 14.0)), (2, (18.2, 7.0))]),
    ];
    out.push(Sewn { name: "yoke", pieces: vec![front(), low, yoke, sleeve], seams });

    let [upper, under] = two_part_sleeve();
    let mut seams = bodice(0, 1);
    seams.extend([
        (vec![(2, (11.0, 0.0)), (3, (5.0, 17.0))], vec![(0, FRONT_HOLE), (1, BACK_HOLE)]),
        (vec![(2, (2.0, 36.0))], vec![(3, (2.0, 36.0))]),
        (vec![(2, (22.0, 34.0))], vec![(3, (12.0, 34.0))]),
    ]);
    out.push(Sewn { name: "sleeve in two parts", pieces: vec![front(), back(), upper, under], seams });

    let [f, b, s] = raglan();
    let seams = vec![
        (vec![(0, (23.0, 40.0))], vec![(1, (22.3, 40.0))]),
        (vec![(2, (-10.0, 14.0))], vec![(0, (14.8, 12.5))]),
        (vec![(2, (10.0, 13.0))], vec![(1, (14.7, 11.0))]),
        (vec![(2, (-14.5, 46.0))], vec![(2, (14.5, 46.0))]),
    ];
    out.push(Sewn { name: "raglan", pieces: vec![f, b, s], seams });

    let [f, b] = dress();
    let seams = vec![(vec![(0, (23.2, 23.0)), (0, (24.0, 65.0))], vec![(1, (22.8, 60.0))]), (vec![(0, FRONT_SHOULDER)], vec![(1, FRONT_SHOULDER)])];
    out.push(Sewn { name: "dress with a dart in its side", pieces: vec![f, b], seams });

    let [_, facing] = cut(&front(), &Line::polyline([(10.0, 1.0), (5.0, 41.6)]));
    let mut seams = bodice(0, 1);
    seams.extend([(vec![(2, (0.0, 25.0))], vec![(0, (0.0, 25.0))]), (vec![(2, (5.0, 6.0))], vec![(0, (5.0, 6.0))])]);
    out.push(Sewn { name: "facing", pieces: vec![front(), back(), facing], seams });
    out
}
