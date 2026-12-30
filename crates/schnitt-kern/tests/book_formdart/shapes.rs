//! Invented jacket pieces, and how they are clicked wherever they lie.

#![allow(dead_code)]

use kurbo::{Affine, Point};
use schnitt_kern::book::{Given, Group, Input, Outcome, Taken, Values};
use schnitt_kern::measure::seams;
use schnitt_kern::shape::backwards;
use schnitt_kern::{Line, Node, Piece};

fn node(p: (f64, f64), h_in: (f64, f64), h_out: (f64, f64)) -> Node {
    Node::new(p, h_in, h_out)
}

fn piece(nodes: Vec<Node>, inner: Vec<Line>) -> Piece {
    Piece { outline: Line { nodes, closed: true }, inner }
}

/// The bust point of [`front`].
pub const TIP: (f64, f64) = (9.8, 27.0);
/// The waist at the side of all the pieces.
pub const WAIST: f64 = 42.0;

fn front_with(waisted: bool, dart: bool) -> Piece {
    front_of(waisted, dart, 0.24, 28.0, [1.4, 58.0])
}

/// A front with a small bust dart and a long dart at the waist.
pub fn soft_front() -> Piece {
    front_of(true, true, 0.1, 26.0, [1.0, 61.0])
}

fn front_of(waisted: bool, dart: bool, turn: f64, x: f64, [wide, low]: [f64; 2]) -> Piece {
    let tip = Point::from(TIP);
    let e = Point::new(10.4, 1.1);
    let turn = if dart { turn } else { 0.0 };
    let far = Affine::rotate_about(turn, tip) * e;
    let s = far + kurbo::Vec2::from_angle(turn + 0.373) * 9.6;
    let x = if dart { x } else { 25.0 };
    let mut nodes = vec![node((0.0, 8.4), (0.0, 8.4), (4.6, 8.4)), node((7.6, 0.0), (7.2, 5.2), (7.6, 0.0))];
    if dart {
        nodes.extend([Node::corner(e), Node::corner(tip), Node::corner(far)]);
    }
    nodes.push(Node::new(s, s, (s.x - 2.6, s.y + 8.0)));
    nodes.push(node((x, 23.5), (x - 5.2, 23.6), (x, 23.5)));
    if waisted {
        nodes.push(node((x - 1.6, WAIST), (x - 1.6, WAIST), (x - 0.6, 48.0)));
        nodes.push(node((x + 1.4, 64.0), (x + 1.4, 57.0), (x + 1.4, 64.0)));
    } else {
        nodes.push(Node::corner((x + 1.4, 70.0)));
    }
    let hem = nodes.last().unwrap().p.y;
    nodes.push(Node::corner((0.0, hem + 0.5)));
    let at = if waisted { x - 1.6 } else { x + 1.4 * (WAIST - 23.5) / 46.5 };
    let mut inner = vec![Line::polyline([(0.0, WAIST), (at, WAIST)])];
    if waisted && dart {
        inner.push(Line::polygon([(9.8, 27.0), (9.8 + wide, WAIST), (9.8, low), (9.8 - wide, WAIST)]));
    }
    piece(nodes, inner)
}

/// Half a waisted jacket front, its centre on the left, with a shoulder dart and a dart drawn at the waist.
pub fn front() -> Piece {
    front_with(true, true)
}

/// The same for a loose jacket: no waist.
pub fn loose_front() -> Piece {
    front_with(false, true)
}

/// Without any dart, as for a man.
pub fn plain_front() -> Piece {
    front_with(true, false)
}

fn back_with(waisted: bool, dart: f64) -> Piece {
    let tip = Point::new(11.4, 13.0);
    let e = Point::new(11.6, 1.2);
    let far = Affine::rotate_about(dart / 11.8, tip) * e;
    let s = far + (kurbo::Vec2::new(11.6, 4.2)).normalize() * 9.2;
    let mut nodes = vec![node((0.0, 2.4), (0.0, 2.4), (4.6, 2.4)), node((8.0, 0.0), (7.2, 1.9), (8.0, 0.0))];
    if dart > 0.0 {
        nodes.extend([Node::corner(e), Node::corner(tip), Node::corner(far)]);
    }
    nodes.push(Node::new(s, s, (s.x - 2.2, s.y + 7.0)));
    nodes.push(node((25.0, 23.5), (20.5, 23.4), (25.0, 23.5)));
    if waisted {
        nodes.push(node((23.4, WAIST), (23.4, WAIST), (24.4, 48.0)));
        nodes.push(node((26.4, 64.0), (26.4, 57.0), (26.4, 64.0)));
        nodes.push(Node::corner((1.8, 64.0)));
        nodes.push(Node::corner((1.8, WAIST)));
        nodes.push(node((0.4, 22.0), (0.8, 30.0), (0.1, 16.0)));
    } else {
        nodes.push(Node::corner((26.4, 70.0)));
        nodes.push(Node::corner((0.0, 70.0)));
    }
    piece(nodes, vec![Line::polyline([(if waisted { 1.8 } else { 0.0 }, WAIST), (if waisted { 23.4 } else { 25.55 }, WAIST)])])
}

/// Half a waisted back with a shoulder dart; its centre is a seam.
pub fn back() -> Piece {
    back_with(true, 1.4)
}

/// Without a dart.
pub fn plain_back() -> Piece {
    back_with(true, 0.0)
}

