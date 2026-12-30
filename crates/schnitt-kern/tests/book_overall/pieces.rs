//! Invented pieces for overalls and outdoor clothes, and how they are clicked.

use super::*;
use schnitt_kern::shape::backwards;

/// A piece with its notches.
#[derive(Clone)]
pub struct Bit {
    pub piece: Piece,
    pub notches: Vec<Point>,
}

/// A place on the edge of the piece with this number.
pub type Click = (usize, (f64, f64));

#[derive(Clone)]
pub struct Case {
    pub kind: &'static str,
    pub set: Vec<(&'static str, f64)>,
    pub bits: Vec<Bit>,
    pub clicks: Vec<Vec<Click>>,
}

pub fn case(kind: &'static str, set: &[(&'static str, f64)], bits: &[&Bit], clicks: &[&[Click]]) -> Case {
    Case { kind, set: set.to_vec(), bits: bits.iter().map(|b| (*b).clone()).collect(), clicks: clicks.iter().map(|c| c.to_vec()).collect() }
}

/// How a test lays its pieces: turned by this, and drawn the other way round.
pub type Way = (Affine, bool);

pub fn ways() -> Vec<Way> {
    let turn = |deg: f64| Affine::translate((40.0, -25.0)) * Affine::rotate(deg.to_radians());
    vec![
        (Affine::IDENTITY, false),
        (Affine::IDENTITY, true),
        (turn(90.0), false),
        (turn(180.0), true),
        (turn(74.0), false),
        (Affine::FLIP_X, false),
        (turn(-130.0) * Affine::FLIP_X, true),
    ]
}

pub fn input(c: &Case, (by, back): Way) -> Input {
    let turned = |b: &Bit| {
        let line = b.piece.outline.turned(by);
        let outline = if back { backwards(&line) } else { line };
        let inner = b.piece.inner.iter().map(|l| l.turned(by)).collect();
        Given { piece: Piece { outline, inner }, notches: b.notches.iter().map(|p| by * *p).collect(), up: None }
    };
    let pieces: Vec<Given> = c.bits.iter().map(turned).collect();
    let click = |(i, p): &Click| {
        let at = by * Point::from(*p);
        let outline = &pieces[*i].piece.outline;
        let all = seams(outline);
        let far = |i: &usize| seam_line(outline, &all[*i]).nearest(at).unwrap().distance;
        let seam = (0..all.len()).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap();
        Taken { piece: *i, seam, at: seam_line(outline, &all[seam]).nearest(at).unwrap().p, line: None }
    };
    Input { taken: c.clicks.iter().map(|all| all.iter().map(click).collect()).collect(), pieces }
}

/// The group and the function with this key.
pub fn kind(key: &str) -> (&'static Group, &'static Kind) {
    let of = |g: &&str| Group::of(g).and_then(|g| Some((g, g.kind(key)?)));
    ["trousers", "tailored", "details", "collars", "lining", "darts"].iter().find_map(of).unwrap_or_else(|| panic!("{key}"))
}

pub fn values(k: &Kind, set: &[(&str, f64)]) -> Values {
    let mut v = Values::default();
    set.iter().for_each(|(key, x)| v.set(k.field(key).unwrap_or_else(|| panic!("{} {key}", k.key)), *x));
    v
}

pub fn tried(c: &Case, way: Way) -> Result<Outcome, String> {
    let (group, k) = kind(c.kind);
    group.work(k, &values(k, &c.set), &input(c, way))
}

pub fn made(c: &Case) -> Outcome {
    tried(c, ways()[0]).unwrap_or_else(|e| panic!("{} {:?}: {e}", c.kind, c.set))
}

pub fn bit(piece: Piece) -> Bit {
    Bit { piece, notches: vec![] }
}

/// The front and the back of trousers, and their inner seams.
pub fn legs() -> [Bit; 2] {
    [bit(front_trousers()), bit(back_trousers())]
}

pub const INNER: [Click; 2] = [(0, (11.0, 80.0)), (1, (12.5, 80.0))];

fn node(p: (f64, f64), h_in: (f64, f64), h_out: (f64, f64)) -> Node {
    Node::new(p, h_in, h_out)
}

fn diamond(all: [(f64, f64); 4]) -> Line {
    Line { nodes: all.map(Node::corner).to_vec(), closed: true }
}

/// The front of an overall: the centre on the left, a dart from the shoulder to the bust and one at the waist.
pub fn overall_front() -> Bit {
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
    Bit { piece: Piece { outline, inner }, notches: vec![Point::new(18.9, 13.6)] }
}

pub const NECK: Click = (0, (4.6, -0.9));

/// The back for [`overall_front`]: a dart in the shoulder, and one at the waist.
pub fn overall_back() -> Bit {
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
    Bit { piece: Piece { outline: Line { nodes, closed: true }, inner }, notches: vec![] }
}

pub const NECK_BACK: Click = (1, (4.4, 0.3));
pub const SIDES: [Click; 2] = [(0, (22.9, 40.0)), (1, (17.0, 42.0))];

/// The front once `kind` was done on it.
pub fn after(c: &Case) -> Bit {
    let o = made(c);
    let new = &o.changes[0];
    let inner = new.inner.iter().flatten().map(|i| i.line.clone()).collect();
    Bit { piece: Piece { outline: new.outline.clone().unwrap(), inner }, notches: vec![] }
}
