//! What the functions for the bust are tried with. The pieces are invented.

use super::*;

/// Half a front, its centre on the left, with a dart in the shoulder and one in the waist that end at the bust.
/// Seams: neck 0, shoulder 1, legs 2 and 3, shoulder 4, armhole 5, side 6, waist 7, legs 8 and 9, waist 10,
/// centre 11.
pub fn darted() -> Piece {
    let tip = Point::new(9.7, 22.5);
    let top = Point::new(11.0, 1.4);
    let low = Point::new(8.2, 43.7);
    let (open, waist) = (Affine::rotate_about(14f64.to_radians(), tip), Affine::rotate_about(-9f64.to_radians(), tip));
    let shoulder = top + (top - Point::new(7.0, 0.0)).normalize() * 8.0;
    Piece {
        outline: Line {
            nodes: vec![
                Node::new((0.0, 8.0), (0.0, 8.0), (4.5, 8.0)),
                Node::new((7.0, 0.0), (6.6, 5.0), (7.0, 0.0)),
                Node::corner(top),
                Node::corner(tip),
                Node::corner(open * top),
                Node::new(open * shoulder, open * shoulder, (19.5, 14.0)),
                Node::new((26.0, 23.5), (19.5, 22.5), (26.0, 23.5)),
                Node::corner((25.0, 43.0)),
                Node::corner(waist * low),
                Node::corner(tip),
                Node::corner(low),
                Node::corner((0.0, 43.4)),
            ],
            closed: true,
        },
        inner: vec![],
    }
}

/// The same with a line drawn on it.
pub fn with_line(line: Line) -> Piece {
    Piece { inner: vec![line], ..darted() }
}

/// The same with two level lines on it.
pub fn marked() -> Piece {
    let level = |y: f64, ends: [(f64, f64); 2]| ends.map(|(a, z)| Line::polyline([(a, y), (z, y)]));
    let [a, b] = level(19.0, [(0.0, 9.9), (10.3, 21.0)]);
    let [c, d] = level(36.0, [(0.0, 8.7), (10.9, 25.3)]);
    Piece { inner: vec![a, b, c, d], ..darted() }
}

fn lines(kind: &'static str, set: &'static [(&'static str, f64)]) -> Case {
    Case { pieces: vec![marked()], ..front(kind, set) }
}

/// What a function is tried with: the clicks are a piece and a place for each ask, or a line of the first piece.
pub struct Case {
    pub kind: &'static str,
    pub set: &'static [(&'static str, f64)],
    pub pieces: Vec<Piece>,
    pub clicks: Clicks,
    pub line: Option<(usize, usize)>,
}

