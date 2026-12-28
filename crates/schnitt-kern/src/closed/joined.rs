//! Several pieces laid together at their seams, to draw across them. Afterwards every piece gets its
//! part of the lines, or the pieces stay together as one.

use kurbo::{Affine, ParamCurve, Point};

use super::ClosedError;
use super::carve::{Region, carve, extended, finite};
use super::star::sense;
use crate::cut::{EVENED, node, place};
use crate::measure::{length, segment_length};
use crate::shape::{Line, Node, Piece, backwards};

/// Two places on a seam of one of the pieces, usually its ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Side {
    pub piece: usize,
    pub ends: [Point; 2],
}

/// Two seams that are laid on each other: the first ends touch, and the second ones lie in the same
/// direction from there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Join {
    pub a: Side,
    pub b: Side,
    /// How far the second piece is moved on along the seam (cm, 0 lays the first ends on each other;
    /// less than 0 moves it back).
    pub slide: f64,
}

/// How a piece lies.
#[derive(Clone, Debug, PartialEq)]
pub struct Laid {
    /// How it was moved.
    pub by: Affine,
    /// It had to be turned over, as both pieces were drawn from the same side.
    pub mirrored: bool,
    /// The piece as it lies now.
    pub piece: Piece,
    /// How much longer its seam is than the one it lies at (cm), and how far the two are apart at most.
    pub longer: f64,
    pub apart: f64,
}

/// A seam of a laid piece, from its first end to its second.
#[derive(Clone, Debug)]
struct Seam {
    piece: usize,
    line: Line,
}

/// Pieces that lie together.
#[derive(Clone, Debug)]
pub struct Joined {
    pub pieces: Vec<Laid>,
    /// The seams that lie on each other, in the order the pieces were laid.
    seams: Vec<[Seam; 2]>,
}

/// The stretch of a closed `outline` between two places on it, the shorter way, from the first to the second.
fn stretch(outline: &mut Line, ends: [Point; 2], reach: f64) -> Result<Line, ClosedError> {
    if !outline.closed || !finite(outline) || !ends.iter().all(|p| p.is_finite()) {
        return Err(ClosedError::OffEdge);
    }
    let on = |outline: &mut Line, p: Point| place(outline, p, reach).map(|i| node(outline, i).p).ok_or(ClosedError::OffEdge);
    let (a, b) = (on(outline, ends[0])?, on(outline, ends[1])?);
    let (i, k) = run(outline, a, b).ok_or(ClosedError::OffEdge)?;
    let way = |from: usize, to: usize| cut_line(outline, from, to);
    let (ahead, back) = (way(i, k), way(k, i));
    Ok(if length(&ahead) <= length(&back) { ahead } else { backwards(&back) })
}

/// The points of `outline` at `a` and `b`. Where it comes by more than once, those nearest to each other.
fn run(outline: &Line, a: Point, b: Point) -> Option<(usize, usize)> {
    let at = |p: Point| (0..outline.nodes.len()).filter(|i| node(outline, *i).p.distance(p) < 1e-6).collect::<Vec<_>>();
    let n = outline.nodes.len();
    let near = |(i, k): &(usize, usize)| ((k + n - i) % n).min((i + n - k) % n);
    at(a).into_iter().flat_map(|i| at(b).into_iter().map(move |k| (i, k))).filter(|(i, k)| i != k).min_by_key(near)
}

fn cut_line(outline: &Line, from: usize, to: usize) -> Line {
    let n = outline.nodes.len().max(1);
    let mut nodes: Vec<Node> = (0..=(to + n - from) % n).map(|k| node(outline, (from + k) % n)).collect();
    if let Some(k) = nodes.first_mut() {
        *k = k.without_in();
    }
    if let Some(k) = nodes.last_mut() {
        *k = k.without_out();
    }
    Line { nodes, closed: false }
}

fn ends(line: &Line) -> Option<(Point, Point)> {
    Some((line.nodes.first()?.p, line.nodes.last()?.p))
}

/// On which side of `seam` the piece with this outline lies: 1 or -1.
fn side_of(outline: &Line, seam: &Line) -> f64 {
    let along = ends(seam).and_then(|(a, b)| run(outline, a, b)).is_some_and(|(i, k)| {
        let n = outline.nodes.len();
        let long = |from: usize, to: usize| (0..(to + n - from) % n).map(|d| segment_length(outline, (from + d) % n)).sum::<f64>();
        long(i, k) <= long(k, i)
    });
    sense(outline) * if along { 1.0 } else { -1.0 }
}

