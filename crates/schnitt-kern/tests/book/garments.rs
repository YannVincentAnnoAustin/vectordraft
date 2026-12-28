//! More invented pieces for the closures and details, and how to click them wherever they lie.

use super::*;

fn soft(p: (f64, f64), h_in: (f64, f64), h_out: (f64, f64)) -> Node {
    Node::new(p, h_in, h_out)
}

fn piece(nodes: Vec<Node>, inner: Vec<Line>) -> Piece {
    Piece { outline: Line { nodes, closed: true }, inner }
}

/// A sleeve: cap 0, front seam 1, hem 2, back seam 3.
pub fn sleeve() -> Piece {
    piece(
        vec![
            soft((0.0, 14.0), (0.0, 14.0), (8.0, 12.0)),
            Node { smooth: true, ..soft((18.0, 0.0), (10.0, 0.0), (26.0, 0.0)) },
            soft((36.0, 14.0), (29.0, 13.0), (36.0, 14.0)),
            Node::corner((30.0, 58.0)),
            Node::corner((6.0, 58.0)),
        ],
        vec![],
    )
}

/// Half the front of trousers: waist 0, crotch 1, inseam 2, hem 3, side 4.
pub fn trousers() -> Piece {
    piece(
        vec![
            Node::corner((0.0, 1.0)),
            Node::corner((20.0, 0.0)),
            soft((26.0, 27.0), (20.5, 26.0), (26.0, 27.0)),
            Node::corner((22.0, 100.0)),
            Node::corner((2.0, 100.0)),
        ],
        vec![Line::polygon([(5.0, 6.0), (12.0, 6.0), (12.0, 16.0), (5.0, 16.0)])],
    )
}

/// Half a skirt with a dart: waist 0 and 3, legs 1 and 2, side 4, hem 5, centre 6.
pub fn skirt() -> Piece {
    piece(
        vec![
            Node::corner((0.0, 1.0)),
            Node::corner((9.0, 0.6)),
            Node::corner((10.0, 11.0)),
            Node::corner((11.6, 0.4)),
            soft((21.0, 0.0), (21.0, 0.0), (24.0, 10.0)),
            soft((25.0, 60.0), (25.0, 25.0), (25.0, 60.0)),
            Node::corner((0.0, 60.0)),
        ],
        vec![],
    )
}

/// What is clicked for an ask: the pieces' numbers and the places.
pub type Clicks = Vec<Vec<(usize, Point)>>;

/// The place at this share of a seam.
pub fn on(p: &Piece, seam: usize, share: f64) -> Point {
    let s = seams(&p.outline)[seam];
    schnitt_kern::measure::place_on(&p.outline, &s, share * s.length)
}

/// The pieces moved `by`, drawn the other way round with `back`, and clicked at the same places.
pub fn clicked(pieces: &[Piece], clicks: &Clicks, by: Affine, back: bool) -> Input {
    let lay = |p: &Piece| {
        let line = p.outline.turned(by);
        let outline = if back { schnitt_kern::shape::backwards(&line) } else { line };
        Piece { outline, inner: p.inner.iter().map(|l| l.turned(by)).collect() }
    };
    let laid: Vec<Piece> = pieces.iter().map(lay).collect();
    let take = |(piece, p): &(usize, Point)| {
        let at = by * *p;
        let line = &laid[*piece].outline;
        let far = |s: &schnitt_kern::measure::Seam| schnitt_kern::measure::seam_line(line, s).nearest(at).unwrap().distance;
        let seam = seams(line).iter().enumerate().min_by(|a, b| far(a.1).total_cmp(&far(b.1))).unwrap().0;
        Taken { piece: *piece, seam, at, line: None }
    };
    let taken = clicks.iter().map(|all| all.iter().map(take).collect()).collect();
    Input { pieces: laid.iter().map(|p| Given { piece: p.clone(), notches: vec![], up: None }).collect(), taken }
}
