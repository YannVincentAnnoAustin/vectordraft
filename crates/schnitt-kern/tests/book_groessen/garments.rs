//! Invented garments for the tables: a shirt with a yoke, a waistcoat, and a jacket with a side panel.

use kurbo::Point;
use schnitt_kern::measure::segment_length;
use schnitt_kern::{Line, Node, Piece};

pub fn node(p: (f64, f64), h_in: (f64, f64), h_out: (f64, f64)) -> Node {
    Node::new(p, h_in, h_out)
}

fn piece(nodes: Vec<Node>, inner: Vec<Line>) -> Piece {
    Piece { outline: Line { nodes, closed: true }, inner }
}

/// The pieces of a garment, and for each what it is clicked for.
pub struct Garment {
    pub name: &'static str,
    /// The number of its table.
    pub table: f64,
    pub pieces: Vec<(Piece, usize)>,
    /// Seams that are sewn together, by a piece and a place near each.
    pub sewn: Vec<(Seams, Seams)>,
}

pub type Seams = Vec<(usize, (f64, f64))>;

/// `p` with point `k` moved by `way` so far that the segments `segs` are `long` together.
fn fitted(mut p: Piece, k: usize, way: (f64, f64), segs: &[usize], long: f64) -> Piece {
    let way = kurbo::Vec2::from(way);
    for _ in 0..200 {
        let more = long - lengths(&p, segs);
        let n = &mut p.outline.nodes[k];
        for h in [&mut n.p, &mut n.h_in, &mut n.h_out] {
            *h += way * more;
        }
    }
    assert!((lengths(&p, segs) - long).abs() < 1e-9);
    p
}

fn lengths(p: &Piece, segs: &[usize]) -> f64 {
    segs.iter().map(|i| segment_length(&p.outline, *i)).sum()
}

/// The front with its edge on the left, 1.5 beyond the centre; a pocket, a button and a buttonhole on it.
fn shirt_front() -> Piece {
    let pocket = Line::polygon([(9.0, 24.0), (20.0, 24.0), (20.0, 37.0), (9.0, 37.0)]);
    let hole = |y: f64| Line::polyline([(0.7, y), (2.3, y)]);
    piece(
        vec![
            node((0.0, 9.0), (0.0, 9.0), (1.0, 9.2)),
            node((9.0, 1.0), (8.0, 6.5), (9.0, 1.0)),
            node((23.6, 5.4), (23.6, 5.4), (22.2, 10.0)),
            node((22.6, 18.0), (21.8, 14.0), (23.4, 22.5)),
            node((30.5, 26.5), (26.0, 26.2), (30.5, 26.5)),
            Node::corner((28.0, 46.0)),
            node((30.0, 66.0), (30.0, 66.0), (24.0, 67.0)),
            node((14.0, 72.0), (20.0, 72.0), (14.0, 72.0)),
            Node::corner((0.0, 72.0)),
        ],
        vec![pocket, hole(14.0), hole(40.0), hole(62.0)],
    )
}

/// The back below the yoke, its centre on the right.
fn shirt_back() -> Piece {
    let dart = Line::polygon([(16.0, 32.0), (16.8, 46.0), (16.0, 60.0), (15.2, 46.0)]);
    piece(
        vec![
            Node::corner((6.0, 9.8)),
            node((29.0, 8.5), (20.0, 8.5), (29.0, 8.5)),
            Node::corner((29.0, 72.0)),
            node((16.0, 72.0), (16.0, 72.0), (10.0, 72.0)),
            node((0.0, 66.0), (6.0, 67.0), (0.0, 66.0)),
            Node::corner((2.0, 46.0)),
            node((-0.5, 26.5), (-0.5, 26.5), (4.0, 26.2)),
        ],
        vec![dart],
    )
}

fn shirt_yoke() -> Piece {
    let low = Point::new(29.0, 8.0);
    let back = shirt_back();
    // Its lower edge is as long as the upper one of the back.
    let long = lengths(&back, &[0]);
    let yoke = piece(
        vec![
            node((29.0, -0.4), (29.0, -0.4), (29.0, -0.4)),
            Node::corner(low),
            Node::corner((29.0 - long, 8.0)),
            node((4.6, 1.6), (5.4, 5.0), (4.6, 1.6)),
            node((20.6, -2.9), (20.6, -2.9), (21.4, -0.6)),
        ],
        vec![],
    );
    // And its shoulder as long as that of the front.
    fitted(yoke, 3, (-1.0, 0.3), &[3], lengths(&shirt_front(), &[1]))
}

fn shirt_sleeve() -> Piece {
    piece(
        vec![
            node((0.0, 13.0), (0.0, 13.0), (8.0, 11.5)),
            node((23.0, 0.0), (15.0, 0.0), (31.0, 0.0)),
            node((46.0, 13.0), (38.0, 11.5), (46.0, 13.0)),
            Node::corner((37.0, 58.0)),
            Node::corner((9.0, 58.0)),
        ],
        vec![Line::polyline([(31.0, 58.0), (31.0, 46.0)]), Line::polyline([(27.0, 58.0), (27.0, 53.0)])],
    )
}

