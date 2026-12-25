//! Making a whole piece of a half one that lies on the fold: the piece is mirrored at one of its
//! straight seams, or at one straight stretch of an edge that bends. That is no edge of the whole piece
//! any more. Where the rest of the edge lies beyond the fold, the two halves lie on each other
//! ([`crate::overlap`]); the outline is made all the same, to be corrected by hand.

use kurbo::{Affine, Point};

use crate::measure::{Bend, Seam, bend_of, directions, seams, segment_length};
use crate::shape::{Line, Node, Piece, SAME, STRAIGHT, bend};

/// How near the fold a line must end to go on in its mirror image (cm).
const TOUCH: f64 = 1e-3;
/// The edge bends less than this at a point that isn't a corner (radians).
const FLAT: f64 = 0.01;
/// A straight stretch shorter than this, with more of the edge beside it, is a bit of a curve drawn in
/// straight pieces (cm).
const SHORTEST: f64 = 1.0;

/// Why a piece can't be unfolded.
#[derive(Clone, Copy, Debug, PartialEq, thiserror::Error)]
pub enum UnfoldError {
    #[error("The piece has no closed outline")]
    NoOutline,
    #[error("The fold must be a straight seam")]
    NotStraight,
    #[error("The edge is curved here. Click a straight stretch of it")]
    Curved,
    #[error(
        "This edge is not straight: it bends most {:.1} cm from its upper end. Move the point there until the edge is straight, or divide the piece there",
        .0.from_top
    )]
    Bends(Bend),
}

/// A whole piece made of a half one.
#[derive(Clone, Debug, PartialEq)]
pub struct Unfolded {
    pub piece: Piece,
    /// The line of the half piece that each line comes from.
    pub from: Vec<usize>,
    /// For each segment of the outline, the segment of the half piece's that it is or mirrors.
    pub segments: Vec<usize>,
    /// Where the fold was.
    pub fold: (Point, Point),
    /// The mirroring.
    pub by: Affine,
}

/// The straight stretch of a closed `outline` that segment `seg` lies on, as long as it goes on straight:
/// its whole seam, or the part of it up to where the edge bends, even if only a little.
pub fn stretch_at(outline: &Line, seg: usize) -> Result<Seam, UnfoldError> {
    let all = seams(outline);
    if !outline.closed || all.len() < 2 {
        return Err(UnfoldError::NoOutline);
    }
    let n = outline.nodes.len();
    let whole = all.iter().find(|s| crate::allowance::keep::holds(outline, s, seg)).ok_or(UnfoldError::NoOutline)?;
    if is_straight(outline, whole) {
        return Ok(*whole);
    }
    let of = |from: usize, to: usize| {
        let (start, end) = (outline.nodes.get(from)?.p, outline.nodes.get(to)?.p);
        let count = (to + n - from) % n;
        let length = (0..count).map(|k| segment_length(outline, (from + k) % n)).sum();
        Some(Seam { from, to, start, end, length }).filter(|s| is_straight(outline, s))
    };
    let mut stretch = of(seg, (seg + 1) % n).ok_or(UnfoldError::Curved)?;
    while let Some(longer) = Some(stretch.from).filter(|f| *f != whole.from).and_then(|f| of((f + n - 1) % n, stretch.to)) {
        stretch = longer;
    }
    while let Some(longer) = Some(stretch.to).filter(|t| *t != whole.to).and_then(|t| of(stretch.from, (t + 1) % n)) {
        stretch = longer;
    }
    if stretch.length < SHORTEST { Err(UnfoldError::Curved) } else { Ok(stretch) }
}

/// Does the stretch `s` of `outline` lie on the straight line between its ends?
fn is_straight(outline: &Line, s: &Seam) -> bool {
    let v = s.end - s.start;
    let length = v.hypot();
    let off = |p: Point| v.cross(p - s.start) / length.max(SAME);
    let n = outline.nodes.len();
    let mut on = (0..count(outline, s)).filter_map(|k| outline.segment((s.from + k) % n));
    length >= 10.0 * SAME && on.all(|c| bend(&c) <= STRAIGHT && off(c.p3).abs() <= STRAIGHT)
}

/// How many segments the stretch `s` has.
fn count(outline: &Line, s: &Seam) -> usize {
    if s.to > s.from { s.to - s.from } else { s.to + outline.nodes.len() - s.from }
}

