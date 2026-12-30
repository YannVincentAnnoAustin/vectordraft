//! Invented pieces for open backs, peplums, seams that overlap and pleats over a whole piece, and what is
//! clicked on them.

use super::*;

pub struct Case {
    pub kind: &'static str,
    pub set: &'static [(&'static str, f64)],
    pub pieces: Vec<Piece>,
    pub clicks: Clicks,
}

fn node(p: (f64, f64), h_in: (f64, f64), h_out: (f64, f64)) -> Node {
    Node::new(p, h_in, h_out)
}

fn piece(nodes: Vec<Node>) -> Piece {
    Piece { outline: Line { nodes, closed: true }, inner: vec![] }
}

/// Half a waisted back, its centre on the left. The waist is at 41.
pub fn long_back() -> Piece {
    let mut p = piece(vec![
        node((0.0, 0.0), (0.0, 0.0), (3.6, 0.0)),
        node((7.4, -2.4), (6.6, -0.8), (7.4, -2.4)),
        node((19.4, 1.8), (19.4, 1.8), (16.6, 9.0)),
        node((23.4, 20.6), (17.4, 19.6), (23.4, 20.6)),
        Node { smooth: true, ..node((20.8, 41.0), (22.4, 32.0), (20.4, 47.0)) },
        node((24.0, 68.0), (24.0, 58.0), (24.0, 68.0)),
        Node::corner((1.6, 68.0)),
        node((1.6, 41.0), (1.6, 41.0), (1.4, 30.0)),
    ]);
    p.inner.push(Line::polyline([(12.0, 26.0), (13.2, 41.0), (12.0, 56.0), (10.8, 41.0), (12.0, 26.0)]));
    p
}

/// Half a waisted front, its centre on the left.
pub fn long_front() -> Piece {
    piece(vec![
        node((0.0, 7.0), (0.0, 7.0), (4.4, 7.0)),
        node((7.4, -1.4), (7.0, 4.0), (7.4, -1.4)),
        node((19.0, 3.2), (19.0, 3.2), (15.4, 10.0)),
        node((23.6, 21.4), (16.2, 20.8), (23.6, 21.4)),
        Node { smooth: true, ..node((21.0, 41.8), (22.4, 32.0), (20.6, 48.0)) },
        node((24.4, 68.6), (24.4, 58.0), (24.4, 68.6)),
        Node::corner((0.0, 69.0)),
    ])
}

/// Half a front down to the waist with a dart from the armhole and one from the waist, both to the same point.
/// Its centre is on the left.
pub fn darted_front() -> Piece {
    piece(vec![
        node((0.0, 8.0), (0.0, 8.0), (4.5, 8.0)),
        node((7.0, 0.0), (6.6, 5.0), (7.0, 0.0)),
        node((19.0, 4.0), (19.0, 4.0), (17.6, 7.6)),
        node((16.8, 14.5), (16.6, 11.0), (16.8, 14.5)),
        Node::corner((9.5, 26.0)),
        node((20.293, 17.692), (20.293, 17.692), (21.2, 20.4)),
        node((25.0, 23.0), (22.6, 22.6), (25.0, 23.0)),
        Node::corner((23.5, 44.0)),
        Node::corner((12.0, 44.0)),
        Node::corner((9.5, 26.0)),
        Node::corner((7.0, 44.0)),
        Node::corner((0.0, 44.0)),
    ])
}

/// The point where the darts of [`darted_front`] end.
pub const TIP: Point = Point::new(9.5, 26.0);

/// The case with places anywhere on its first piece added as further clicks.
fn at(mut c: Case, all: &[(f64, f64)]) -> Case {
    c.clicks.extend(all.iter().map(|p| vec![(0, Point::from(*p))]));
    c
}

/// The part of a top below the waist, its centre on the left, with one dart at the waist.
pub fn below_waist(wide: f64, dart: f64, deep: f64) -> Piece {
    let (m, s) = (0.45 * wide, wide + dart);
    piece(vec![
        Node::corner((0.0, 0.0)),
        Node::corner((m, 0.0)),
        Node::corner((m + 0.5 * dart, deep)),
        Node::corner((m + dart, 0.0)),
        node((s, -0.8), (s - 3.0, -0.2), (s + 1.4, 4.0)),
        node((s + 3.6, 15.4), (s + 3.2, 9.0), (s + 3.6, 15.4)),
        node((0.0, 16.2), (9.0, 16.2), (0.0, 16.2)),
    ])
}

