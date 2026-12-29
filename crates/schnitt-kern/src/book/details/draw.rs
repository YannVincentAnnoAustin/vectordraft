//! What the closures and details are drawn with, and how a kind of them is put down.

use kurbo::{Affine, ParamCurve, ParamCurveArclen, Point, Vec2};

use crate::book::{Ask, Drawn, Field, Kind, Look, Part, Taken};
use crate::meet::inside;
use crate::shape::{Line, Node};

pub type Res<T> = Result<T, String>;

pub const NO_SEAM: &str = "Click a seam of a closed piece";
/// What is said when a place cannot be found on the piece with these measures.
pub const MOVE: &str = "The seam is too short for these measures";

pub const FOLD: &str = "Umbruch";
pub const STITCH: &str = "Stepplinie";
pub const BUTTON: &str = "Knöpfe";
pub const HOLE: &str = "Knopflöcher";

/// Half the size of the cross where a button is sewn on (cm).
const CROSS: f64 = 0.3;
/// How far a buttonhole reaches beyond the button's middle, so that the button sits where it is drawn (cm).
pub const PAST: f64 = 0.3;

/// How far the handles of a quarter circle reach, for a radius of 1.
const QUARTER: f64 = 0.552_284_749_830_793_6;

pub fn kind((key, label): (&'static str, &'static str), chapter: &'static str, about: &'static str, asks: Vec<Ask>, fields: Vec<Field>) -> Kind {
    Kind { key, label, chapter, about, asks, fields }
}

pub const fn other() -> Field {
    Field::tick("other", "Start from the Other End", false)
}

pub fn drawn(line: Line, name: &'static str, look: Look) -> Drawn {
    Drawn { line, name, look }
}

pub fn fold(a: Point, b: Point) -> Drawn {
    drawn(Line::polyline([a, b]), FOLD, Look::Fold)
}

pub fn stitch(line: Line) -> Drawn {
    drawn(line, STITCH, Look::Help)
}

/// A button: two strokes across each other.
pub fn button(p: Point, along: Vec2) -> [Drawn; 2] {
    let (u, v) = (along.normalize() * CROSS, Vec2::new(-along.y, along.x).normalize() * CROSS);
    [Line::polyline([p - u, p + u]), Line::polyline([p - v, p + v])].map(|l| drawn(l, BUTTON, Look::Plain))
}

/// A buttonhole `long` for the button at `p`; `beyond` leads to its end that is nearer to the button.
pub fn hole(p: Point, beyond: Vec2, long: f64) -> Drawn {
    let v = beyond.normalize();
    drawn(Line::polyline([p + v * PAST, p + v * (PAST - long)]), HOLE, Look::Plain)
}

/// A hole that is drilled or punched: a circle with a cross in it.
pub fn drill(p: Point, across: f64, name: &'static str) -> [Drawn; 3] {
    let r = 0.5 * across;
    let round = |k: i32| {
        let u = Vec2::from_angle(f64::from(k) * std::f64::consts::FRAC_PI_2);
        let h = Vec2::new(-u.y, u.x) * (r * QUARTER);
        Node { smooth: true, ..Node::new(p + r * u, p + r * u - h, p + r * u + h) }
    };
    let ring = Line { nodes: (0..4).map(round).collect(), closed: true };
    let (x, y) = (Vec2::new(r, 0.0), Vec2::new(0.0, r));
    [ring, Line::polyline([p - x, p + x]), Line::polyline([p - y, p + y])].map(|l| drawn(l, name, Look::Plain))
}

/// A rectangle from the origin to the right and down.
pub fn rect(wide: f64, high: f64) -> Line {
    Line::polygon([(0.0, 0.0), (wide, 0.0), (wide, high), (0.0, high)])
}

/// From x and y to a place on a piece: x runs along `x` from `at`, y along `y`.
pub fn frame(at: Point, x: Vec2, y: Vec2) -> Affine {
    Affine::new([x.x, x.y, y.x, y.y, at.x, at.y])
}

/// `count` places from `first` to `last`, evenly spaced; the one there is lies at `first`.
pub fn spaced(first: f64, last: f64, count: usize) -> Vec<f64> {
    let each = if count > 1 { (last - first) / (count - 1) as f64 } else { 0.0 };
    (0..count).map(|k| first + each * k as f64).collect()
}

/// Are all points of `line` on the piece or its edge?
pub fn on_piece(outline: &Line, line: &Line) -> bool {
    let region = outline.to_path();
    line.nodes.iter().all(|n| inside(&region, n.p) || outline.nearest(n.p).is_some_and(|p| p.distance < 0.05))
}

/// Cut `count` times, with its grain through its middle along `grain`.
pub fn cut(mut part: Part, count: usize, grain: Vec2) -> Part {
    part.count = count;
    part.grain = Some((crate::book::clicks::within(&part.outline), grain));
    part
}

/// The piece that all these clicks are on.
pub fn same_piece(a: &Taken, b: &Taken) -> Res<()> {
    if a.piece == b.piece { Ok(()) } else { Err("These two seams must be on the same piece".into()) }
}

pub fn other_piece(a: &Taken, b: &Taken) -> Res<()> {
    if a.piece == b.piece { Err("These two seams must be on two pieces".into()) } else { Ok(()) }
}

/// A closed outline with its corners at these places rounded off, from `reach` before to `reach` behind each.
/// The arcs take the place of no segment of the old outline.
pub fn rounded((mut line, mut from): super::edge::Bit, corners: &[Point], reach: f64) -> Res<super::edge::Bit> {
    const TIGHT: &str = "The corners cannot be this round here";
    let put = |line: &mut Line, from: &mut Vec<Option<usize>>, seg: usize, at_end: bool| {
        let c = line.segment(seg)?;
        let long = c.arclen(1e-6);
        if long < reach + 0.01 {
            return None;
        }
        let p = c.eval(c.inv_arclen(if at_end { long - reach } else { reach }, 1e-7));
        let on = Line { nodes: vec![Node::new(c.p0, c.p0, c.p1), Node::new(c.p3, c.p2, c.p3)], closed: false }.nearest(p)?;
        let i = line.insert(seg, on.t)?;
        from.insert(seg + 1, from.get(seg).copied().flatten());
        Some(i)
    };
    for p in corners {
        let at = line.nodes.iter().position(|n| n.p.distance(*p) < 1e-5).ok_or(TIGHT)?;
        let n = line.nodes.len();
        put(&mut line, &mut from, at, false).ok_or(TIGHT)?;
        // The corner stays where it is in the list, unless the edge before it is the last one.
        let before = (at + n) % (n + 1);
        put(&mut line, &mut from, before, true).ok_or(TIGHT)?;
        let at = line.nodes.iter().position(|n| n.p.distance(*p) < 1e-5).ok_or(TIGHT)?;
        let n = line.nodes.len();
        for k in [(at + n - 1) % n, (at + 1) % n] {
            let node = line.nodes.get_mut(k).ok_or(TIGHT)?;
            let to = node.p + (*p - node.p) * QUARTER;
            if k == (at + 1) % n {
                node.h_in = to;
            } else {
                node.h_out = to;
            }
            node.smooth = true;
        }
        line.nodes.remove(at);
        // Two halves of the corner become one arc.
        let first = (at + n - 1) % n;
        if let Some(f) = from.get_mut(first) {
            *f = None;
        }
        from.remove(at);
    }
    Ok((line, from))
}
