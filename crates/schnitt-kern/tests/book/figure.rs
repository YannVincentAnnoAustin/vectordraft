//! Invented jackets, waistcoats, shirts and trousers for the functions that fit a pattern to a figure, and the cases.

use super::bodies::{back_trousers, front_trousers, seam_between};
use super::*;

fn node(p: (f64, f64), h_in: (f64, f64), h_out: (f64, f64)) -> Node {
    Node::new(p, h_in, h_out)
}

fn piece(nodes: Vec<Node>, inner: Vec<Line>) -> Piece {
    Piece { outline: Line { nodes, closed: true }, inner }
}

/// A closed dart at the waist, from its tip down.
fn dart(x: f64, top: f64, waist: f64, low: f64, half: f64) -> Line {
    Line::polygon([(x, top), (x + half, waist), (x, low), (x - half, waist)])
}

/// Front of a jacket: neck 0, shoulder 1, armhole 2, seam to the side panel 3, hem 4, front edge 5.
pub fn jacket_front() -> Piece {
    piece(
        vec![
            node((-2.0, 11.0), (-2.0, 40.0), (4.0, 10.0)),
            node((9.0, 0.0), (7.0, 5.0), (9.0, 0.0)),
            node((23.0, 5.0), (23.0, 5.0), (18.0, 13.0)),
            node((22.0, 25.5), (18.5, 24.0), (22.0, 25.5)),
            Node { smooth: true, ..node((20.5, 45.0), (20.5, 38.0), (20.5, 52.0)) },
            node((22.5, 78.0), (22.0, 66.0), (22.5, 78.0)),
            Node::corner((-2.5, 79.0)),
        ],
        vec![dart(9.0, 30.0, 46.0, 58.0, 0.6)],
    )
}

/// Back of it, whose armhole runs on into its side seam: neck 0, shoulder 1, armhole 2, side 3, hem 4, centre 5.
pub fn jacket_back() -> Piece {
    piece(
        vec![
            node((0.0, 3.0), (0.0, 3.0), (5.0, 3.0)),
            node((8.8, 0.6), (8.0, 2.4), (8.8, 0.6)),
            node((23.5, 5.6), (23.5, 5.6), (22.0, 11.0)),
            node((22.4, 21.0), (22.0, 16.0), (21.4, 30.0)),
            Node { smooth: true, ..node((19.0, 47.0), (19.0, 39.0), (19.0, 55.0)) },
            node((21.5, 79.0), (21.4, 68.0), (21.5, 79.0)),
            Node::corner((3.0, 79.5)),
            Node { smooth: true, ..node((2.2, 47.0), (2.6, 58.0), (1.8, 38.0)) },
        ],
        vec![],
    )
}

/// The side panel between them: its armhole 0, seam to the back 1, hem 2, seam to the front 3.
pub fn panel() -> Piece {
    piece(
        vec![
            node((0.0, 25.5), (0.0, 25.5), (5.0, 26.6)),
            node((13.0, 20.0), (10.5, 24.5), (13.0, 20.0)),
            Node { smooth: true, ..node((10.0, 46.0), (10.0, 38.0), (10.0, 54.0)) },
            node((12.8, 78.0), (12.6, 68.0), (12.8, 78.0)),
            Node::corner((-1.0, 78.0)),
            Node { smooth: true, ..node((1.5, 45.0), (1.4, 54.0), (1.6, 38.0)) },
        ],
        vec![],
    )
}

/// The upper part of a sleeve: cap 0, elbow seam 1, hem 2, front seam 3.
pub fn upper_sleeve() -> Piece {
    piece(
        vec![
            node((0.0, 16.0), (0.0, 16.0), (4.5, 13.0)),
            Node { smooth: true, ..node((12.5, 0.0), (6.5, 0.0), (18.0, 0.0)) },
            node((25.5, 5.6), (22.5, 2.6), (25.5, 5.6)),
            node((17.0, 64.0), (25.5, 32.0), (17.0, 64.0)),
            Node::corner((0.0, 61.0)),
        ],
        vec![],
    )
}

/// Its under part, which lies on it at the elbow seam: hollow curve 0, elbow seam 1, hem 2, front seam 3.
pub fn under_sleeve() -> Piece {
    piece(
        vec![
            node((4.0, 15.6), (4.0, 15.6), (10.0, 17.4)),
            node((19.8, 5.2), (16.5, 13.0), (19.8, 5.2)),
            node((17.0, 64.0), (25.0, 30.0), (17.0, 64.0)),
            Node::corner((4.0, 61.4)),
        ],
        vec![],
    )
}

