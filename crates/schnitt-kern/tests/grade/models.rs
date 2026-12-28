//! Invented models: pieces that are sewn together, some of them cut apart with the tools of the program.

use kurbo::Affine;
use schnitt_kern::collar::{self, Half, Settings, collar};
use schnitt_kern::measure::{seam_line, seams};
use schnitt_kern::shape::backwards;
use schnitt_kern::sleeve::{Measures, sleeve};
use schnitt_kern::split::split;
use schnitt_kern::{Line, Node, Piece};

fn node(p: (f64, f64), h_in: (f64, f64), h_out: (f64, f64)) -> Node {
    Node::new(p, h_in, h_out)
}

pub fn piece(nodes: Vec<Node>) -> Piece {
    Piece { outline: Line { nodes, closed: true }, inner: vec![] }
}

pub fn moved(p: &Piece, by: Affine) -> Piece {
    Piece { outline: p.outline.turned(by), inner: p.inner.iter().map(|l| l.turned(by)).collect() }
}

pub fn turned_around(p: &Piece) -> Piece {
    Piece { outline: backwards(&p.outline), inner: p.inner.clone() }
}

/// Half a front to the waist with a dart there, a waist line and a pocket; its centre is on the left.
pub fn front() -> Piece {
    let mut p = piece(vec![
        node((0.0, 8.0), (0.0, 8.0), (4.5, 8.0)),
        node((7.0, 0.0), (6.6, 5.0), (7.0, 0.0)),
        node((19.0, 4.0), (19.0, 4.0), (16.0, 11.0)),
        node((23.5, 21.0), (17.0, 20.0), (23.5, 21.0)),
        Node::corner((22.0, 41.0)),
        Node::corner((12.0, 41.6)),
        Node::corner((10.5, 27.0)),
        Node::corner((9.0, 41.6)),
        Node::corner((0.0, 41.6)),
    ]);
    p.inner = vec![Line::polyline([(0.0, 25.0), (23.2, 25.0)]), Line::polygon([(4.0, 14.0), (9.0, 14.0), (9.0, 19.0), (4.0, 19.0)])];
    p
}

/// Half a back to the waist; its centre is on the left. The shoulder is 0.4 longer than the front's.
pub fn back() -> Piece {
    piece(vec![
        node((0.0, 1.8), (0.0, 1.8), (4.0, 1.8)),
        node((7.2, 0.0), (6.6, 1.6), (7.2, 0.0)),
        node((19.7, 3.6), (19.7, 3.6), (17.0, 10.0)),
        node((22.5, 20.9), (18.0, 20.0), (22.5, 20.9)),
        Node::corner((20.6, 40.87)),
        Node::corner((0.0, 41.4)),
    ])
}

pub fn neck(p: &Piece) -> usize {
    seams(&p.outline).iter().position(|s| s.from == 0).unwrap()
}

/// The sleeve for the armholes of [`front`] and [`back`], from the program.
pub fn arm() -> Piece {
    let hole = |p: Piece| seam_line(&p.outline, &seams(&p.outline)[2]);
    sleeve(&hole(front()), &hole(back()), &Measures::default()).unwrap().piece
}

/// Pieces of a collar for them, from the program.
pub fn neckwear(kind: collar::Kind) -> Vec<Piece> {
    let (f, b) = (front(), back());
    let made = collar(Half { piece: &f, neck: neck(&f) }, Half { piece: &b, neck: neck(&b) }, &Settings::of(kind)).unwrap();
    made.parts.into_iter().map(|p| Piece { outline: p.outline, inner: vec![] }).collect()
}

/// `p` cut apart along a line whose ends go to the nearest places of its edge.
pub fn cut(p: &Piece, line: &Line) -> [Piece; 2] {
    let mut line = line.clone();
    let last = line.nodes.len() - 1;
    for i in [0, last] {
        let n = line.nodes[i];
        let by = p.outline.nearest(n.p).unwrap().p - n.p;
        line.nodes[i] = Node::new(n.p + by, n.h_in + by, n.h_out + by);
    }
    split(p, &line, 0.5).unwrap().map(|h| h.piece)
}

/// A dividing seam from the armhole or the shoulder down to the waist, as a soft curve.
pub fn princess(from: (f64, f64)) -> Line {
    let nodes = vec![
        node(from, from, (from.0 - 4.0, from.1 + 5.0)),
        node((8.0, 25.0), (8.0, 18.0), (8.0, 31.0)),
        node((7.0, 41.3), (7.0, 38.0), (7.0, 41.3)),
    ];
    Line { nodes, closed: false }
}

/// Half a skirt, its centre on the left: `waist` wide, with a dart, and 60 long.
pub fn skirt(waist: f64, dart: f64, down: f64) -> Piece {
    let side = waist + dart;
    let (middle, at) = (0.5 * waist, 0.6 * down);
    let mut nodes = vec![node((0.0, down), (0.0, down), (3.0, down))];
    if dart > 0.0 {
        nodes.push(node((middle, at), (middle - 2.0, at + 0.2 * down), (middle, at)));
        nodes.extend([Node::corner((middle + 0.5 * dart, 11.0)), Node::corner((middle + dart, at))]);
    }
    nodes.extend([
        node((side, -0.5), (side, -0.5), (side + 1.6, 7.0)),
        node((side + 2.6, 20.0), (side + 2.4, 13.0), (side + 2.6, 30.0)),
        Node::corner((side + 3.0, 60.0)),
        Node::corner((0.0, 60.0)),
    ]);
    piece(nodes)
}

