//! Putting a drawn line in place of a stretch of an edge.

use kurbo::Point;

use super::ClosedError;
use super::carve::{Region, carve, finite};
use crate::cut::{node, place};
use crate::measure::{directions, segment_length};
use crate::shape::{Line, Node, Piece, SAME, backwards};
use crate::split;

/// A corner that lies this near to the straight way past it is none (cm).
const STRAIGHT_ON: f64 = 1e-3;

/// `outline` with `line` as its edge between the line's ends, which lie on the outline or no farther
/// than `reach` from it. The line takes the place of the shorter way between them, and may lie inside or
/// outside the piece. An end beside the outline, as on a seam that goes on beyond its corner, is joined
/// to it straight.
pub fn replaced(outline: &Line, line: &Line, reach: f64) -> Result<Line, ClosedError> {
    let mut outline = outline.clone();
    let (Some(a), Some(b)) = (line.nodes.first().map(|n| n.p), line.nodes.last().map(|n| n.p)) else { return Err(ClosedError::OffEdge) };
    if line.closed || !outline.closed || !finite(line) || !finite(&outline) {
        return Err(ClosedError::OffEdge);
    }
    let mut on = |p: Point| place(&mut outline, p, reach).map(|i| (i, node(&outline, i).p)).ok_or(ClosedError::OffEdge);
    let (first, second) = (on(a)?, on(b)?);
    let n = outline.nodes.len();
    // The second place may have moved the first one on.
    let from = if node(&outline, first.0).p == first.1 { first.0 } else { first.0 + 1 };
    let to = second.0;
    if from == to {
        return Err(ClosedError::OffEdge);
    }
    let long = |from: usize, to: usize| (0..(to + n - from) % n).map(|k| segment_length(&outline, (from + k) % n)).sum::<f64>();
    let (new, from, to) = if long(from, to) <= long(to, from) { (line.clone(), from, to) } else { (backwards(line), to, from) };
    // From the end of the new edge round to its start.
    let mut nodes: Vec<Node> = (0..=(from + n - to) % n).filter_map(|k| outline.nodes.get((to + k) % n).copied()).collect();
    let last = new.nodes.len().saturating_sub(1);
    let (Some(start), Some(end)) = (new.nodes.first().copied(), new.nodes.last().copied()) else { return Err(ClosedError::OffEdge) };
    let count = nodes.len();
    let old = Line { nodes: nodes.clone(), closed: false };
    if let Some(k) = nodes.last_mut() {
        if k.p.distance(start.p) < SAME {
            *k = Node { h_out: if start.h_out == start.p { k.p } else { start.h_out }, smooth: false, ..*k };
        } else {
            let on = k.without_out();
            *k = on;
            if goes_on(directions(&old, count - 1).0, on, start.p) {
                nodes.pop();
            }
            nodes.push(start.without_in());
        }
    }
    let kept = nodes.first().copied().unwrap_or(end);
    nodes.extend(new.nodes.get(1..last).unwrap_or(&[]));
    if kept.p.distance(end.p) < SAME {
        if let Some(k) = nodes.first_mut() {
            *k = Node { h_in: if end.h_in == end.p { k.p } else { end.h_in }, smooth: false, ..*k };
        }
    } else {
        if goes_on(directions(&old, 0).1.map(|v| -v), Node { h_in: kept.h_out, ..kept }, end.p) {
            nodes.remove(0);
        } else if let Some(k) = nodes.first_mut() {
            *k = k.without_in();
        }
        nodes.push(end.without_out());
    }
    Ok(Line { nodes, closed: true })
}

/// Does the straight edge that arrives at `corner` in the direction `way` run on to `p`?
fn goes_on(way: Option<kurbo::Vec2>, corner: Node, p: Point) -> bool {
    way.is_some_and(|v| corner.h_in == corner.p && v.cross(p - corner.p).abs() < STRAIGHT_ON && v.dot(p - corner.p) > 0.0)
}

/// `piece` with a dart that is drawn on it from the edge to a tip cut out: its legs are the edge then,
/// and the dart can be closed. What is drawn on the cloth between them falls away.
pub fn cut_out(piece: &Piece, dart: &split::Dart) -> Result<Piece, ClosedError> {
    let [a, b] = &dart.legs;
    if dart.other.is_some() {
        return Err(ClosedError::NoDart);
    }
    let mut edge = backwards(a);
    edge.nodes.extend(b.nodes.iter().skip(1));
    if let (Some(k), Some(out)) = (edge.nodes.get_mut(a.nodes.len().saturating_sub(1)), b.nodes.first()) {
        *k = Node { h_out: out.h_out, smooth: false, ..*k };
    }
    let outline = replaced(&piece.outline, &edge, 0.05)?;
    let cloth = Region::between(a, b);
    let on_leg = |p: Point| [a, b].iter().any(|l| l.nearest(p).is_some_and(|n| n.distance < 1e-3));
    let mut inner = vec![];
    for line in &piece.inner {
        let parts = carve(line, &[a.clone(), b.clone()], &|p| usize::from(cloth.holds(p) || on_leg(p)));
        inner.extend(parts.into_iter().filter(|p| p.0 == 0).map(|p| p.1));
    }
    Ok(Piece { outline, inner })
}
