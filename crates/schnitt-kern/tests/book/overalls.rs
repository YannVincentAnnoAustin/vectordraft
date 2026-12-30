//! An invented overall: half its front and half its back, each in one piece.

use kurbo::Point;
use schnitt_kern::{Line, Node, Piece};

fn node(p: (f64, f64), h_in: (f64, f64), h_out: (f64, f64)) -> Node {
    Node::new(p, h_in, h_out)
}

fn diamond(all: [(f64, f64); 4]) -> Line {
    Line { nodes: all.map(Node::corner).to_vec(), closed: true }
}

/// The front of an overall: the centre on the left, a dart from the shoulder to the bust and one at the waist.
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