/// Front of a waistcoat with a dart that is open at the hem: neck 0, shoulder 1, armhole 2, side 3, hem and dart 4 to 7, edge 8.
pub fn waistcoat_front() -> Piece {
    piece(
        vec![
            node((-1.0, 12.0), (-1.0, 12.0), (4.0, 10.0)),
            node((8.5, 0.0), (7.0, 5.0), (8.5, 0.0)),
            node((18.5, 3.5), (18.5, 3.5), (13.5, 14.0)),
            node((22.5, 28.0), (17.0, 27.5), (22.5, 28.0)),
            node((22.5, 57.0), (21.0, 45.0), (22.5, 57.0)),
            Node::corner((12.0, 61.0)),
            Node::corner((11.0, 31.0)),
            Node::corner((10.0, 61.0)),
            Node::corner((-2.0, 64.0)),
        ],
        vec![],
    )
}

pub fn waistcoat_back() -> Piece {
    piece(
        vec![
            node((0.0, 2.4), (0.0, 2.4), (5.0, 2.4)),
            node((8.3, 0.4), (7.6, 1.8), (8.3, 0.4)),
            node((18.4, 3.6), (18.4, 3.6), (15.5, 16.0)),
            node((25.0, 28.0), (18.0, 27.5), (25.0, 28.0)),
            node((24.0, 57.0), (23.5, 45.0), (24.0, 57.0)),
            Node::corner((2.0, 57.0)),
        ],
        vec![dart(11.0, 30.0, 45.0, 57.0, 0.7)],
    )
}

/// Front of a shirt with a round tail: neck 0, shoulder 1, armhole 2, side 3, hem 4, centre 5.
pub fn shirt_front() -> Piece {
    piece(
        vec![
            node((0.0, 9.0), (0.0, 9.0), (4.0, 8.8)),
            node((7.2, 0.0), (6.8, 4.5), (7.2, 0.0)),
            node((23.0, 5.4), (23.0, 5.4), (19.5, 14.0)),
            node((29.0, 27.0), (20.5, 26.8), (29.0, 27.0)),
            node((29.0, 70.0), (28.0, 48.0), (22.0, 70.0)),
            node((9.0, 76.0), (16.0, 76.0), (9.0, 76.0)),
            Node::corner((0.0, 76.0)),
        ],
        vec![],
    )
}

/// The back below the yoke: top edge 0, armhole 1, side 2, hem 3, centre 4.
pub fn shirt_back() -> Piece {
    piece(
        vec![
            node((0.0, 8.0), (0.0, 8.0), (10.0, 8.0)),
            node((23.0, 9.4), (16.0, 8.6), (22.4, 18.0)),
            node((29.0, 27.0), (21.5, 26.8), (29.0, 27.0)),
            node((29.0, 70.0), (28.0, 48.0), (22.0, 70.0)),
            node((9.0, 76.0), (16.0, 76.0), (9.0, 76.0)),
            Node::corner((0.0, 76.0)),
        ],
        vec![],
    )
}

/// The yoke: neck 0, shoulder 1, armhole 2, lower edge 3, centre 4.
pub fn yoke() -> Piece {
    piece(
        vec![
            node((0.0, 2.0), (0.0, 2.0), (5.0, 2.0)),
            node((8.0, -2.0), (7.4, 1.2), (8.0, -2.0)),
            node((23.8, 3.4), (23.8, 3.4), (23.1, 7.0)),
            node((23.0, 10.0), (23.0, 9.0), (23.0, 10.0)),
            Node::corner((0.0, 10.0)),
        ],
        vec![],
    )
}

/// A shirt collar and its stand: the centre back is seam 1, on the right.
pub fn collar(stand: bool) -> Piece {
    let (a, b) = if stand { ((0.0, 1.0), 3.0) } else { ((-3.0, -1.0), 4.4) };
    piece(
        vec![
            node(a, a, (a.0 + 7.0, 0.0)),
            node((20.5, 0.0), (13.0, 0.0), (20.5, 0.0)),
            node((20.5, b), (20.5, b), (13.0, b)),
            node((0.5, b - 0.8), (7.0, b), (0.5, b - 0.8)),
        ],
        vec![],
    )
}

pub struct Case {
    pub kind: &'static str,
    pub set: Vec<(&'static str, f64)>,
    pub pieces: Vec<Piece>,
    /// For each ask the clicked seams: the piece and the seam.
    pub clicks: Vec<Vec<(usize, usize)>>,
}

fn case(kind: &'static str, set: &[(&'static str, f64)], pieces: &[Piece], clicks: &[&[(usize, usize)]]) -> Case {
    Case { kind, set: set.to_vec(), pieces: pieces.to_vec(), clicks: clicks.iter().map(|c| c.to_vec()).collect() }
}