/// A stand for the neck of front and yoke: its centre back is on the right, its front end rounded.
fn shirt_stand(neck: f64) -> Piece {
    let bow = 1.2;
    piece(
        vec![
            node((0.6, 0.6), (0.2, 1.6), (4.0, -0.4)),
            node((neck, -0.9), (neck - 9.0, -0.9), (neck, -0.9)),
            node((neck, 2.6), (neck, 2.6), (neck - 9.0, 2.6)),
            node((0.0, 2.6 - bow), (7.0, 2.8), (-0.2, 1.1)),
        ],
        vec![],
    )
}

fn shirt_collar(long: f64) -> Piece {
    piece(
        vec![
            Node::corner((-1.6, -0.6)),
            Node::corner((long, 0.0)),
            node((long, 4.6), (long, 4.6), (long - 8.0, 4.6)),
            node((0.0, 5.6), (8.0, 4.6), (0.0, 5.6)),
        ],
        vec![],
    )
}

pub fn shirt() -> Garment {
    let neck = lengths(&shirt_front(), &[0]) + lengths(&shirt_yoke(), &[4]);
    // The seam of the stand is as long as the neck, and that of the collar as the upper edge of the stand.
    let square = |p: Piece, to: usize| {
        let mut p = p;
        let x = p.outline.nodes[2].p.x;
        let own = &mut p.outline.nodes[to];
        let by = x - own.p.x;
        for h in [&mut own.p, &mut own.h_in, &mut own.h_out] {
            h.x += by;
        }
        p
    };
    let stand = square(fitted(shirt_stand(neck), 2, (1.0, 0.0), &[2], neck), 1);
    let collar = square(fitted(shirt_collar(neck), 2, (1.0, 0.0), &[2], lengths(&stand, &[0])), 1);
    let end = |p: &Piece| p.outline.nodes[1].p.x;
    let (on_stand, on_collar) = (end(&stand), end(&collar));
    let cuff = Piece { outline: Line::polygon([(0.0, 0.0), (24.0, 0.0), (24.0, 6.0), (0.0, 6.0)]), inner: vec![] };
    Garment {
        name: "shirt",
        table: 0.0,
        pieces: vec![
            (shirt_front(), 0),
            (shirt_back(), 1),
            (shirt_yoke(), 1),
            (shirt_sleeve(), 2),
            (stand, 3),
            (collar, 3),
            (cuff, 4),
        ],
        sewn: vec![
            (vec![(0, (29.0, 36.0))], vec![(1, (1.0, 36.0))]),
            (vec![(0, (29.0, 56.0))], vec![(1, (1.0, 56.0))]),
            (vec![(0, (16.0, 3.2))], vec![(2, (13.0, -0.6))]),
            (vec![(1, (18.0, 8.7))], vec![(2, (18.0, 8.0))]),
            (vec![(3, (23.0, 0.0))], vec![(0, (22.4, 18.0)), (1, (5.0, 18.0)), (2, (5.0, 5.0))]),
            (vec![(3, (4.5, 35.0))], vec![(3, (41.5, 35.0))]),
            (vec![(4, (on_stand / 2.0, 2.6))], vec![(0, (6.0, 7.5)), (2, (24.0, -0.8))]),
            (vec![(4, (on_stand / 2.0, -0.8))], vec![(5, (on_collar / 2.0, 4.6))]),
        ],
    }
}

