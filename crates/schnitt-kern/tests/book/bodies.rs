//! Invented pieces that the functions are tried on, and how to click them.

use super::*;

fn node(p: (f64, f64), h_in: (f64, f64), h_out: (f64, f64)) -> Node {
    Node::new(p, h_in, h_out)
}

fn piece(nodes: Vec<Node>) -> Piece {
    Piece { outline: Line { nodes, closed: true }, inner: vec![] }
}

/// The seams of [`front`] and [`back`], in their order.
pub const NECK: usize = 0;
pub const SHOULDER: usize = 1;
#[allow(dead_code)]
pub const ARMHOLE: usize = 2;
#[allow(dead_code)]
pub const SIDE: usize = 3;
#[allow(dead_code)]
pub const HEM: usize = 4;
#[allow(dead_code)]
pub const CENTRE: usize = 5;

/// Half a front, its centre on the left.
pub fn front() -> Piece {
    piece(vec![
        node((0.0, 8.0), (0.0, 8.0), (4.5, 8.0)),
        node((7.0, 0.0), (6.6, 5.0), (7.0, 0.0)),
        node((19.0, 4.0), (19.0, 4.0), (16.0, 11.0)),
        node((23.0, 21.0), (17.0, 20.0), (23.0, 21.0)),
        Node::corner((22.0, 43.0)),
        Node::corner((0.0, 43.0)),
    ])
}

/// Half a back, its centre on the left.
pub fn back() -> Piece {
    piece(vec![
        node((0.0, 2.0), (0.0, 2.0), (4.0, 2.0)),
        node((7.0, 0.0), (6.4, 1.6), (7.0, 0.0)),
        node((19.0, 4.0), (19.0, 4.0), (16.5, 10.0)),
        node((23.0, 21.0), (18.0, 20.0), (23.0, 21.0)),
        Node::corner((22.0, 43.0)),
        Node::corner((0.0, 43.0)),
    ])
}

/// The given seams of the given pieces, each clicked in its middle, one ask after the other.
pub fn input(all: &[(&Piece, &[usize])]) -> Input {
    let click = |(piece, (p, picked)): (usize, &(&Piece, &[usize]))| {
        let of = seams(&p.outline);
        let one = |s: &usize| Taken { piece, seam: *s, at: schnitt_kern::measure::place_on(&p.outline, &of[*s], 0.5 * of[*s].length), line: None };
        picked.iter().map(one).map(|t| vec![t]).collect::<Vec<_>>()
    };
    let pieces = all.iter().map(|(p, _)| Given { piece: (*p).clone(), notches: vec![] }).collect();
    Input { pieces, taken: all.iter().enumerate().flat_map(click).collect() }
}

/// The place `at` on or near piece `piece`.
#[allow(dead_code)]
pub fn place(piece: usize, at: (f64, f64)) -> Taken {
    Taken { piece, seam: 0, at: Point::from(at), line: None }
}
