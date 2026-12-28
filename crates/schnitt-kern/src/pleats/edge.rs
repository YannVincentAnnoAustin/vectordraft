//! Pleats at an edge: half a box pleat at the fold of a half piece, and strips that an edge is folded
//! into, as for a concealed button stand.

use kurbo::{Affine, ParamCurve, Point};

use super::fold::{Fold, ring, upto};
use super::{Kind, Laid, Layer, Pleat, PleatError, Pleated, Taper, lay};
use crate::measure::{directions, seams};
use crate::shape::{Line, Piece, SAME, backwards, bend, inside};
use crate::split::split;
use crate::spread::SpreadLine;
use crate::unfold::unfold;

/// How near something must be to an edge to lie on it (cm).
const NEAR: f64 = 1e-3;

/// Half a pleat at the straight seam number `seam` of a half piece, where it lies on the fold of the
/// cloth (as [`seams`] counts them): an inverted pleat, or a box pleat when `on_top`. `depth` is that of
/// the whole pleat at the seam's start and end, half of it is added here. The outline's new centre seam
/// lies on the fold.
pub fn at_fold(piece: &Piece, seam: usize, on_top: bool, depth: [f64; 2], taper: [Taper; 2]) -> Result<Pleated, PleatError> {
    let whole = unfold(piece, seam).map_err(|_| PleatError::NotStraight)?;
    let (s, e) = whole.fold;
    let square = if inside(&piece.outline.to_path(), s.midpoint(e) + super::Hand::Left.square(e - s) * 0.01) { 0.01 } else { -0.01 };
    let hold = s.midpoint(e) + super::Hand::Left.square(e - s) * square;
    let kind = if on_top { Kind::Box } else { Kind::Inverted };
    let made = lay(&whole.piece, &[Pleat { taper, ..Pleat::new(s, e, kind, depth) }], Some(hold), NEAR)?;
    let laid = made.pleats.first().ok_or(PleatError::NoPleat)?;
    let (from, to) = middle(laid, depth, taper).map_or((s, e), |(a, b)| (a.unwrap_or(s), b.unwrap_or(e)));
    let halves = split(
        &Piece { outline: made.outline.clone(), inner: made.inner.iter().map(|i| i.line.clone()).collect() },
        &Line::polyline([from, to]),
        NEAR,
    );
    let halves = halves.map_err(|_| PleatError::TooDeep)?;
    let half = halves.into_iter().find(|h| inside(&h.piece.outline.to_path(), hold)).ok_or(PleatError::TooDeep)?;
    let fold = seams(&piece.outline).get(seam).map_or(0, |s| s.from);
    let was = |p: Point| {
        let at = made.outline.nearest(p).filter(|n| n.distance < NEAR)?;
        whole.segments.get(*made.from.get(at.seg)?).copied()
    };
    let origin = half.piece.outline.iter_segments().map(|s| was(s.eval(0.5)).unwrap_or(fold)).collect();
    let line = |(line, i): (Line, usize)| {
        let old = made.inner.get(i)?;
        Some(SpreadLine { line, from: *whole.from.get(old.from)?, ..old.clone() })
    };
    let inner = half.piece.inner.into_iter().zip(half.from).filter_map(line).collect();
    let pleats = vec![within(laid, &half.piece.outline)];
    Ok(Pleated { outline: half.piece.outline, inner, parts: vec![], from: origin, pleats })
}

/// The ends of the line down the middle of a pleat, where it has any depth.
pub(super) fn middle(laid: &Laid, depth: [f64; 2], taper: [Taper; 2]) -> Option<(Option<Point>, Option<Point>)> {
    let ends = [0, 1].map(|k| depth[k] > SAME || taper[k].narrower > 0.0);
    let count = ends.iter().filter(|e| **e).count();
    let each = laid.notches.len().checked_div(count)?;
    let start = ends[0].then(|| laid.notches.get(each / 2).copied()).flatten();
    let end = ends[1].then(|| laid.notches.get(laid.notches.len() - each + each / 2).copied()).flatten();
    Some((start, end))
}

/// What of a pleat is on the piece `outline`.
pub(super) fn within(laid: &Laid, outline: &Line) -> Laid {
    let region = outline.to_path();
    let on = |p: Point| inside(&region, p) || outline.nearest(p).is_some_and(|n| n.distance < NEAR);
    let all = |l: &Line| l.nodes.iter().all(|n| on(n.p));
    Laid {
        marks: laid.marks.iter().filter(|(_, l)| all(l)).cloned().collect(),
        notches: laid.notches.iter().copied().filter(|p| on(*p)).collect(),
        arrows: laid.arrows.iter().filter(|l| all(l)).cloned().collect(),
        layers: laid.layers.iter().filter(|l| all(&l.outline)).cloned().collect(),
        ..laid.clone()
    }
}

/// A piece whose edge was folded into strips.
#[derive(Clone, Debug, PartialEq)]
pub struct Folded {
    pub outline: Line,
    /// For each segment of the outline, the one of the old outline that it is or comes to lie on.
    pub from: Vec<usize>,
    /// The folds, from the piece's old edge outwards.
    pub folds: Vec<Line>,
    /// The strips, in the same order.
    pub strips: Vec<Layer>,
}

