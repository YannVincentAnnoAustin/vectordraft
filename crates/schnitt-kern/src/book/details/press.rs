//! Signs for the iron: crosses where an edge is stretched, two dashed arcs where it is shrunk.

use kurbo::{Point, Vec2};

use super::draw::{Res, drawn, kind};
use super::edge::walk;
use crate::book::{Ask, Change, Field, Kind, Look, Outcome, Pick, Unit, Work};
use crate::lay_on::run::between;
use crate::measure::length;
use crate::shape::{Line, Node, inside};

pub const KEY: &str = "pressing";

pub fn kinds() -> Vec<Kind> {
    vec![kind(
        (KEY, "Signs for Stretching and Shrinking"),
        super::marks::CHAPTER,
        "Crosses where the iron stretches the edge, or dashed arcs where it shrinks the edge.",
        vec![Ask::one(Pick::Edge, "Where it begins"), Ask::one(Pick::Edge, "Where it ends")],
        vec![
            Field::choice("iron", "What Is Done", &[("stretch", "Stretch"), ("shrink", "Shrink")]),
            Field::count("crosses", "Number of Crosses", 3.0, 1.0, 12.0).with("iron", 0),
            Field::cm("cross", "Size of a Cross", 1.2, 0.4, 4.0).with("iron", 0),
            Field::cm("inside", "Crosses Inside the Edge by", 1.75, 0.3, 10.0).with("iron", 0),
            Field::cm("deep", "Arcs Reach in by", 2.7, 0.8, 12.0).with("iron", 1),
        ],
    )]
}

/// The edge between two places on it, the shorter way.
fn edge_between(outline: &Line, a: Point, b: Point) -> Option<Line> {
    let mut line = outline.clone();
    let mut put = |p: Point| {
        let n = line.nearest(p)?;
        line.insert(n.seg, n.t);
        Some(n.p)
    };
    let ends = [put(a)?, put(b)?];
    let node = |p: Point| line.nodes.iter().enumerate().min_by(|a, b| a.1.p.distance(p).total_cmp(&b.1.p.distance(p))).map(|(i, _)| i);
    let [a, b] = ends;
    let (i, k) = (node(a)?, node(b)?);
    let ways = [between(&line, i, k), between(&line, k, i)];
    ways.into_iter().filter(|l| l.segments() > 0).min_by(|p, q| length(p).total_cmp(&length(q)))
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    const NEAR: &str = "Click two places on the edge that are farther apart";
    const OUT: &str = "The signs would lie beside the piece: make them smaller";
    let (Some((a, given)), Some((b, _))) = (w.taken(0), w.taken(1)) else { return Err(super::draw::NO_SEAM.into()) };
    if a.piece != b.piece {
        return Err("Click both places on the same piece".into());
    }
    let outline = &given.piece.outline;
    let run = edge_between(outline, a.at, b.at).ok_or(NEAR)?;
    let long = length(&run);
    if long < 2.0 {
        return Err(NEAR.into());
    }
    let region = outline.to_path();
    // The way in at a place of the edge.
    let inwards = |cm: f64| {
        let (p, v) = walk(&run, cm);
        let square = Vec2::new(-v.y, v.x);
        (p, v, if inside(&region, p + square * 0.05) { square } else { -square })
    };
    let mut change = Change { piece: a.piece, ..Change::default() };
    if w.count("iron") == 0 {
        let count = w.count("crosses");
        let half = 0.5 * w.get("cross") * std::f64::consts::FRAC_1_SQRT_2;
        for k in 0..count {
            let (p, v, into) = inwards(long * (k as f64 + 0.5) / count as f64);
            let c = p + into * w.get("inside");
            for u in [v + into, v - into] {
                let arm = u * half;
                change.lines.push(drawn(Line::polyline([c - arm, c + arm]), "Dehnen", Look::Plain));
            }
        }
    } else {
        let deep = w.get("deep");
        if deep > 0.6 * long {
            return Err("The arcs are too deep for this stretch of the edge: make them flatter".into());
        }
        // The second arc is shorter and lies nearer to the edge.
        for (from, high) in [(0.0, deep), (0.14, 0.7 * deep)] {
            let beside = (0.18 * deep).min(0.5);
            let end = |t: f64| {
                let (p, _, into) = inwards(long * t);
                p + into * beside
            };
            let (p, q) = (end(from), end(1.0 - from));
            let (m, _, into) = inwards(0.5 * long);
            let top = m + into * high;
            let v = (q - p) * 0.27;
            let nodes = vec![
                Node::new(p, p, p + (top - v - p) * 0.55),
                Node { smooth: true, ..Node::new(top, top - v, top + v) },
                Node::new(q, q + (top + v - q) * 0.55, q),
            ];
            change.lines.push(drawn(Line { nodes, closed: false }, "Einbügeln", Look::Help));
        }
    }
    if change.lines.iter().any(|l| !super::draw::on_piece(outline, &l.line)) {
        return Err(OUT.into());
    }
    let mut made = Outcome::default();
    made.say("Length of this stretch", long, Unit::Cm);
    made.notes.push("The signs only tell what the iron does: the edge itself stays as it is");
    made.changes.push(change);
    Ok(made)
}