/// A waistcoat with a neck that runs down to the chest, a pointed hem and darts; the back's dart is drawn on it.
pub fn waistcoat() -> Garment {
    let front = piece(
        vec![
            node((13.0, 0.0), (6.0, 16.0), (13.0, 0.0)),
            node((23.4, 3.2), (23.4, 3.2), (20.0, 12.0)),
            node((21.0, 20.0), (20.0, 16.0), (22.0, 25.0)),
            node((26.8, 27.0), (24.0, 27.0), (26.4, 34.0)),
            node((26.0, 45.0), (25.6, 40.0), (26.4, 50.0)),
            Node::corner((28.0, 56.0)),
            Node::corner((16.6, 62.0)),
            Node::corner((15.8, 45.0)),
            Node::corner((14.8, 30.0)),
            Node::corner((13.8, 45.0)),
            Node::corner((13.0, 62.0)),
            Node::corner((5.6, 64.5)),
            Node::corner((0.0, 55.0)),
            Node::corner((0.0, 27.0)),
        ],
        vec![Line::polygon([(7.0, 24.0), (14.0, 23.0), (14.0, 24.0), (7.0, 25.0)]), Line::polyline([(1.0, 30.0), (2.6, 30.0)])],
    );
    let mut back = piece(
        vec![
            node((0.0, 1.6), (0.0, 1.6), (5.0, 1.6)),
            node((8.4, -0.4), (7.6, 1.0), (8.4, -0.4)),
            node((18.4, 3.0), (18.4, 3.0), (17.4, 9.0)),
            node((19.6, 20.0), (17.6, 15.0), (21.0, 24.0)),
            node((28.0, 27.0), (24.0, 27.0), (27.6, 34.0)),
            node((27.2, 45.0), (26.8, 40.0), (27.6, 50.0)),
            Node::corner((29.2, 56.0)),
            node((2.4, 57.0), (15.0, 57.6), (2.4, 57.0)),
            node((2.4, 45.0), (2.4, 45.0), (2.0, 30.0)),
        ],
        vec![Line::polygon([(14.0, 30.0), (15.0, 45.0), (14.4, 57.2), (13.6, 57.2), (13.0, 45.0)])],
    );
    back.inner.push(Line::polyline([(2.4, 45.0), (27.2, 45.0)]));
    Garment {
        name: "waistcoat",
        table: 1.0,
        pieces: vec![(front, 0), (back, 1)],
        sewn: vec![(vec![(0, (26.0, 40.0))], vec![(1, (27.0, 40.0))]), (vec![(0, (18.0, 1.6))], vec![(1, (13.0, 1.2))])],
    }
}

/// A jacket whose side panel lies between front and back. The front has a pocket cut in from its side and a dart that
/// ends there; its lower corner is round when `round`.
pub fn jacket(round: bool) -> Garment {
    let mut nodes = vec![
        node((2.0, 8.0), (2.0, 8.0), (7.5, 8.2)),
        node((12.4, 0.4), (11.8, 6.0), (12.4, 0.4)),
        node((26.2, 6.4), (26.2, 6.4), (22.0, 14.0)),
        node((21.6, 22.0), (21.2, 18.0), (22.0, 26.0)),
        node((25.0, 28.0), (23.0, 28.0), (24.0, 38.0)),
        Node::corner((24.4, 53.4)),
        Node::corner((13.0, 55.0)),
        Node::corner((23.0, 54.8)),
        node((24.6, 82.0), (23.8, 68.0), (24.6, 82.0)),
    ];
    if round {
        nodes.extend([node((9.0, 82.4), (9.0, 82.4), (3.5, 82.6)), node((0.0, 72.0), (0.0, 77.0), (0.0, 72.0))]);
    } else {
        nodes.push(Node::corner((0.0, 82.6)));
    }
    nodes.extend([Node::corner((0.0, 48.0)), Node::corner((0.6, 28.0))]);
    let front = piece(nodes, vec![Line::polygon([(12.0, 32.0), (13.4, 48.0), (13.0, 54.6), (12.0, 54.6), (10.8, 48.0)])]);
    let side = lengths(&front, &[4, 7]);
    let panel = piece(
        vec![
            node((0.0, 28.0), (0.0, 28.0), (5.0, 28.6)),
            node((13.0, 22.0), (10.0, 26.6), (12.0, 34.0)),
            node((10.6, 48.0), (10.4, 42.0), (10.8, 56.0)),
            Node::corner((12.4, 80.6)),
            Node::corner((0.2, 81.0)),
            node((-1.4, 52.0), (-1.4, 64.0), (-1.4, 40.0)),
        ],
        vec![],
    );
    let panel = fitted(panel, 4, (0.0, 1.0), &[4, 5], side);
    let side = lengths(&panel, &[1, 2]);
    let back = piece(
        vec![
            node((24.0, 3.0), (24.0, 3.0), (18.0, 3.0)),
            node((15.2, 0.8), (16.2, 2.6), (15.2, 0.8)),
            node((0.2, 5.6), (0.2, 5.6), (1.6, 12.0)),
            node((1.4, 22.0), (1.8, 18.0), (2.6, 34.0)),
            node((4.0, 48.0), (4.2, 42.0), (3.8, 56.0)),
            Node::corner((1.6, 80.6)),
            Node::corner((20.6, 81.4)),
            node((20.8, 48.0), (20.7, 60.0), (21.0, 36.0)),
            node((24.0, 16.0), (24.0, 24.0), (24.0, 16.0)),
        ],
        vec![],
    );
    let back = fitted(back, 5, (0.0, 1.0), &[3, 4], side);
    Garment {
        name: if round { "jacket with a round front" } else { "jacket" },
        table: 3.0,
        pieces: vec![(front, 0), (panel, 1), (back, 1)],
        sewn: vec![
            (vec![(0, (24.0, 40.0)), (0, (24.0, 70.0))], vec![(1, (-1.4, 50.0))]),
            (vec![(1, (10.6, 50.0))], vec![(2, (4.0, 50.0))]),
            (vec![(0, (19.0, 3.0))], vec![(2, (8.0, 3.2))]),
        ],
    }
}