/// Strips beyond the straight seam number `seam` that are folded to and fro over the piece: the first
/// one, `widths[0]` wide (cm), at the old edge, the next one back at its end, and so on. The ends of all
/// strips are cut as they lie when folded. No strip may stick out beyond the old edge.
pub fn edge_folds(piece: &Piece, seam: usize, widths: &[f64]) -> Result<Folded, PleatError> {
    let outline = &piece.outline;
    let all = seams(outline);
    let s = all.get(seam).filter(|_| outline.closed && all.len() > 1).ok_or(PleatError::NotStraight)?;
    if !crate::lapel::straight(outline, s) {
        return Err(PleatError::NotStraight);
    }
    if widths.is_empty() || !widths.iter().all(|w| w.is_finite() && *w > 10.0 * SAME) {
        return Err(PleatError::Depth);
    }
    let edge = Fold::through(s.start, s.end);
    let sense = if outline.signed_area() < 0.0 { super::Hand::Right } else { super::Hand::Left };
    // Away from the piece.
    let out = sense.square(edge.d);
    let mut rest = outline.clone();
    let n = rest.nodes.len();
    rest.nodes.rotate_left(s.to % n);
    let kept = (s.from + n - s.to) % n;
    rest.nodes.truncate(kept + 1);
    rest.closed = false;
    let ways = [backwards(&rest), rest.clone()];
    // Where each fold lies from the old edge when folded, inwards, and how it goes there.
    let (mut at, mut far) = (0.0, 0.0);
    let mut home = edge.mirror();
    let mut runs: [Vec<Line>; 2] = [vec![], vec![]];
    let (mut folds, mut strips) = (vec![], vec![]);
    for (i, w) in widths.iter().enumerate() {
        let (from, to) = (at, if i % 2 == 0 { at + w } else { at - w });
        if to < -SAME {
            return Err(PleatError::FoldsStickOut);
        }
        let inwards = |cm: f64| Fold { p: edge.p - out * cm, d: edge.d };
        let cut = |way: &Line| {
            let (near, wide) = (from.min(to), from.max(to));
            let whole = upto(way, inwards(wide))?.0;
            let part = if near < SAME {
                whole
            } else {
                let begin = upto(&whole, inwards(near))?.0;
                let last = begin.nodes.last()?.p;
                let back = backwards(&whole);
                let at = back.nodes.iter().position(|n| n.p.distance(last) < SAME);
                let at = at.map_or_else(
                    || upto(&back, inwards(near)).map(|(l, _)| l),
                    |i| Some(Line { nodes: back.nodes.iter().take(i + 1).copied().collect(), closed: false }),
                );
                backwards(&at?)
            };
            Some(if from < to { part } else { backwards(&part) })
        };
        let raw = home.inverse();
        let mut ends = vec![];
        for (way, runs) in ways.iter().zip(&mut runs) {
            let run = cut(way).ok_or(PleatError::TooDeep)?.turned(raw);
            ends.push(run.clone());
            runs.push(run);
        }
        let near = Line::polyline(ends.iter().rev().filter_map(|l| l.nodes.first()).map(|n| n.p));
        strips.push(Layer { outline: ring([&ends[0], &joining(&ends[0], &ends[1]), &backwards(&ends[1]), &near]), laid: home });
        far += w;
        let next = Fold { p: edge.p + out * far, d: edge.d };
        let first = |l: &Line| l.nodes.first().map(|n| n.p).unwrap_or_default();
        folds.push(Line::polyline([first(&ends[0]), first(&ends[1])]));
        home *= next.mirror();
        at = to;
    }
    // Along the strips' ends at the seam's start, over the last edge, and back at its end.
    let [start, end] = runs;
    let mut origin: Vec<usize> = (0..kept).map(|k| (s.to + k) % n).collect();
    let on = |l: &Line, home: Affine| l.iter_segments().map(|s| outline.nearest(home * s.eval(0.5)).map_or(0, |a| a.seg)).collect::<Vec<_>>();
    origin.extend(start.iter().zip(&strips).flat_map(|(l, s)| on(l, s.laid)));
    origin.push(s.from);
    let back: Vec<Line> = end.iter().rev().map(backwards).collect();
    origin.extend(back.iter().zip(strips.iter().rev()).flat_map(|(l, s)| on(l, s.laid)));
    let last = start.last().zip(end.last()).map(|(a, b)| joining(a, b)).ok_or(PleatError::Depth)?;
    let line = ring(std::iter::once(&rest).chain(&start).chain([&last]).chain(&back));
    Ok(Folded { outline: line, from: origin, folds, strips })
}

/// Straight from the end of `a` to the end of `b`.
fn joining(a: &Line, b: &Line) -> Line {
    Line::polyline(a.nodes.last().into_iter().chain(b.nodes.last()).map(|n| n.p))
}

/// Does the stretch between two places of an edge run straight, by no more than `off` (cm)?
pub(super) fn nearly_straight(line: &Line, off: f64) -> bool {
    let ends = line.nodes.first().zip(line.nodes.last());
    let fold = ends.map(|(a, b)| Fold::through(a.p, b.p));
    let beside = |p: Point| fold.map_or(0.0, |f| f.d.cross(p - f.p).abs());
    directions(line, 0).1.is_some() && line.iter_segments().all(|s| beside(s.p3) <= off && bend(&s) <= off)
}
