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

/// The front and the back of an overall.
pub fn whole() -> [Bit; 2] {
    let front = Bit { notches: vec![Point::new(18.9, 13.6)], piece: super::overalls::overall_front() };
    [front, bit(super::overalls::overall_back())]
}

pub const NECK: Click = (0, (4.6, -0.9));

pub const NECK_BACK: Click = (1, (4.4, 0.3));
pub const SIDES: [Click; 2] = [(0, (22.9, 40.0)), (1, (17.0, 42.0))];

/// The front once `kind` was done on it.
pub fn after(c: &Case) -> Bit {
    let o = made(c);
    let new = &o.changes[0];
    let inner = new.inner.iter().flatten().map(|i| i.line.clone()).collect();
    Bit { piece: Piece { outline: new.outline.clone().unwrap(), inner }, notches: vec![] }
}

/// A sleeve in one piece, a click on its cap and one on its hem.
pub fn sleeve() -> (Bit, Point, Point) {
    let m = super::laid::arm();
    let on = |a: usize, b: usize, t: f64| m.piece.outline.nearest(m.at[a].lerp(m.at[b], t)).unwrap().p;
    let (cap, hem) = (on(0, 1, 0.2), on(5, 6, 0.3));
    (Bit { notches: [1, 0, 2].map(|i| m.at[i]).to_vec(), piece: m.piece }, cap, hem)
}

/// Half a front whose centre lies on the fold.
pub fn pullover() -> Bit {
    bit(super::bodies::front())
}

/// The front and the back of a bodice with a dart at the waist: cut out of the front, drawn on the back.
pub fn bodices() -> [Bit; 2] {
    let (mut front, mut back) = (super::bodies::front(), super::bodies::back());
    let dart = [(10.6, 43.0), (9.0, 20.0), (7.4, 43.0)].map(Node::corner);
    let at = front.outline.nodes.len() - 1;
    front.outline.nodes.splice(at..at, dart);
    back.inner.push(Line::polyline([(8.0, 43.0), (9.5, 24.0), (11.0, 43.0)]));
    [front, back].map(bit)
}