/// A loose back with a dart.
pub fn loose_back() -> Piece {
    back_with(false, 1.4)
}

/// The side piece of a jacket: armhole 0, side seam to the front 1, hem 2, seam to the back 3.
pub fn side() -> Piece {
    piece(
        vec![
            node((20.0, 14.0), (20.0, 14.0), (22.0, 22.0)),
            node((34.0, 23.5), (28.0, 23.6), (34.0, 23.5)),
            node((33.0, WAIST), (33.0, WAIST), (33.4, 50.0)),
            node((35.0, 64.0), (35.0, 57.0), (35.0, 64.0)),
            node((21.0, 64.0), (21.0, 64.0), (21.0, 57.0)),
            node((22.6, WAIST), (21.8, 50.0), (22.6, WAIST)),
        ],
        vec![],
    )
}

/// The back that goes with [`side`]: its seam begins halfway down the armhole and is one curve over the waist.
pub fn short_back() -> Piece {
    piece(
        vec![
            node((0.0, 2.4), (0.0, 2.4), (4.6, 2.4)),
            node((8.0, 0.0), (7.2, 1.9), (8.0, 0.0)),
            node((20.4, 4.4), (20.4, 4.4), (19.4, 8.0)),
            node((19.8, 14.0), (19.2, 11.0), (19.8, 24.0)),
            node((17.4, WAIST), (17.4, 34.0), (17.4, 50.0)),
            node((18.8, 64.0), (18.6, 57.0), (18.8, 64.0)),
            Node::corner((1.8, 64.0)),
            Node::corner((1.8, WAIST)),
            node((0.4, 22.0), (0.8, 30.0), (0.1, 16.0)),
        ],
        vec![Line::polyline([(1.8, WAIST), (17.4, WAIST)])],
    )
}

/// The same piece with its side seam one curve over the waist.
pub fn curved(mut piece: Piece) -> Piece {
    for n in piece.outline.nodes.iter_mut().filter(|n| n.p.y == WAIST && n.p.x > 23.0) {
        *n = Node::new(n.p, (n.p.x, WAIST - 6.0), (n.p.x, WAIST + 6.0));
    }
    piece
}

/// The middle part of a back with a seam from the shoulder down.
pub fn middle_back() -> Piece {
    piece(
        vec![
            node((0.0, 2.4), (0.0, 2.4), (4.6, 2.4)),
            node((8.0, 0.0), (7.2, 1.9), (8.0, 0.0)),
            node((12.0, 1.4), (12.0, 1.4), (12.6, 12.0)),
            node((10.6, WAIST), (12.6, 28.0), (10.6, WAIST)),
            Node::corner((13.8, 64.0)),
            Node::corner((1.8, 64.0)),
            Node::corner((1.8, WAIST)),
            node((0.4, 22.0), (0.8, 30.0), (0.1, 16.0)),
        ],
        vec![],
    )
}

/// The ways a piece can lie: as it is, the other way round, turned over and slanted.
pub fn ways() -> Vec<(Affine, bool)> {
    let over = Affine::new([-1.0, 0.0, 0.0, 1.0, 60.0, 3.0]);
    [Affine::IDENTITY, over, Affine::rotate(0.15), Affine::rotate(-0.12) * over].into_iter().flat_map(|by| [(by, false), (by, true)]).collect()
}

/// A click: the piece's number and the place on it.
pub type Click = (usize, (f64, f64));

pub fn input(pieces: &[Piece], clicks: &[&[Click]], lines: &[(usize, Line)], (by, back): (Affine, bool)) -> Input {
    let lay = |p: &Piece| {
        let l = p.outline.turned(by);
        Piece { outline: if back { backwards(&l) } else { l }, inner: p.inner.iter().map(|l| l.turned(by)).collect() }
    };
    let laid: Vec<Piece> = pieces.iter().map(lay).collect();
    let take = |(piece, at): &Click| {
        let at = by * Point::from(*at);
        let outline = &laid[*piece].outline;
        let far = |s: &schnitt_kern::measure::Seam| schnitt_kern::measure::seam_line(outline, s).nearest(at).unwrap().distance;
        let seam = seams(outline).iter().enumerate().min_by(|a, b| far(a.1).total_cmp(&far(b.1))).unwrap().0;
        Taken { piece: *piece, seam, at, line: None }
    };
    let mut taken: Vec<Vec<Taken>> = clicks.iter().map(|all| all.iter().map(take).collect()).collect();
    for (ask, l) in lines {
        taken.resize(taken.len().max(ask + 1), vec![]);
        taken[*ask].push(Taken { piece: 0, seam: 0, at: by * l.nodes[0].p, line: Some(l.turned(by)) });
    }
    let up = Some(by * Point::new(0.0, -1.0) - by * Point::ZERO);
    Input { pieces: laid.into_iter().map(|piece| Given { piece, notches: vec![], up }).collect(), taken }
}

pub fn work(group: &str, kind: &str, set: &[(&str, f64)], input: &Input) -> Result<Outcome, String> {
    let g = Group::of(group).unwrap();
    let k = g.kind(kind).ok_or(kind).unwrap();
    let mut values = Values::default();
    for (key, v) in set {
        values.set(k.field(key).ok_or(key).unwrap(), *v);
    }
    g.work(k, &values, input)
}