pub fn cases() -> Vec<Case> {
    let coat = [jacket_front(), jacket_back(), panel(), upper_sleeve(), under_sleeve()];
    let vest = [waistcoat_front(), waistcoat_back()];
    let shirt = [shirt_front(), shirt_back(), yoke(), garments::sleeve()];
    let whole = [shirt_front(), bodies_back()];
    let collars = [shirt_front(), yoke(), collar(false), collar(true)];
    let legs = [front_trousers(), back_trousers()];
    let two: &[&[(usize, usize)]] = &[&[(0, 2)], &[(1, 2)]];
    let coated: &[&[(usize, usize)]] = &[&[(0, 2)], &[(1, 2)], &[(2, 0)], &[(3, 0), (4, 0)]];
    let yoked: &[&[(usize, usize)]] = &[&[(0, 2)], &[(1, 1)], &[], &[(2, 2)], &[(3, 0)]];
    let inner = [seam_between(&legs[0], (16.0, 26.5), (10.5, 104.0)), seam_between(&legs[1], (21.0, 27.3), (12.0, 104.0))];
    let leg: &[&[(usize, usize)]] = &[&[(0, inner[0])], &[(1, inner[1])]];
    let mut all = vec![
        case("balance", &[], &coat[..2], two),
        case("balance", &[("backLength", 44.0), ("frontLength", 62.0)], &coat[..2], two),
        case("posture", &[("lapelDart", 0.0)], &coat, coated),
        case("posture", &[("stands", 2.0), ("belly", 0.6)], &coat, coated),
        case("posture", &[("stands", 2.0), ("belly", 0.6), ("garment", 1.0)], &vest, two),
        case("posture", &[("garment", 2.0)], &[shirt_front(), yoke()], two),
        case("posture", &[("garment", 2.0), ("stands", 1.0)], &[shirt_front(), yoke()], two),
        case("posture", &[("garment", 2.0), ("stands", 2.0)], &shirt[..2], &[&[(0, 2)], &[(1, 1)]]),
        case("turnSleeve", &[], &coat[3..], &[&[(0, 0)], &[(1, 0)]]),
        case("turnSleeve", &[("way", 1.0)], &coat[3..], &[&[(0, 0)], &[(1, 0)]]),
        case("bladesYoke", &[], &shirt[1..3], &[&[(0, 1)], &[(1, 2)]]),
        case("bladesYoke", &[("wider", 1.0)], &shirt[1..3], &[&[(0, 1)], &[(1, 2)]]),
        case("shoulderHeight", &[], &coat, &[&[(0, 2)], &[(1, 2)], &[(2, 0)], &[], &[(3, 0), (4, 0)]]),
        case("shoulderHeight", &[("shoulders", 1.0)], &coat[..3], &[&[(0, 2)], &[(1, 2)], &[(2, 0)]]),
        case("shoulderHeight", &[], &shirt, yoked),
        case("shoulderHeight", &[("shoulders", 1.0)], &shirt, yoked),
        case("shoulderHeight", &[], &vest, two),
        case("shirtChest", &[], &shirt, &[&[(0, 2)], &[(1, 1)], &[(3, 0)]]),
        case("shirtChest", &[("bodyChest", 1.0)], &whole, two),
        case("hipForward", &[], &legs, leg),
        case("strongCalves", &[], &legs, leg),
        case("feet", &[], &legs, leg),
        case("feet", &[("point", 1.0)], &legs, leg),
    ];
    for stands in [0.0, 1.0, 2.0] {
        all.push(case("posture", &[("stands", stands)], &coat[..3], &coated[..3]));
        all.push(case("posture", &[("stands", stands)], &whole, two));
        all.push(case("posture", &[("stands", stands), ("garment", 1.0)], &vest, two));
    }
    for (form, rest) in [(0.0, 0.0), (0.0, 1.0), (0.0, 2.0), (1.0, 0.0), (2.0, 0.0)] {
        all.push(case("roundBack", &[("bodyForm", form), ("rest", rest)], &coat[1..2], &[&[(0, 2)]]));
    }
    for fault in [0.0, 1.0, 2.0] {
        all.push(case("shirtCollarFit", &[("fault", fault)], &collars, &[&[(0, 2)], &[(1, 2)], &[(2, 1), (3, 1)]]));
    }
    all
}

/// The back of a shirt or jacket without a yoke or side panel, as long at the side as [`shirt_front`].
pub fn bodies_back() -> Piece {
    piece(
        vec![
            node((0.0, 2.0), (0.0, 2.0), (5.0, 2.0)),
            node((8.0, -1.0), (7.4, 1.2), (8.0, -1.0)),
            node((24.0, 4.4), (24.0, 4.4), (21.5, 14.0)),
            node((29.0, 27.0), (21.5, 26.8), (29.0, 27.0)),
            node((29.0, 70.0), (28.0, 48.0), (22.0, 70.0)),
            node((9.0, 76.0), (16.0, 76.0), (9.0, 76.0)),
            Node::corner((0.0, 76.0)),
        ],
        vec![],
    )
}