/// Half a round yoke over shoulder and arm, the body below it and the half of a sleeve below it, that fit. The
/// centre is on the left.
pub fn yoke_body_sleeve(high: f64, wide: f64) -> [Piece; 3] {
    let yoke = piece(vec![
        node((0.0, high), (0.0, high), (5.0, high)),
        node((9.0, 0.0), (8.0, 5.0), (15.0, 1.2)),
        node((30.0, 14.0), (25.5, 6.5), (24.0, 20.0)),
        node((0.0, high + 15.0), (12.0, high + 15.0), (0.0, high + 15.0)),
    ]);
    let body = piece(vec![
        node((0.0, 0.0), (0.0, 0.0), (8.0, 0.0)),
        node((wide, -1.5), (wide - 6.0, -1.0), (wide + 0.6, 2.4)),
        node((wide + 5.0, 3.4), (wide + 2.0, 3.4), (wide + 5.0, 3.4)),
        Node::corner((wide + 6.0, 45.0)),
        node((0.0, 46.0), (8.0, 46.0), (0.0, 46.0)),
    ]);
    let cm = |p: &Piece, i: usize| schnitt_kern::measure::seams(&p.outline)[i].length;
    let top = cm(&yoke, 2) - cm(&body, 0);
    let sleeve = piece(vec![
        Node::corner((16.0, 0.0)),
        Node::corner((16.0, 50.0)),
        Node::corner((3.0, 49.5)),
        Node::corner((0.0, 4.0)),
        node((16.0 - top, 0.0), (15.0 - top, 3.4), (16.0 - top, 0.0)),
    ]);
    [yoke, body, sleeve]
}

const ARMHOLE: usize = 2;
const SIDE: usize = 3;
const NECK: usize = 0;

const CENTRE: usize = 5;

