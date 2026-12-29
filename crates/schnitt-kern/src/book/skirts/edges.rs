//! An outline put together edge by edge, which knows for each edge the one of the clicked piece it was.

use kurbo::{Affine, ParamCurve, Point};

use crate::book::NO_ROOM;
use crate::made::curve::{along, chain, closed, part};
use crate::measure::{length, segment_length};
use crate::pleats::{Laid, Mark, Pleat, lay};
use crate::shape::{Line, Node, Piece, crosses_itself};
use crate::skirts::{Half, Read, arrives, first, last, through};
use crate::split::crossings;

/// Edges shorter than this are left out (cm).
const NONE: f64 = 1e-5;

pub(super) struct Edges {
    /// The skirt as it was read, or without its darts, and the clicked piece's segment for each of its own.
    flat: Line,
    old: Vec<Option<usize>>,
    lines: Vec<Line>,
    from: Vec<Option<usize>>,
    /// For each segment the number of the edge it belongs to.
    edge: Vec<usize>,
}

/// An outline with its pleats laid out, still in the skirt's frame.
#[derive(Clone)]
pub(super) struct Pleated {
    pub outline: Line,
    pub from: Vec<Option<usize>>,
    pub edge: Vec<usize>,
    pub inner: Vec<(Line, usize)>,
    pub pleats: Vec<Laid>,
}

impl Edges {
    pub fn of(read: &Read, half: &Half) -> Self {
        Self { flat: half.outline(), old: read.segments(half, &[]), lines: vec![], from: vec![], edge: vec![] }
    }

    /// The clicked piece's segment that the place `p` lies on.
    fn on(&self, p: Point) -> Option<usize> {
        self.flat.nearest(p).and_then(|n| self.old.get(n.seg).copied().flatten())
    }

    fn add(&mut self, line: Line, from: Vec<Option<usize>>) {
        if length(&line) > NONE {
            self.edge.extend(from.iter().map(|_| self.lines.len()));
            self.from.extend(from);
            self.lines.push(line);
        }
    }

    /// An edge the piece had, moved `by`.
    pub fn old(&mut self, line: &Line, by: Affine) {
        let from = line.iter_segments().map(|s| self.on(s.eval(0.5))).collect();
        self.add(line.turned(by), from);
    }

    /// Edges the piece had, told by `from`, moved `by`.
    pub fn carried(&mut self, line: &Line, from: &[Option<usize>], by: Affine) {
        self.add(line.turned(by), from.to_vec());
    }

    /// An edge that is new.
    pub fn fresh(&mut self, line: Line) {
        let from = vec![None; line.segments()];
        self.add(line, from);
    }

    /// The outline closed, whole and without crossing itself.
    pub fn closed(self) -> Result<Pleated, String> {
        let outline = closed(&self.lines);
        if outline.segments() != self.from.len() || crosses_itself(&outline) {
            return Err(NO_ROOM.into());
        }
        Ok(Pleated { outline, from: self.from, edge: self.edge, inner: vec![], pleats: vec![] })
    }
}

impl Pleated {
    /// With `pleats` in it. The part that `hold` lies on stays.
    pub fn laid(self, pleats: &[Pleat], inner: Vec<Line>, hold: Point) -> Result<Self, String> {
        let made = lay(&Piece { outline: self.outline, inner }, pleats, Some(hold), 0.05).map_err(|e| e.to_string())?;
        if crosses_itself(&made.outline) {
            return Err(NO_ROOM.into());
        }
        Ok(Self {
            from: made.from.iter().map(|i| self.from.get(*i).copied().flatten()).collect(),
            edge: made.from.iter().map(|i| self.edge.get(*i).copied().unwrap_or(usize::MAX)).collect(),
            outline: made.outline,
            inner: made.inner.into_iter().map(|i| (i.line, i.from)).collect(),
            pleats: made.pleats,
        })
    }

    /// How long the edges `which` are together once the pleats are laid.
    pub fn seen(&self, which: impl Fn(usize) -> bool) -> f64 {
        let hidden = |p: Point| {
            let on = |l: &Line| l.nearest(p).is_some_and(|n| n.distance < 1e-6);
            self.pleats.iter().flat_map(|l| &l.layers).any(|l| on(&l.outline))
        };
        let own = |i: usize| self.edge.get(i).is_some_and(|e| which(*e));
        let middle = |i: usize| self.outline.segment(i).map(|s| s.eval(0.5));
        (0..self.outline.segments()).filter(|i| own(*i) && !middle(*i).is_some_and(hidden)).map(|i| segment_length(&self.outline, i)).sum()
    }

    /// How long the edges `which` are together on the cut piece.
    pub fn length_of(&self, which: impl Fn(usize) -> bool) -> f64 {
        self.edge.iter().enumerate().filter(|(_, e)| which(**e)).map(|(i, _)| segment_length(&self.outline, i)).sum()
    }

