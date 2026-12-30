//! Invented pieces of a man's jacket, waistcoat and shirt.

use schnitt_kern::measure::seams;
use schnitt_kern::{Line, Node, Piece};

fn node(p: (f64, f64), h_in: (f64, f64), h_out: (f64, f64)) -> Node {
    Node::new(p, h_in, h_out)
}

fn piece(nodes: Vec<Node>, inner: Vec<Line>) -> Piece {
    Piece { outline: Line { nodes, closed: true }, inner }
}

fn c(x: f64, y: f64) -> Node {
    Node::corner((x, y))
}

/// `p` with the lower end of its seams `these`, which is the point `i`, lower or higher until they are `want` long.
fn fitted(mut p: Piece, these: &[usize], i: usize, want: f64) -> Piece {
    let long = |p: &Piece| -> f64 { these.iter().map(|k| seams(&p.outline)[*k].length).sum() };
    for _ in 0..60 {
        let by = want - long(&p);
        let n = &mut p.outline.nodes[i];
        (n.p.y, n.h_in.y, n.h_out.y) = (n.p.y + by, n.h_in.y + by, n.h_out.y + by);
    }
    p
}

/// The front of a jacket: neck 0, shoulder 1, armhole 2, then the side seam with the slit of the pocket in it, whose end
/// has the dart that is drawn.
pub fn jacket() -> Piece {
    let nodes = vec![
        node((2.0, 9.0), (2.0, 9.0), (7.0, 9.0)),
        node((12.0, 1.0), (11.5, 6.0), (12.0, 1.0)),
        node((25.0, 6.5), (25.0, 6.5), (22.5, 12.0)),
        node((20.5, 21.0), (20.5, 17.0), (20.5, 25.0)),
        node((24.0, 27.5), (21.5, 27.5), (24.0, 27.5)),
        node((22.6, 47.0), (22.6, 40.0), (22.6, 47.0)),
        c(23.0, 53.0),
        c(13.5, 54.5),
        c(21.8, 54.0),
        node((23.0, 80.0), (22.8, 65.0), (23.0, 80.0)),
        c(0.0, 80.5),
    ];
    piece(nodes, vec![Line::polygon([(12.4, 32.0), (11.8, 47.0), (21.8 - 92.25f64.sqrt(), 54.5), (13.5, 54.5), (13.5, 47.0)])])
}

/// The same for a big belly: the side seam is stepped where the pocket is, and the hem has a dart.
pub fn belly() -> Piece {
    let nodes = vec![
        node((3.0, 7.0), (3.0, 7.0), (8.0, 7.0)),
        node((13.0, 0.5), (12.5, 5.0), (13.0, 0.5)),
        node((26.0, 7.5), (26.0, 7.5), (23.0, 13.0)),
        node((20.5, 21.0), (20.5, 17.0), (20.5, 25.0)),
        node((24.0, 28.0), (21.5, 28.0), (24.0, 28.0)),
        node((22.4, 53.0), (22.4, 40.0), (22.4, 53.0)),
        c(21.2, 53.1),
        node((22.5, 78.0), (22.3, 65.0), (22.5, 78.0)),
        c(11.6, 79.2),
        c(10.4, 53.7),
        c(8.0, 79.1),
        c(-5.0, 78.0),
        c(-2.0, 47.0),
    ];
    let slit = Line::polyline([(10.4, 53.7), (21.2, 53.1)]);
    piece(nodes, vec![slit, Line::polygon([(12.4, 32.0), (10.6, 47.0), (10.4, 53.7), (11.6, 53.6), (12.0, 47.0)])])
}

/// The side piece: armhole 0, seam to the front 1, hem 2, seam to the back 3.
pub fn panel_of(front: &Piece) -> Piece {
    let nodes = vec![
        node((30.0, 21.5), (30.0, 21.5), (33.0, 27.0)),
        node((42.0, 27.5), (37.0, 27.8), (42.0, 27.5)),
        node((43.4, 47.0), (43.4, 40.0), (43.4, 54.0)),
        node((42.4, 79.03), (42.6, 66.0), (42.4, 79.03)),
        c(29.0, 79.0),
        node((30.6, 47.0), (30.6, 54.0), (30.6, 40.0)),
    ];
    let p = piece(nodes, vec![Line::polyline([(30.6, 47.0), (43.4, 47.0)])]);
    let side = seams(&front.outline);
    let back = seams(&back().outline)[3].length;
    fitted(fitted(p, &[1], 3, side[3].length + side.iter().skip(5).find(|s| s.length > 20.0).unwrap().length), &[3], 4, back)
}

/// Half the back between two side pieces, its centre a seam on the left.
pub fn back() -> Piece {
    let nodes = vec![
        node((0.0, 2.0), (0.0, 2.0), (5.0, 2.0)),
        node((8.5, 0.0), (7.5, 1.6), (8.5, 0.0)),
        node((23.5, 5.0), (23.5, 5.0), (22.0, 13.0)),
        node((22.5, 21.5), (22.3, 17.0), (22.5, 21.5)),
        node((20.0, 47.0), (20.0, 40.0), (20.0, 54.0)),
        c(22.0, 79.05),
        c(4.0, 79.5),
        c(3.4, 47.0),
        node((0.4, 14.0), (0.9, 30.0), (0.0, 10.0)),
    ];
    piece(nodes, vec![Line::polyline([(3.4, 47.0), (20.0, 47.0)])])
}