pub fn case(kind: &'static str, set: &'static [(&'static str, f64)], pieces: Vec<Piece>, clicks: Clicks) -> Case {
    Case { kind, set, clicks, pieces, line: None }
}

fn front(kind: &'static str, set: &'static [(&'static str, f64)]) -> Case {
    case(kind, set, vec![darted()], vec![vec![(0, Point::new(4.0, 25.0))]])
}

fn own(kind: &'static str, set: &'static [(&'static str, f64)], line: &[(f64, f64)]) -> Case {
    Case {
        line: Some((1, 0)),
        ..case(kind, set, vec![with_line(Line::polyline(line.iter().copied()))], vec![vec![(0, Point::new(4.0, 25.0))], vec![]])
    }
}

/// Seams of [`smooth`].
pub const SIDE: usize = 3;
pub const HEM: usize = 4;

/// Half a front without darts, its centre on the left.
pub fn smooth() -> Piece {
    Piece {
        outline: Line {
            nodes: vec![
                Node::new((0.0, 8.0), (0.0, 8.0), (4.5, 8.0)),
                Node::new((7.0, 0.0), (6.6, 5.0), (7.0, 0.0)),
                Node::new((19.0, 4.0), (19.0, 4.0), (16.0, 11.0)),
                Node::new((23.0, 21.0), (17.0, 20.0), (23.0, 21.0)),
                Node::corner((22.5, 47.0)),
                Node::corner((0.0, 47.0)),
            ],
            closed: true,
        },
        inner: vec![],
    }
}

/// Half a back, its centre on the left, with a dart in the shoulder and one in the waist.
pub fn blade() -> Piece {
    let tip = Point::new(9.5, 13.0);
    let top = Point::new(11.0, 1.4);
    let open = Affine::rotate_about(9f64.to_radians(), tip);
    let shoulder = top + (top - Point::new(7.0, 0.0)).normalize() * 8.0;
    Piece {
        outline: Line {
            nodes: vec![
                Node::new((0.0, 2.0), (0.0, 2.0), (4.0, 2.0)),
                Node::new((7.0, 0.0), (6.4, 1.6), (7.0, 0.0)),
                Node::corner(top),
                Node::corner(tip),
                Node::corner(open * top),
                Node::new(open * shoulder, open * shoulder, (19.0, 12.0)),
                Node::new((24.0, 22.0), (19.5, 21.0), (24.0, 22.0)),
                Node::corner((23.0, 43.0)),
                Node::corner((12.5, 43.0)),
                Node::corner((11.0, 26.0)),
                Node::corner((9.5, 43.0)),
                Node::corner((0.0, 43.0)),
            ],
            closed: true,
        },
        inner: vec![],
    }
}

/// Half a jacket front whose edge lies before the centre, with a lapel and its roll line drawn on it.
/// Seams: neck 0, shoulder 1, armhole 2, side 3, hem 4, edge 5, lapel 6 and 7.
pub fn lapelled() -> Piece {
    Piece {
        outline: Line {
            nodes: vec![
                Node::corner((8.0, 6.0)),
                Node::corner((13.0, 4.0)),
                Node::corner((16.0, 0.0)),
                Node::corner((28.0, 4.5)),
                Node::new((32.0, 24.0), (25.0, 22.0), (32.0, 24.0)),
                Node::corner((33.0, 72.0)),
                Node::corner((0.0, 73.0)),
                Node::corner((0.0, 40.0)),
            ],
            closed: true,
        },
        inner: vec![Line::polyline([(0.0, 40.0), (15.0, 1.5)])],
    }
}

pub fn cases() -> Vec<Case> {
    vec![
        front("bustGathers", &[]),
        front("bustGathers", &[("form", 1.0)]),
        front("bustGathers", &[("form", 2.0)]),
        own("bustGathers", &[], &[(0.0, 30.0), (12.0, 30.0), (25.7, 29.0)]),
        own("bustGathers", &[], &[(0.0, 15.0), (6.0, 17.0)]),
        front("roundYoke", &[]),
        front("wrapFront", &[]),
        front("wrapFront", &[("form", 1.0)]),
        front("bustTucks", &[]),
        front("bustTucks", &[("form", 1.0)]),
        front("pleatClosure", &[]),
        front("heartInsert", &[]),
        front("drapedFront", &[]),
        case("drapedFront", &[("cuts", 2.0)], vec![darted()], vec![vec![(0, Point::new(4.0, 25.0))], vec![(0, Point::new(0.0, 32.0))]]),
        case("passClosure", &[], vec![smooth()], vec![vec![(0, Point::new(0.0, 25.0))], vec![]]),
        Case { line: Some((1, 0)), ..case("passClosure", &[], vec![lapelled()], vec![vec![(0, Point::new(0.0, 60.0))], vec![]]) },
        case("stolePleat", &[], vec![darted(), blade()], vec![vec![(0, Point::new(4.0, 25.0))], vec![(1, Point::new(4.0, 25.0))]]),
        case("seamFan", &[], vec![smooth()], vec![vec![(0, Point::new(0.0, 25.0))], vec![(0, Point::new(18.5, 14.0))]]),
        case(
            "seamFan",
            &[("count", 1.0), ("open", 8.0), ("other", 8.0)],
            vec![smooth()],
            vec![vec![(0, Point::new(0.0, 25.0))], vec![(0, Point::new(22.7, 35.0))]],
        ),
        case("seamFan", &[("count", 6.0), ("open", 5.0)], vec![smooth()], vec![vec![(0, Point::new(13.0, 2.0))], vec![(0, Point::new(0.0, 25.0))]]),
        lines("bustGathers", &[]),
        lines("bustGathers", &[("form", 1.0)]),
        lines("bustGathers", &[("form", 2.0)]),
        lines("roundYoke", &[]),
        lines("wrapFront", &[]),
        lines("wrapFront", &[("form", 1.0)]),
        lines("bustTucks", &[]),
        lines("bustTucks", &[("form", 1.0)]),
        lines("pleatClosure", &[]),
        lines("heartInsert", &[]),
        lines("drapedFront", &[]),
        case("stolePleat", &[], vec![marked(), blade()], vec![vec![(0, Point::new(4.0, 25.0))], vec![(1, Point::new(4.0, 25.0))]]),
        own("bustGathers", &[("more", 3.0)], &[(6.0, 43.6), (6.0, 26.0), (14.0, 25.0), (25.8, 27.0)]),
    ]
}