    /// The edge `which`, which nothing is sewn to, drawn anew as one curve over its pleats: from its start as
    /// far as `keep` it stays. The lines of the pleats end on it.
    pub fn evened(&mut self, which: usize, keep: Point) -> Result<(), String> {
        let own: Vec<usize> = (0..self.edge.len()).filter(|i| self.edge.get(*i) == Some(&which)).collect();
        let (Some(a), Some(b)) = (own.first().copied(), own.last().copied()) else { return Err(NO_ROOM.into()) };
        if own.len() != b + 1 - a {
            return Err(NO_ROOM.into());
        }
        let old = Line { nodes: (a..=b + 1).filter_map(|i| self.outline.nodes.get(i % self.outline.nodes.len()).copied()).collect(), closed: false };
        let from = along_to(&old, keep).ok_or(NO_ROOM)?;
        // Over each part between two pleats it goes through its middle.
        let corners = |l: &Laid| {
            let ends = l.marks.iter().filter(|(m, _)| *m != Mark::Hidden).filter_map(|(_, l)| l.nodes.last());
            ends.filter_map(|n| along_to(&old, n.p)).collect::<Vec<_>>()
        };
        let mut at: Vec<f64> = self.pleats.iter().flat_map(corners).collect();
        at.extend([from, length(&old)]);
        at.sort_by(f64::total_cmp);
        let mut places = vec![along(&old, from)];
        places.extend(at.chunks(2).skip(1).filter_map(|c| Some(along(&old, 0.5 * (c.first()? + c.last()?)))));
        places.pop();
        places.push(last(&old));
        let kept = part(&old, 0.0, from);
        let way = |i: usize| match (i.checked_sub(1).and_then(|k| places.get(k)), places.get(i), places.get(i + 1)) {
            (None, ..) => arrives(&kept),
            (Some(a), Some(b), Some(c)) => ((*b - *a).normalize() + (*c - *b).normalize()).normalize(),
            _ => arrives(&old),
        };
        let curve = through(&places.iter().enumerate().map(|(i, p)| (*p, way(i))).collect::<Vec<_>>());
        let new = chain(&[kept, curve]);
        let mut nodes: Vec<Node> = self.outline.nodes.get(..a).unwrap_or(&[]).to_vec();
        let (mut one, more) = (new.nodes.first().copied().ok_or(NO_ROOM)?, new.nodes.get(1..).unwrap_or(&[]));
        one.h_in = self.outline.nodes.get(a).map_or(one.p, |n| n.h_in);
        one.divides = self.outline.nodes.get(a).is_some_and(|n| n.divides);
        nodes.push(one);
        nodes.extend_from_slice(more);
        let rest = self.outline.nodes.get(b + 1..).unwrap_or(&[]);
        let next = if rest.is_empty() { self.outline.nodes.first() } else { rest.first() }.copied();
        if let (Some(end), Some(next)) = (nodes.last_mut(), next) {
            (end.h_out, end.divides) = (next.h_out, next.divides);
        }
        if rest.is_empty() {
            let end = nodes.pop();
            nodes.first_mut().into_iter().zip(end).for_each(|(n, end)| n.h_in = end.h_in);
        }
        nodes.extend_from_slice(rest.get(1..).unwrap_or(&[]));
        let count = new.segments();
        self.outline = Line { nodes, closed: true };
        self.from.splice(a..=b, std::iter::repeat_n(None, count));
        self.edge.splice(a..=b, std::iter::repeat_n(which, count));
        if crosses_itself(&self.outline) || self.outline.segments() != self.from.len() {
            return Err(NO_ROOM.into());
        }
        for l in &mut self.pleats {
            for (_, line) in &mut l.marks {
                let (from, to) = (first(line), last(line));
                let ray = Line::polyline([from, to + (to - from).normalize() * 15.0]);
                let end = crossings(&new, &ray).into_iter().min_by(|a, b| a.distance(to).total_cmp(&b.distance(to)));
                *line = Line::polyline([from, end.unwrap_or(to)]);
            }
            l.notches.retain(|p| old.nearest(*p).is_none_or(|n| n.distance > 0.1));
        }
        Ok(())
    }

    pub fn notches(&self) -> Vec<Point> {
        self.pleats.iter().flat_map(|l| l.notches.iter().copied()).collect()
    }
}

/// How far along `line` it first meets the upright at `x`.
pub(super) fn at_x(line: &Line, x: f64) -> Option<f64> {
    let upright = Line::polyline([(x, -300.0), (x, 600.0)]);
    crossings(line, &upright).into_iter().filter_map(|p| along_to(line, p)).min_by(f64::total_cmp)
}

/// How far along `line` the place on it nearest to `p` is.
pub(super) fn along_to(line: &Line, p: Point) -> Option<f64> {
    let n = line.nearest(p)?;
    Some((0..n.seg).map(|i| segment_length(line, i)).sum::<f64>() + line.into_segment(&n))
}

/// `line` divided `cm` along it.
pub(super) fn halves(line: &Line, cm: f64) -> [Line; 2] {
    [part(line, 0.0, cm), part(line, cm, length(line))]
}