/// One leg of trousers in two parts, both with their outer side on the right.
pub fn legs() -> [Piece; 2] {
    let f = piece(vec![
        Node::corner((5.0, 1.0)),
        Node::corner((24.0, 0.0)),
        node((26.5, 20.0), (26.0, 12.0), (26.8, 40.0)),
        Node::corner((23.5, 100.0)),
        Node::corner((4.5, 100.0)),
        node((0.0, 27.0), (3.0, 55.0), (3.5, 27.0)),
        node((4.6, 20.0), (4.4, 23.0), (4.6, 20.0)),
    ]);
    let b = piece(vec![
        Node::corner((10.0, -2.0)),
        Node::corner((29.5, 0.0)),
        node((32.0, 20.0), (31.5, 12.0), (32.3, 40.0)),
        Node::corner((29.0, 100.0)),
        Node::corner((8.0, 100.0)),
        node((0.0, 27.4), (5.0, 55.0), (6.0, 27.6)),
        node((8.0, 19.0), (7.6, 23.0), (8.0, 19.0)),
    ]);
    [f, b]
}

/// A sleeve in two parts for the armholes of [`front`] and [`back`]: the upper one with the cap, and the under one.
pub fn two_part_sleeve() -> [Piece; 2] {
    let upper = piece(vec![
        node((0.0, 15.0), (0.0, 15.0), (3.5, 12.0)),
        node((11.0, 0.0), (5.0, 0.0), (17.0, 0.0)),
        node((23.0, 11.0), (20.0, 6.0), (23.0, 11.0)),
        Node::corner((21.0, 57.0)),
        Node::corner((4.0, 58.0)),
    ]);
    let under = piece(vec![
        node((0.0, 15.0), (0.0, 15.0), (3.0, 19.0)),
        node((13.0, 11.0), (9.0, 18.0), (13.0, 11.0)),
        Node::corner((11.0, 57.0)),
        Node::corner((4.0, 58.0)),
    ]);
    [upper, under]
}

/// Front, back and sleeve with raglan seams, which are straight and end at the neck.
pub fn raglan() -> [Piece; 3] {
    let body = |neck: (f64, f64), deep: f64, side: f64| {
        piece(vec![
            node((0.0, deep), (0.0, deep), (0.7 * neck.0, deep)),
            node(neck, (neck.0 - 0.3, 0.5 * (deep + neck.1)), neck),
            Node::corner((side, 21.0)),
            Node::corner((side - 1.0, 60.0)),
            Node::corner((0.0, 60.0)),
        ])
    };
    let (f, b) = (body((6.0, 4.0), 8.0, 23.5), body((6.5, 0.8), 1.8, 22.8));
    let long = |p: &Piece| p.outline.nodes[1].p.distance(p.outline.nodes[2].p);
    let (one, two) = (long(&f), long(&b));
    let (left, right) = ((-17.0, 24.0), (17.0, 24.0));
    let up = |x: f64, l: f64| 24.0 - (l * l - x * x).sqrt();
    let sleeve = piece(vec![
        Node::corner(left),
        Node::corner((-3.0, up(14.0, one))),
        Node::corner((3.0, up(14.0, two))),
        Node::corner(right),
        Node::corner((12.0, 68.0)),
        Node::corner((-12.0, 68.0)),
    ]);
    [f, b, sleeve]
}

/// A long dress in two halves that is narrow at the waist; the side seam of the front has a dart.
pub fn dress() -> [Piece; 2] {
    let half = |deep: f64, side: f64, dart: f64| {
        let mut nodes = vec![
            node((0.0, deep), (0.0, deep), (4.5, deep)),
            node((7.0, 0.0), (6.6, 0.6 * deep), (7.0, 0.0)),
            node((19.0, 4.0), (19.0, 4.0), (16.0, 11.0)),
            node((side, 21.0), (side - 6.0, 20.0), (side, 21.0)),
        ];
        if dart > 0.0 {
            nodes.extend([Node::corner((side - 0.6, 26.0)), Node::corner((12.0, 25.5)), Node::corner((side - 0.6, 26.0 + dart))]);
        }
        nodes.extend([
            node((side - 3.5, 41.0 + dart), (side - 3.0, 35.0 + dart), (side - 4.0, 47.0 + dart)),
            node((side + 1.0, 62.0 + dart), (side + 0.6, 55.0 + dart), (side + 1.4, 70.0 + dart)),
            Node::corner((side + 3.0, 100.0 + dart)),
            Node::corner((0.0, 101.0 + dart)),
        ]);
        piece(nodes)
    };
    [half(8.0, 23.5, 2.5), half(1.8, 22.5, 0.0)]
}
