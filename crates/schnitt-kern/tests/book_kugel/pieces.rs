//! Invented sleeves and what is clicked on them.

use super::laid::{Marked, arm, arm_with_dart, back, front, short_arm};
use super::*;
use schnitt_kern::shape::backwards;

/// A piece with its notches, and places on it to click.
#[derive(Clone)]
pub struct Bit {
    pub piece: Piece,
    pub notches: Vec<Point>,
}

/// A place on the edge of the piece with this number.
pub type Click = (usize, Point);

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
pub fn ways() -> Vec<(Affine, bool)> {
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

pub fn input(c: &Case, (by, back): (Affine, bool)) -> Input {
    let turned = |b: &Bit| {
        let line = b.piece.outline.turned(by);
        let outline = if back { backwards(&line) } else { line };
        let inner = b.piece.inner.iter().map(|l| l.turned(by)).collect();
        Given { piece: Piece { outline, inner }, notches: b.notches.iter().map(|p| by * *p).collect(), up: None }
    };
    let pieces: Vec<Given> = c.bits.iter().map(turned).collect();
    let click = |(i, p): &Click| {
        let at = by * *p;
        let outline = &pieces[*i].piece.outline;
        let all = seams(outline);
        let far = |i: &usize| seam_line(outline, &all[*i]).nearest(at).unwrap().distance;
        let seam = (0..all.len()).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap();
        Taken { piece: *i, seam, at, line: None }
    };
    Input { taken: c.clicks.iter().map(|all| all.iter().map(click).collect()).collect(), pieces }
}

pub fn values(k: &Kind, set: &[(&str, f64)]) -> Values {
    let mut v = Values::default();
    set.iter().for_each(|(key, x)| v.set(k.field(key).unwrap_or_else(|| panic!("{} {key}", k.key)), *x));
    v
}

/// The group and the function with this key.
pub fn kind(key: &str) -> (&'static Group, &'static Kind) {
    ["arms", "details"].iter().find_map(|g| Group::of(g).and_then(|g| Some((g, g.kind(key)?)))).unwrap_or_else(|| panic!("{key}"))
}

pub fn tried(c: &Case, way: (Affine, bool)) -> Result<Outcome, String> {
    let (group, k) = kind(c.kind);
    group.work(k, &values(k, &c.set), &input(c, way))
}

pub fn made(c: &Case) -> Outcome {
    tried(c, (Affine::IDENTITY, false)).unwrap_or_else(|e| panic!("{} {:?}: {e}", c.kind, c.set))
}

fn bit(m: &Marked, notches: &[usize]) -> Bit {
    Bit { piece: m.piece.clone(), notches: notches.iter().map(|i| m.at[*i]).collect() }
}

/// The sleeve in one piece; its marks are top, notches, underarms and hem, each front first.
pub fn whole() -> Bit {
    bit(&arm(), &[1, 0, 2])
}

pub fn darted() -> Bit {
    bit(&arm_with_dart(), &[1, 0, 2])
}

pub fn short() -> Bit {
    bit(&short_arm(), &[1, 0, 2])
}

pub fn body(which: usize) -> Bit {
    bit(&if which == 0 { front() } else { back() }, &[2])
}

/// The upper sleeve and the under sleeve for the same armholes.
pub fn two() -> [Bit; 2] {
    use schnitt_kern::sleeve::{Kind, Plan, sleeves};
    let hole = |m: Marked| Line { nodes: m.piece.outline.nodes[2..5].to_vec(), closed: false };
    let trim = |mut l: Line| {
        let last = l.nodes.len() - 1;
        l.nodes[last].h_out = l.nodes[last].p;
        l.nodes[0].h_in = l.nodes[0].p;
        l
    };
    let all = sleeves(&trim(hole(front())), &trim(hole(back())), &Plan::of(Kind::Two)).unwrap();
    let [a, b] = <[_; 2]>::try_from(all.parts).unwrap();
    [a, b].map(|p| Bit { piece: p.piece, notches: p.marks.iter().map(|m| m.at).collect() })
}

/// The places of [`arm`]: on the cap, on the hem.
pub fn on_cap() -> Point {
    let m = arm();
    m.piece.outline.nearest(m.at[0].lerp(m.at[1], 0.2)).unwrap().p
}

pub fn on_hem() -> Point {
    let m = arm();
    m.piece.outline.nearest(m.at[5].lerp(m.at[6], 0.3)).unwrap().p
}

pub fn on_hole(which: usize) -> Point {
    let m = if which == 0 { front() } else { back() };
    m.piece.outline.nearest(m.at[2].lerp(m.at[1], 0.2)).unwrap().p
}

/// The middle of the longest seam that `is` holds for.
pub fn seam_at(b: &Bit, pick: impl Fn(Point) -> f64) -> Point {
    let all = seams(&b.piece.outline);
    let mid = |s: &schnitt_kern::measure::Seam| schnitt_kern::measure::place_on(&b.piece.outline, s, 0.5 * s.length);
    all.iter().map(mid).max_by(|p, q| pick(*p).total_cmp(&pick(*q))).unwrap()
}

pub fn cuff(long: f64) -> Bit {
    let o = Point::new(200.0, 80.0);
    let at = |x: f64, y: f64| Point::new(o.x + x, o.y + y);
    Bit { piece: Piece { outline: Line::polygon([at(0.0, 0.0), at(long, 0.0), at(long, 6.0), at(0.0, 6.0)]), inner: vec![] }, notches: vec![] }
}

/// A front that ends at the seam to its side panel, and the panel.
pub fn panelled() -> [Bit; 2] {
    let node = |p: (f64, f64), a: (f64, f64), b: (f64, f64)| schnitt_kern::Node::new(p, a, b);
    let corner = |x: f64, y: f64| schnitt_kern::Node::corner((x, y));
    let front = vec![
        node((0.0, 8.0), (0.0, 8.0), (4.5, 8.0)),
        node((7.0, 0.0), (6.6, 5.0), (7.0, 0.0)),
        node((19.0, 4.5), (19.0, 4.5), (17.6, 8.5)),
        node((19.6, 19.0), (16.6, 15.5), (19.6, 19.0)),
        corner(18.2, 40.0),
        corner(21.0, 66.0),
        corner(0.0, 66.0),
    ];
    let panel = vec![
        node((40.0, 19.0), (40.0, 19.0), (42.4, 21.8)),
        node((50.0, 16.5), (47.5, 21.6), (50.0, 16.5)),
        corner(48.6, 40.0),
        corner(51.0, 66.0),
        corner(38.6, 66.0),
        corner(41.4, 40.0),
    ];
    let of = |nodes, notches| Bit { piece: Piece { outline: Line { nodes, closed: true }, inner: vec![] }, notches };
    [of(front, vec![Point::new(17.8, 14.0)]), of(panel, vec![])]
}

/// The front and the back of a blouse with short sleeves cut on.
pub fn cut_on() -> [Bit; 2] {
    let node = |p: (f64, f64), i: (f64, f64), o: (f64, f64)| schnitt_kern::Node::new(Point::from(p), Point::from(i), Point::from(o));
    let one = |neck: f64, x: f64| {
        let nodes = vec![
            node((0.0, neck), (6.0, neck), (0.0, neck)),
            node((0.0, 60.0), (0.0, 60.0), (0.0, 60.0)),
            node((24.0, 60.0), (24.0, 60.0), (24.0, 55.0)),
            node((21.5, 42.0), (22.0, 47.0), (21.5, 35.0)),
            node((30.0, 25.0), (25.0, 25.0), (30.0, 25.0)),
            node((38.0, 8.0), (38.0, 8.0), (28.0, 4.5)),
            node((8.0, 0.0), (18.0, 2.5), (7.5, neck * 0.6)),
        ];
        let outline = Line { nodes, closed: true }.turned(Affine::translate((x, 0.0)));
        Bit { piece: Piece { outline, inner: vec![] }, notches: vec![] }
    };
    [one(8.0, 0.0), one(3.0, 120.0)]
}

pub fn on_shoulder() -> Point {
    let m = front();
    m.at[0].midpoint(m.at[1])
}

fn node(p: (f64, f64), i: (f64, f64), o: (f64, f64)) -> schnitt_kern::Node {
    schnitt_kern::Node::new(p, i, o)
}

fn drawn(nodes: Vec<schnitt_kern::Node>, notches: Vec<Point>) -> Bit {
    Bit { piece: Piece { outline: Line { nodes, closed: true }, inner: vec![] }, notches }
}

fn corner(x: f64, y: f64) -> schnitt_kern::Node {
    schnitt_kern::Node::corner((x, y))
}

/// The two parts of a jacket sleeve as somebody draws them by hand: a flat corner between the cap and its longer seam, a
/// short end of the cap and of the hem as seams of their own, and a front seam that comes in below the armhole.
pub fn by_hand() -> [Bit; 2] {
    let upper = vec![
        corner(0.0, 24.0),
        node((2.6, 21.0), (1.8, 22.9), (2.6, 21.0)),
        node((13.0, 5.0), (7.0, 5.0), (17.5, 5.0)),
        node((24.5, 13.5), (22.7, 9.4), (24.4, 24.0)),
        node((22.0, 43.0), (23.8, 33.0), (20.4, 51.0)),
        corner(16.4, 66.0),
        corner(2.6, 64.0),
        corner(0.0, 64.1),
        corner(1.3, 42.0),
    ];
    let under = vec![
        corner(40.0, 24.0),
        node((42.2, 24.4), (41.4, 24.5), (47.5, 23.8)),
        node((53.2, 15.6), (51.0, 19.2), (53.8, 24.6)),
        node((54.8, 43.0), (55.6, 33.6), (54.0, 50.0)),
        corner(50.8, 66.0),
        corner(40.0, 64.1),
        corner(41.3, 42.0),
    ];
    [drawn(upper, vec![Point::new(13.0, 5.0)]), drawn(under, vec![])]
}

/// The front of [`body`] with its bust dart open in the shoulder.
pub fn in_shoulder() -> Bit {
    let mut made = body(0);
    let tip = Point::new(13.0, 20.0);
    let open = Affine::rotate_about(0.14, tip);
    let nodes = &mut made.piece.outline.nodes;
    let mouth = nodes[1].p.lerp(nodes[2].p, 0.4);
    nodes[2] = schnitt_kern::Node::new(open * nodes[2].p, open * nodes[2].p, open * nodes[2].h_out);
    let there = open * mouth;
    nodes.splice(2..2, [corner(mouth.x, mouth.y), corner(tip.x, tip.y), corner(there.x, there.y)]);
    made
}

/// The front of [`panelled`] as tailors cut it, with a pocket whose edges are not equally long in the seam to the side panel.
pub fn with_pocket() -> Bit {
    let [mut made, _] = panelled();
    made.piece.outline.nodes.splice(5..5, [corner(18.6, 44.0), corner(9.0, 45.4), corner(17.4, 45.0)]);
    made
}