/// Lay `pieces` together at their seams. The first piece stays where it is; the others follow in the
/// order in which `joins` reach them. The ends of a seam lie on the edge or no farther than `reach` from it.
pub fn joined(pieces: &[Piece], joins: &[Join], reach: f64) -> Result<Joined, ClosedError> {
    let mut old: Vec<Piece> = pieces.to_vec();
    let mut laid: Vec<Option<Laid>> = old
        .iter()
        .enumerate()
        .map(|(i, p)| (i == 0).then(|| Laid { by: Affine::IDENTITY, mirrored: false, piece: p.clone(), longer: 0.0, apart: 0.0 }))
        .collect();
    let mut left: Vec<Join> = joins.to_vec();
    let mut seams = vec![];
    while !left.is_empty() {
        let known = |s: &Side| laid.get(s.piece).is_some_and(Option::is_some);
        let i = left.iter().position(|j| known(&j.a) != known(&j.b)).ok_or(ClosedError::NotSewn)?;
        let mut join = left.remove(i);
        if known(&join.b) {
            // The other way round it slides the other way.
            join = Join { a: join.b, b: join.a, slide: -join.slide };
        }
        let outline = |old: &mut Vec<Piece>, s: &Side| {
            let piece = old.get_mut(s.piece).ok_or(ClosedError::NoPiece)?;
            stretch(&mut piece.outline, s.ends, reach)
        };
        let (a, b) = (outline(&mut old, &join.a)?, outline(&mut old, &join.b)?);
        let (Some(first), Some(second)) = (laid.get(join.a.piece).cloned().flatten(), old.get(join.b.piece).cloned()) else {
            return Err(ClosedError::NoPiece);
        };
        let a = a.turned(first.by);
        let base = old.get(join.a.piece).ok_or(ClosedError::NoPiece)?.outline.turned(first.by);
        let ((p, q), (r, s)) = ends(&a).zip(ends(&b)).ok_or(ClosedError::OffEdge)?;
        let (v, w) = (q - p, s - r);
        if v.hypot() < 1e-2 || w.hypot() < 1e-2 || !join.slide.is_finite() {
            return Err(ClosedError::OffEdge);
        }
        let mirrored = side_of(&base, &a) == side_of(&second.outline, &b);
        let over = if mirrored { Affine::reflect(r, w) } else { Affine::IDENTITY };
        let to = p + v.normalize() * join.slide;
        let by = Affine::translate(to - r) * Affine::rotate_about(w.cross(v).atan2(w.dot(v)), r) * over;
        let b = b.turned(by);
        let apart =
            b.iter_segments().flat_map(|s| [0.25, 0.5, 0.75].map(|t| s.eval(t))).filter_map(|p| a.nearest(p)).map(|n| n.distance).fold(0.0, f64::max);
        let piece = Piece { outline: second.outline.turned(by), inner: second.inner.iter().map(|l| l.turned(by)).collect() };
        let one = Laid { by, mirrored: mirrored != first.mirrored, piece, longer: length(&b) - length(&a), apart };
        laid.iter_mut().skip(join.b.piece).take(1).for_each(|l| *l = Some(one.clone()));
        seams.push([Seam { piece: join.a.piece, line: a }, Seam { piece: join.b.piece, line: b }]);
    }
    // The first piece's outline has the points of its seams now, too.
    let pieces =
        laid.into_iter().zip(old).map(|(l, p)| l.map(|l| Laid { piece: Piece { outline: p.outline.turned(l.by), inner: l.piece.inner }, ..l }));
    Ok(Joined { pieces: pieces.collect::<Option<Vec<_>>>().ok_or(ClosedError::NotSewn)?, seams })
}