/// Unfold `piece` at its seam number `seam` (as [`seams`] counts them), which must be straight as a whole.
pub fn unfold(piece: &Piece, seam: usize) -> Result<Unfolded, UnfoldError> {
    let outline = &piece.outline;
    let all = seams(outline);
    let Some(s) = all.get(seam).filter(|_| outline.closed && all.len() > 1) else { return Err(UnfoldError::NoOutline) };
    if !is_straight(outline, s) {
        return Err(bend_of(outline, s).map_or(UnfoldError::NotStraight, UnfoldError::Bends));
    }
    unfold_at(piece, s)
}

/// Unfold `piece` at the straight stretch `s` of its outline, as [`stretch_at`] finds it. What is left of
/// the edge beside it is an edge of both halves, which go on from the ends of the stretch.
pub fn unfold_at(piece: &Piece, s: &Seam) -> Result<Unfolded, UnfoldError> {
    let outline = &piece.outline;
    let n = outline.nodes.len();
    if !outline.closed || s.from >= n || s.to >= n || count(outline, s) >= n {
        return Err(UnfoldError::NoOutline);
    }
    if !is_straight(outline, s) {
        return Err(UnfoldError::Curved);
    }
    let (a, b) = (s.start, s.end);
    let count = count(outline, s);
    let v = b - a;
    let off = |p: Point| v.cross(p - a) / v.hypot();
    let by = Affine::reflect(a, v);
    // The half's edge from the fold's end round to its start, then the same mirrored, backwards.
    let edge: Vec<Node> = (0..=n - count).filter_map(|k| outline.nodes.get((s.to + k) % n).copied()).collect();
    let mirrored = |k: &Node| {
        let m = k.turned(by);
        Node { h_in: m.h_out, h_out: m.h_in, ..m }
    };
    let last = edge.len().saturating_sub(1);
    let mut nodes: Vec<Node> = vec![];
    let mut segments = vec![];
    // At the ends of the fold the edge goes over into its mirror image.
    let joined = |arrive: Node, leave: Node| {
        let new = Node { p: arrive.p, h_in: arrive.h_in, h_out: leave.h_out, smooth: false };
        let line = Line { nodes: vec![Node::corner(arrive.h_in), new, Node::corner(leave.h_out)], closed: true };
        let flat = matches!(directions(&line, 1), (Some(x), Some(y)) if x.cross(y).atan2(x.dot(y)).abs() < FLAT);
        Node { smooth: flat && new.h_in != new.p && new.h_out != new.p, ..new }
    };
    for (k, node) in edge.iter().enumerate() {
        nodes.push(match k {
            0 => joined(Node { h_in: mirrored(node).h_in, ..*node }, *node),
            _ if k == last => joined(*node, Node { h_out: mirrored(node).h_out, ..*node }),
            _ => *node,
        });
        if k < last {
            segments.push((s.to + k) % n);
        }
    }
    for k in (1..last).rev() {
        segments.push((s.to + k) % n);
        nodes.extend(edge.get(k).map(mirrored));
    }
    segments.push(s.to % n);
    let mut inner = vec![];
    let mut from = vec![];
    for (i, line) in piece.inner.iter().enumerate() {
        let lies = |k: &Node| off(k.p).abs() < TOUCH && off(k.h_in).abs() < TOUCH && off(k.h_out).abs() < TOUCH;
        if line.nodes.iter().all(lies) {
            inner.push(line.clone());
            from.push(i);
            continue;
        }
        let image = Line { nodes: line.nodes.iter().rev().map(mirrored).collect(), closed: line.closed };
        let ends = |k: Option<&Node>| !line.closed && k.is_some_and(|k| off(k.p).abs() < TOUCH);
        // A line that ends on the fold goes on beyond it.
        let whole = |first: &Line, second: &Line| {
            let mut nodes = first.nodes.clone();
            if let (Some(end), Some(start)) = (nodes.last_mut(), second.nodes.first()) {
                *end = joined(*end, *start);
            }
            nodes.extend(second.nodes.iter().skip(1));
            Line { nodes, closed: false }
        };
        match (ends(line.nodes.first()), ends(line.nodes.last())) {
            (_, true) => inner.push(whole(line, &image)),
            (true, false) => inner.push(whole(&image, line)),
            _ => {
                inner.extend([line.clone(), image]);
                from.push(i);
            }
        }
        from.push(i);
    }
    Ok(Unfolded { piece: Piece { outline: Line { nodes, closed: true }, inner }, from, segments, fold: (a, b), by })
}
