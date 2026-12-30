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
    let pieces = all.iter().map(|(p, _)| Given { piece: (*p).clone(), notches: vec![], up: None }).collect();
    Input { pieces, taken: all.iter().enumerate().flat_map(click).collect() }
}

/// The place `at` on or near piece `piece`.
#[allow(dead_code)]
pub fn place(piece: usize, at: (f64, f64)) -> Taken {
    Taken { piece, seam: 0, at: Point::from(at), line: None }
}

/// Front trousers, the side on the left and the centre on the right, with a notch dart at the crease and two
/// level lines, at the seat and at the knee.
#[allow(dead_code)]
pub fn front_trousers() -> Piece {
    Piece {
        outline: Line {
            nodes: vec![
                node((-11.0, 0.0), (-11.8, 6.0), (-11.0, 0.0)),
                Node::corner((-1.2, 0.4)),
                Node::corner((0.0, 9.0)),
                Node::corner((1.2, 0.4)),
                Node::corner((10.2, 1.0)),
                node((11.0, 18.0), (11.0, 18.0), (11.2, 22.5)),
                node((16.0, 26.5), (13.0, 26.0), (13.0, 38.0)),
                node((11.5, 60.0), (11.5, 52.0), (11.5, 60.0)),
                Node::corner((10.5, 104.0)),
                Node::corner((-10.5, 104.0)),
                node((-11.5, 60.0), (-11.5, 60.0), (-12.0, 45.0)),
                node((-12.5, 18.0), (-13.0, 32.0), (-12.3, 12.0)),
            ],
            closed: true,
        },
        inner: vec![Line::polyline([(-12.5, 18.0), (11.0, 18.0)]), Line::polyline([(-11.5, 60.0), (11.5, 60.0)])],
    }
}

/// The back that goes with [`front_trousers`].
#[allow(dead_code)]
pub fn back_trousers() -> Piece {
    Piece {
        outline: Line {
            nodes: vec![
                node((-12.0, -0.5), (-13.0, 6.0), (-12.0, -0.5)),
                Node::corner((-2.6, -1.5)),
                Node::corner((-0.5, 11.0)),
                Node::corner((0.9, -1.8)),
                Node::corner((7.5, -2.6)),
                node((11.5, 18.0), (11.5, 18.0), (12.6, 23.5)),
                node((21.0, 27.3), (16.5, 27.2), (15.5, 38.0)),
                node((13.0, 60.0), (13.2, 52.0), (13.0, 60.0)),
                Node::corner((12.0, 104.0)),
                Node::corner((-12.0, 104.0)),
                node((-13.0, 60.0), (-13.0, 60.0), (-13.6, 45.0)),
                node((-14.0, 18.0), (-14.6, 32.0), (-13.8, 12.0)),
            ],
            closed: true,
        },
        inner: vec![Line::polyline([(-14.0, 18.0), (11.5, 18.0)]), Line::polyline([(-13.0, 60.0), (13.0, 60.0)])],
    }
}

/// `p` with its first dart drawn as a line instead of cut out.
#[allow(dead_code)]
pub fn dart_drawn(mut p: Piece) -> Piece {
    let dart: Vec<Node> = p.outline.nodes.get(1..4).map(<[_]>::to_vec).unwrap_or_default();
    p.outline.nodes.remove(2);
    p.inner.push(Line { nodes: dart, closed: false });
    p
}

/// The seam that ends or begins near both places.
#[allow(dead_code)]
pub fn seam_between(p: &Piece, a: (f64, f64), b: (f64, f64)) -> usize {
    let at = |i: usize| p.outline.nodes[i].p;
    let far = |s: &schnitt_kern::measure::Seam| {
        let (from, to) = (at(s.from), at(s.to));
        let of = |a: Point, b: Point| from.distance(a) + to.distance(b);
        of(a.into(), b.into()).min(of(b.into(), a.into()))
    };
    let all = seams(&p.outline);
    (0..all.len()).min_by(|x, y| far(&all[*x]).total_cmp(&far(&all[*y]))).unwrap()
}

#[allow(dead_code)]
fn diamond(all: [(f64, f64); 4]) -> Line {
    Line { nodes: all.map(Node::corner).to_vec(), closed: true }
}

/// The front of an overall: the centre on the left, a dart from the shoulder to the bust and one at the waist.
#[allow(dead_code)]
pub fn overall_front() -> Piece {
    let nodes = vec![
        node((0.0, 0.0), (0.0, 0.0), (4.2, 0.0)),
        node((6.5, -6.7), (6.1, -2.8), (6.5, -6.7)),
        Node::corner((9.0, -5.7)),
        Node::corner((9.0, 19.7)),
        Node::corner((15.1, -4.96)),
        node((23.9, 1.0), (23.9, 1.0), (20.3, 6.0)),
        node((23.7, 17.4), (18.6, 17.0), (23.7, 17.4)),
        node((22.8, 35.9), (22.9, 30.0), (22.6, 42.0)),
        node((23.7, 56.3), (23.6, 50.0), (23.9, 68.0)),
        node((20.0, 95.3), (21.0, 84.0), (18.4, 113.0)),
        Node::corner((18.0, 135.5)),
        Node::corner((-0.4, 135.5)),
        node((-2.2, 95.3), (-0.6, 113.0), (-3.2, 84.0)),
        node((-5.3, 66.5), (-5.3, 66.5), (-2.2, 66.0)),
        Node::corner((0.0, 56.3)),
    ];
    let mut outline = Line { nodes, closed: true };
    if let Some(n) = outline.nodes.last_mut() {
        n.h_in = Point::new(0.0, 60.5);
    }
    let inner = vec![diamond([(9.0, 19.7), (10.1, 37.5), (9.0, 48.3), (7.9, 37.5)]), Line::polyline([(-0.0, 56.3), (23.7, 56.3)])];
    Piece { outline, inner }
}

/// The back for [`overall_front`]: a dart in the shoulder, and one at the waist.
#[allow(dead_code)]
pub fn overall_back() -> Piece {
    let nodes = vec![
        node((0.0, 0.0), (0.0, 0.0), (3.6, 0.8)),
        node((7.6, -1.5), (6.9, 0.4), (7.6, -1.5)),
        Node::corner((11.3, 0.5)),
        Node::corner((9.9, 9.1)),
        Node::corner((12.8, 0.885)),
        node((20.5, 6.3), (20.5, 6.3), (15.6, 14.0)),
        node((21.1, 25.1), (15.6, 23.6), (21.1, 25.1)),
        node((16.9, 43.0), (17.7, 37.0), (16.2, 49.0)),
        node((15.5, 63.5), (15.5, 56.0), (15.5, 75.0)),
        node((9.4, 102.4), (11.0, 90.0), (7.6, 120.0)),
        Node::corner((7.5, 142.6)),
        Node::corner((-14.9, 142.6)),
        node((-16.8, 102.4), (-15.1, 120.0), (-19.0, 88.0)),
        node((-24.0, 75.2), (-24.0, 75.2), (-17.0, 75.6)),
        node((-9.8, 58.9), (-11.4, 69.0), (-9.8, 58.9)),
    ];
    let inner = vec![diamond([(6.9, 27.0), (5.9, 42.2), (2.5, 57.0), (3.0, 41.7)])];
    Piece { outline: Line { nodes, closed: true }, inner }
}