impl Joined {
    /// The parts of `drawn` that lie on each of the pieces, where the pieces were before they were laid
    /// together: a line across a seam is divided there. Where two pieces lie on each other both get it,
    /// and in a gap between two seams neither does.
    pub fn open(&self, drawn: &[Line]) -> Vec<Vec<super::Drawn>> {
        let regions: Vec<Region> = self.pieces.iter().map(|p| Region::new(p.piece.outline.clone())).collect();
        let gaps: Vec<Region> = self.seams.iter().map(|[a, b]| Region::between(&a.line, &b.line)).collect();
        let lies_on = |i: usize, p: Point| -> bool {
            let far = |k: usize| regions.get(k).map_or(f64::INFINITY, |r| r.far(p));
            let own = far(i);
            if own == 0.0 {
                return true;
            }
            let best = (0..regions.len()).map(far).fold(f64::INFINITY, f64::min);
            if best == 0.0 || own > best + 1e-9 || gaps.iter().any(|g| g.holds(p)) {
                return false;
            }
            // Beyond the end of a seam: on the piece's own side of it.
            let ties = self.seams.iter().filter(|s| s.iter().any(|x| x.piece == i) && s.iter().all(|x| far(x.piece) <= best + 1e-9));
            ties.flatten().filter(|s| s.piece == i).all(|s| {
                let side = regions.get(i).map_or(1.0, |r| side_of(&r.line, &s.line));
                ends(&s.line).is_none_or(|(a, b)| (b - a).cross(p - a) * side > 0.0)
            })
        };
        let borders = |i: usize| -> Vec<Line> {
            let long = |s: &Seam| backwards(&extended(&backwards(&extended(&s.line))));
            self.seams.iter().filter(|s| s.iter().any(|x| x.piece == i)).flatten().map(long).collect()
        };
        let one = |(i, laid): (usize, &Laid)| {
            let (borders, back) = (borders(i), laid.by.inverse());
            let mut out = vec![];
            for (from, line) in drawn.iter().enumerate() {
                let parts = carve(line, &borders, &|p| usize::from(lies_on(i, p)));
                let divided = parts.len() > 1;
                out.extend(parts.into_iter().filter(|p| p.0 == 1).map(|p| super::Drawn { line: p.1.turned(back), from, divided }));
            }
            out
        };
        self.pieces.iter().enumerate().map(one).collect()
    }

    /// `line`, which belongs to piece `i` as it lies here, such as its changed outline, where the piece was before.
    pub fn back(&self, i: usize, line: &Line) -> Option<Line> {
        self.pieces.get(i).map(|p| line.turned(p.by.inverse()))
    }

    /// The pieces as one, without the seams between them. Ends of seams that are nearer than [`EVENED`]
    /// meet halfway; otherwise the edge has a step there.
    pub fn whole(&self) -> Result<Piece, ClosedError> {
        let first = self.pieces.first().ok_or(ClosedError::NoPiece)?;
        let mut piece = first.piece.clone();
        for [a, b] in &self.seams {
            let next = self.pieces.get(b.piece).ok_or(ClosedError::NoPiece)?;
            piece.outline = welded(&piece.outline, &a.line, &next.piece.outline, &b.line).ok_or(ClosedError::OffEdge)?;
            piece.inner.extend(next.piece.inner.iter().cloned());
        }
        Ok(piece)
    }
}

/// What is left of `outline` without `seam`, from the seam's end round to its start; the outline is run
/// through backwards when the seam lies against it.
fn rest(outline: &Line, seam: &Line) -> Option<Line> {
    let (a, b) = ends(seam)?;
    let near = |line: &Line, p: Point| {
        let mut line = line.clone();
        place(&mut line, p, EVENED).map(|i| (node(&line, i).p, line))
    };
    let (a, line) = near(outline, a)?;
    let (b, line) = near(&line, b)?;
    let (i, k) = run(&line, a, b)?;
    let (ahead, back) = (cut_line(&line, i, k), cut_line(&line, k, i));
    Some(if length(&ahead) <= length(&back) { back } else { backwards(&ahead) })
}

fn welded(a: &Line, seam_a: &Line, b: &Line, seam_b: &Line) -> Option<Line> {
    // Along the first piece from the seam's second end to its first, then along the other one.
    let one = rest(a, seam_a)?;
    let two = backwards(&rest(b, seam_b)?);
    let mut nodes = one.nodes;
    let close = |last: Node, first: Node| {
        let p = last.p.midpoint(first.p);
        let moved = |h: Point, q: Point| if h == q { p } else { h + (p - q) };
        (last.p.distance(first.p) <= EVENED).then(|| Node::new(p, moved(last.h_in, last.p), moved(first.h_out, first.p)))
    };
    let mut others = two.nodes;
    if let Some(k) = close(*nodes.last()?, *others.first()?) {
        *nodes.last_mut()? = k;
        others.remove(0);
    }
    nodes.append(&mut others);
    if let Some(k) = close(*nodes.last()?, *nodes.first()?) {
        *nodes.first_mut()? = k;
        nodes.pop();
    }
    Some(Line { nodes, closed: true })
}