fn case(kind: &'static str, set: &'static [(&'static str, f64)], pieces: Vec<Piece>, clicks: &[&[(usize, usize, f64)]]) -> Case {
    let at = |all: &&[(usize, usize, f64)]| all.iter().map(|(p, s, share)| (*p, on(&pieces[*p], *s, *share))).collect();
    Case { kind, set, clicks: clicks.iter().map(at).collect(), pieces }
}

/// Half a back skirt with a dart, its centre on the left.
pub fn back_skirt() -> Piece {
    piece(vec![
        Node::corner((0.0, 0.0)),
        Node::corner((10.0, 0.0)),
        Node::corner((11.5, 12.5)),
        Node::corner((13.0, 0.0)),
        node((21.0, -1.2), (18.0, -0.2), (23.0, 6.0)),
        node((25.0, 20.0), (25.0, 12.0), (25.0, 20.0)),
        Node::corner((25.0, 68.0)),
        Node::corner((0.0, 68.6)),
    ])
}

/// A slit that lies across the side seams of two panels.
fn across() -> Case {
    let panel = |a: f64, b: f64| piece(vec![Node::corner((a, 0.0)), Node::corner((b, 0.0)), Node::corner((b, 50.0)), Node::corner((a, 50.0))]);
    let pieces = vec![panel(0.0, 14.0), panel(0.0, 13.0)];
    let on = |i: usize, x: f64| (i, Point::new(x, 25.0));
    Case { kind: "weltU", set: &[], clicks: vec![vec![on(0, 11.0)], vec![on(0, 14.0)], vec![on(1, 0.0)]], pieces }
}

pub fn cases() -> Vec<Case> {
    let lone = || vec![long_back()];
    let both = || vec![long_front(), long_back()];
    let diamonds = || {
        let mut all = yoke_body_sleeve(8.0, 20.0).to_vec();
        all.extend(yoke_body_sleeve(3.0, 21.0));
        all
    };
    let peplums = || vec![below_waist(18.0, 3.0, 9.0), below_waist(17.0, 2.6, 11.0)];
    vec![
        case("openBack", &[], lone(), &[&[(0, CENTRE, 0.4)]]),
        case("openBack", &[("ends", 0.0), ("hollow", 0.0), ("facing", 0.0)], lone(), &[&[(0, CENTRE, 0.4)], &[(0, SIDE, 0.5)]]),
        case("openBack", &[("form", 1.0)], lone(), &[&[(0, CENTRE, 0.4)]]),
        case("openBack", &[("form", 1.0), ("facing", 0.0), ("under", 0.0), ("neckOff", 3.0)], vec![back()], &[&[(0, CENTRE, 0.4)]]),
        case("openBack", &[("form", 2.0)], lone(), &[&[(0, CENTRE, 0.4)]]),
        case("openBack", &[("form", 2.0), ("facing", 3.0)], lone(), &[&[(0, CENTRE, 0.4)]]),
        at(case("overlapSeam", &[], vec![darted_front()], &[&[(0, NECK, 0.25)]]), &[(9.5, 26.0)]),
        at(case("overlapSeam", &[("below", 1.0), ("swap", 1.0)], vec![darted_front()], &[&[(0, NECK, 0.5)]]), &[(9.5, 26.0), (0.0, 8.0)]),
        at(case("overlapSeam", &[], vec![darted_front()], &[&[(0, NECK, 0.25)]]), &[(9.5, 26.0), (11.8, 1.6)]),
        at(case("overlapSeam", &[("facing", 2.0)], vec![long_front()], &[&[(0, 5, 0.6)]]), &[(12.0, 0.53)]),
        case("peplum", &[], peplums(), &[&[(0, 5, 0.3)], &[(1, 5, 0.3)]]),
        case("peplum", &[("fromSide", 5.0), ("rise", 0.0)], peplums(), &[&[(0, 5, 0.3)], &[(1, 5, 0.3)]]),
        case("peplum", &[("form", 1.0)], both(), &[&[(0, 4, 0.2)], &[(1, 4, 0.2)]]),
        case("peplum", &[("form", 1.0), ("waistUp", 24.0), ("sideOut", 0.0)], both(), &[&[(0, 4, 0.2)]]),
        case("diamondPleats", &[], diamonds(), &[&[(0, 1, 0.5)], &[(1, 0, 0.5)], &[(2, 0, 0.5)], &[(3, 1, 0.5)], &[(4, 0, 0.5)], &[(5, 0, 0.5)]]),
        case("diamondPleats", &[("overBody", 3.0), ("pleatDeep", 2.0), ("overArm", 1.0)], diamonds(), &[&[(0, 1, 0.5)], &[(1, 0, 0.5)]]),
        at(case("smocking", &[], vec![long_front()], &[]), &[(11.0, 26.0)]),
        at(case("smocking", &[("smock", 1.0), ("cell", 1.5), ("moreHigh", 1.5)], vec![long_front()], &[]), &[(14.0, 26.0)]),
        at(case("smocking", &[("smock", 2.0), ("smockOn", 1.0), ("smockHigh", 5.0), ("smockWide", 18.0)], vec![long_front()], &[]), &[(11.0, 30.0)]),
        at(case("smocking", &[("smock", 3.0), ("cell", 2.0), ("smockOn", 1.0), ("smockArea", 1.0)], vec![long_front()], &[]), &[(11.0, 30.0)]),
        at(case("puffPocket", &[], vec![long_front()], &[]), &[(11.0, 44.0)]),
        at(case("puffPocket", &[("puffFlap", 0.0), ("facing", 0.0), ("puffOut", 0.0), ("tilt", 10.0)], vec![long_front()], &[]), &[(11.0, 44.0)]),
        at(case("weltU", &[], vec![long_front()], &[]), &[(11.0, 52.0)]),
        across(),
        case("slantSkirt", &[], vec![back_skirt()], &[&[(0, 6, 0.5)]]),
        case("slantSkirt", &[("swapSeam", 1.0), ("offCentre", 0.0), ("facing", 0.0)], vec![back_skirt()], &[&[(0, 6, 0.5)]]),
        case("armholeBand", &[], both(), &[&[(0, ARMHOLE, 0.6)], &[(1, ARMHOLE, 0.6)]]),
        case("armholeBand", &[("bandFold", 0.0)], both(), &[&[(0, ARMHOLE, 0.5)], &[(1, ARMHOLE, 0.7)]]),
    ]
}