/// The same with a straight centre that is not parallel to the side seam: seen upside down along it, the side seam falls
/// as a very steep shoulder would.
pub fn slanted_back() -> Piece {
    let mut p = back();
    p.outline.nodes.truncate(7);
    p
}

/// The front of a waistcoat: its hem comes to a point, and the dart is open there.
pub fn vest() -> Piece {
    let nodes = vec![
        node((1.0, 12.0), (1.0, 12.0), (6.0, 12.0)),
        node((11.0, 4.0), (10.6, 9.0), (11.0, 4.0)),
        node((21.0, 7.0), (21.0, 7.0), (18.6, 13.0)),
        node((18.0, 21.0), (17.4, 17.0), (18.6, 26.0)),
        node((24.0, 31.0), (20.0, 31.0), (24.0, 31.0)),
        node((23.2, 50.0), (23.2, 43.0), (23.2, 50.0)),
        c(24.2, 60.0),
        c(13.6, 67.0),
        c(12.9, 34.0),
        c(12.1, 67.0),
        c(0.0, 67.0),
    ];
    piece(nodes, vec![Line::polyline([(0.3, 50.0), (23.2, 50.0)])])
}

/// The same for a big belly: the dart is open at the side.
pub fn vest_side_dart() -> Piece {
    let nodes = vec![
        node((4.0, 10.0), (4.0, 10.0), (9.0, 10.0)),
        node((14.0, 3.5), (13.6, 8.0), (14.0, 3.5)),
        node((23.5, 7.0), (23.5, 7.0), (21.0, 13.0)),
        node((21.0, 21.0), (20.4, 17.0), (21.6, 26.0)),
        node((26.0, 32.0), (22.0, 32.0), (26.0, 32.0)),
        c(26.0, 46.0),
        c(8.0, 48.0),
        c(26.11, 47.6),
        c(26.0, 59.0),
        c(6.0, 65.0),
        c(-5.0, 64.0),
    ];
    piece(nodes, vec![])
}

/// Half the back of a waistcoat, its centre on the fold.
pub fn vest_back() -> Piece {
    let nodes = vec![
        node((0.0, 2.2), (0.0, 2.2), (5.0, 2.2)),
        node((8.5, 0.0), (7.5, 1.7), (8.5, 0.0)),
        node((18.5, 3.6), (18.5, 3.6), (18.0, 12.0)),
        node((19.0, 20.0), (18.0, 16.0), (20.4, 26.0)),
        node((29.0, 31.0), (24.0, 31.0), (29.0, 31.0)),
        node((28.6, 50.0), (28.6, 43.0), (28.6, 50.0)),
        c(29.6, 60.05),
        c(0.0, 60.5),
    ];
    fitted(piece(nodes, vec![Line::polygon([(12.0, 36.0), (13.0, 50.0), (12.0, 60.0), (11.0, 50.0)])]), &[3], 6, seams(&vest().outline)[3].length)
}

/// Half the front of a shirt.
pub fn shirt() -> Piece {
    let nodes = vec![
        node((0.0, 11.0), (0.0, 11.0), (4.5, 11.0)),
        node((7.5, 3.0), (7.3, 7.5), (7.5, 3.0)),
        node((23.5, 8.0), (23.5, 8.0), (21.5, 14.0)),
        node((21.5, 22.0), (21.0, 18.0), (22.0, 26.5)),
        node((29.0, 30.0), (24.5, 30.0), (29.0, 30.0)),
        node((28.0, 50.0), (28.0, 43.0), (28.0, 57.0)),
        c(29.0, 74.0),
        c(0.0, 74.0),
    ];
    piece(nodes, vec![Line::polyline([(0.0, 50.0), (28.0, 50.0)])])
}

/// Half the back of a shirt with its shoulder on it.
pub fn shirt_back() -> Piece {
    let nodes = vec![
        node((0.0, 2.2), (0.0, 2.2), (5.0, 2.2)),
        node((8.0, 0.0), (7.2, 1.7), (8.0, 0.0)),
        node((24.0, 5.0), (24.0, 5.0), (22.6, 12.0)),
        node((23.6, 22.0), (22.6, 18.0), (24.4, 27.0)),
        node((29.0, 30.0), (26.5, 30.0), (29.0, 30.0)),
        node((28.0, 50.0), (28.0, 43.0), (28.0, 57.0)),
        c(29.0, 74.0),
        c(0.0, 74.0),
    ];
    piece(nodes, vec![])
}

/// Half the back of a shirt below its yoke.
pub fn below_yoke() -> Piece {
    let nodes = vec![
        c(0.0, 10.0),
        node((22.8, 11.4), (12.0, 10.0), (22.8, 15.0)),
        node((29.0, 30.0), (24.5, 30.0), (29.0, 30.0)),
        node((28.0, 50.0), (28.0, 43.0), (28.0, 57.0)),
        c(29.0, 74.0),
        c(0.0, 74.0),
    ];
    piece(nodes, vec![])
}

/// Half the yoke that belongs to it.
pub fn yoke() -> Piece {
    let nodes = vec![node((0.0, 2.2), (0.0, 2.2), (5.0, 2.2)), node((8.0, 0.0), (7.2, 1.7), (8.0, 0.0)), c(24.0, 5.0), c(22.8, 10.0), c(0.0, 10.0)];
    piece(nodes, vec![])
}
