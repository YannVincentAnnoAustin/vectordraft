//! What is drawn in a pleat and at its edges, and where its layers lie once it is laid.

use kurbo::{Affine, Point, Vec2};

use super::fold::{Fold, Frame, Under, ring};
use super::raw::{End, Raw};
use super::{Gap, Kind, Pleat};
use crate::shape::{Line, SAME};

/// How far from the edge the arrows are (cm), and at most how much of the pleat's length that is.
pub(super) const DOWN: f64 = 8.0;
pub(super) const SHARE: f64 = 0.35;
/// The longest arrow head (cm).
const HEAD: f64 = 1.0;

/// What a line in a pleat is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mark {
    /// A fold to be seen on the outside.
    Fold,
    /// A fold on the inside.
    Hidden,
    /// Where a fold to be seen is laid against.
    Place,
    /// A stitching line.
    Stitch,
}

/// A stretch of the pleat's cloth between two folds.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    /// Where it is on the cut piece.
    pub outline: Line,
    /// Brings it to where it lies on the piece as it was, once the pleat is laid.
    pub laid: Affine,
}

/// A pleat in the piece.
#[derive(Clone, Debug, PartialEq)]
pub struct Laid {
    pub marks: Vec<(Mark, Line)>,
    /// Places on the outline for notches.
    pub notches: Vec<Point>,
    /// From each fold to where it is laid.
    pub arrows: Vec<Line>,
    /// From the first side to the last. A pleat with a dart or a taper has some for each stretch of it.
    pub layers: Vec<Layer>,
    /// The cloth in it at both edges, straight across (cm).
    pub width: [f64; 2],
    /// The width that is let loose where the folds end inside the piece (cm).
    pub loose: f64,
    /// It reaches under the next pleat, or meets the cloth of that one.
    pub stacked: bool,
    /// How far a hidden corner of the edge is from where it lies exactly when laid (cm). A dart whose
    /// legs lie unevenly to the pleat makes that.
    pub off: f64,
}

/// The folds of a pleat, as shares of its width.
fn shares(under: Under) -> &'static [f64] {
    match under {
        Under::Both => &[0.0, 0.25, 0.5, 0.75, 1.0],
        _ => &[0.0, 0.5, 1.0],
    }
}

/// How each layer goes from the cut piece to the laid one, where the pleat's lines are those of `frame`.
fn motions(frame: &Frame, home: Affine, under: Under) -> Vec<Affine> {
    let (a, b, back) = (frame.first().mirror(), frame.last().mirror(), frame.over().inverse());
    match under {
        Under::First => vec![home * a, home * back],
        Under::Last => vec![home, home * back * b],
        Under::Both => {
            let (c, d) = (frame.crease(0.25).mirror(), frame.crease(0.75).mirror());
            vec![home * a, home * a * c, home * back * b * d, home * back * b]
        }
    }
}

/// The pleat's lines at end `k`, side A first, when they aren't those of the rest of the pleat.
fn bent(gap: &Gap, raw: &Raw, k: usize) -> Option<Frame> {
    let end = raw.ends.get(gap.ends[k]?)?;
    let frame = if k == 0 { end.frame } else { end.frame.swapped() };
    (frame.a[1].distance(gap.main.a[1 - k]) > SAME).then_some(frame)
}

/// How the cloth at run `r` of the edge at end `k` goes to where it lies when laid.
pub(super) fn home(gap: &Gap, raw: &Raw, k: usize, r: usize) -> Affine {
    let all = motions(&bent(gap, raw, k).unwrap_or(gap.main), gap.home, gap.under);
    let r = if k == 0 { r } else { all.len().saturating_sub(r + 1) };
    all.get(r).copied().unwrap_or(gap.home)
}

/// The corners of the cut edge at end `k`, side A first.
fn corners(gap: &Gap, k: usize) -> Option<Vec<Point>> {
    let runs = &gap.trimmed[k].as_ref()?.runs;
    let mut out: Vec<Point> = runs.first().and_then(|r| r.nodes.first()).map(|n| n.p).into_iter().collect();
    out.extend(runs.iter().filter_map(|r| r.nodes.last()).map(|n| n.p));
    if k == 1 {
        out.reverse();
    }
    Some(out)
}

/// Each fold of the pleat from its start to its end. The first and the last are the pleat's two lines.
fn folds(gap: &Gap, raw: &Raw) -> Vec<Vec<Point>> {
    let level = |k: usize| bent(gap, raw, k).map(|f| (f.a[1], f.b[1]));
    let ends = [corners(gap, 0), corners(gap, 1)];
    let of = |(j, share): (usize, &f64)| {
        let main = gap.main.crease(*share);
        let on = |(a, b): (Point, Point)| main.meets(a, b);
        let mut out = vec![ends[0].as_ref().and_then(|c| c.get(j)).copied().unwrap_or_else(|| on((gap.main.a[0], gap.main.b[0])))];
        out.extend(level(0).map(on));
        out.extend(level(1).map(on));
        let last = gap.until.map_or((gap.main.a[1], gap.main.b[1]), |[a, b]| (a, b));
        out.push(ends[1].as_ref().and_then(|c| c.get(j)).copied().unwrap_or_else(|| on(last)));
        out
    };
    shares(gap.under).iter().enumerate().map(of).collect()
}

/// Places along the hidden folds, where they lie when the pleat is laid: as far as the pleat's lines go, or
/// `trimmed`, as far as the cut edge, which is nearer where that is steep.
pub(super) fn hidden(gap: &Gap, trimmed: bool) -> Vec<Point> {
    let by = motions(&gap.main, gap.home, gap.under);
    let ends = [0, 1].map(|k| corners(gap, k));
    let at = |share: f64, j: usize, layer: usize| {
        let fold = gap.main.crease(share);
        let cut = |k: usize| ends[k].as_ref().filter(|_| trimmed).and_then(|c| c.get(j)).copied();
        let start = cut(0).unwrap_or_else(|| ends[0].as_ref().map_or(gap.main.a[0], |_| fold.meets(gap.main.a[0], gap.main.b[0])));
        let end = cut(1).unwrap_or_else(|| gap.until.map_or(fold.meets(gap.main.a[1], gap.main.b[1]), |[a, b]| fold.meets(a, b)));
        let by = by.get(layer).copied().unwrap_or(gap.home);
        [0.1, 0.3, 0.5, 0.7, 0.9].map(|t| by * start.lerp(end, t))
    };
    match gap.under {
        Under::First => at(0.5, 1, 0).to_vec(),
        Under::Last => at(0.5, 1, 1).to_vec(),
        Under::Both => at(0.25, 1, 0).into_iter().chain(at(0.75, 3, 3)).collect(),
    }
}

/// How far a line of the pleat is from the other one at end `k`.
fn width(gap: &Gap, raw: &Raw, k: usize) -> f64 {
    let end = gap.ends[k].and_then(|i| raw.ends.get(i));
    end.map_or_else(|| gap.main.a[k].distance(gap.main.b[k]), |e| raw.point(e.first).distance(raw.point(e.last)))
}

fn loose(gap: &Gap) -> f64 {
    gap.until.map_or(0.0, |[a, b]| a.distance(b))
}

/// Width without folds.
pub(super) fn gathered(gap: &Gap, raw: &Raw) -> Laid {
    let at = |e: &End| [raw.point(e.first), raw.point(e.last)];
    let notches = gap.ends.iter().flatten().filter_map(|i| raw.ends.get(*i)).filter(|e| e.first != e.last).flat_map(at).collect();
    let width = [width(gap, raw, 0), width(gap, raw, 1)];
    Laid { marks: vec![], notches, arrows: vec![], layers: vec![], width, loose: loose(gap), stacked: false, off: 0.0 }
}

pub(super) fn laid(pleat: &Pleat, gap: &Gap, raw: &Raw, stacked: bool) -> Laid {
    let folds = folds(gap, raw);
    let line = |j: usize| folds.get(j).cloned().unwrap_or_default();
    let last = folds.len().saturating_sub(1);
    let first = gap.under == Under::First;
    // Where the folds of a box pleat lie on the piece: their mirror image at the pleat's own lines.
    let beside = |j: usize, own: Fold| line(j).into_iter().map(|p| own.mirror() * p).collect::<Vec<_>>();
    let mut marks: Vec<(Mark, Vec<Point>)> = vec![];
    let mut ways: Vec<(Vec<Point>, Vec<Point>)> = vec![];
    match pleat.kind {
        Kind::OneWay { .. } => {
            let (fold, place) = if first { (0, last) } else { (last, 0) };
            marks.extend([(Mark::Fold, line(fold)), (Mark::Hidden, line(1)), (Mark::Place, line(place))]);
            ways.push((line(fold), line(place)));
        }
        Kind::Tuck { .. } => {
            marks.extend([(Mark::Stitch, line(0)), (Mark::Fold, line(1)), (Mark::Stitch, line(last))]);
            ways.push((line(1), line(if first { 0 } else { last })));
        }
        Kind::Inverted => {
            marks.extend([(Mark::Fold, line(0)), (Mark::Hidden, line(1)), (Mark::Place, line(2)), (Mark::Hidden, line(3)), (Mark::Fold, line(4))]);
            ways.extend([(line(0), line(2)), (line(4), line(2))]);
        }
        Kind::Box => {
            marks.extend([(Mark::Hidden, line(0)), (Mark::Fold, line(1)), (Mark::Fold, line(3)), (Mark::Hidden, line(4))]);
            let places = [beside(1, gap.main.first()), beside(3, gap.main.last())];
            ways.extend([1, 3].into_iter().zip(places.clone()).map(|(j, to)| (line(j), to)));
            if !stacked {
                marks.extend(places.into_iter().map(|p| (Mark::Place, p)));
            }
        }
        Kind::Gather => {}
    }
    if pleat.stitched > 0.0 && !matches!(pleat.kind, Kind::Tuck { .. }) {
        marks.extend([line(0), line(last)].into_iter().map(|l| (Mark::Stitch, up_to(&l, pleat.stitched))));
    }
    let width = [width(gap, raw, 0), width(gap, raw, 1)];
    let long: f64 = line(0).windows(2).map(|w| w[0].distance(w[1])).sum();
    let down = DOWN.min(SHARE * long);
    let place = |l: &[Point]| {
        // At the end where there is more cloth.
        let l: Vec<Point> = if width[1] > 1.5 * width[0] && gap.until.is_none() { l.iter().rev().copied().collect() } else { l.to_vec() };
        up_to(&l, down).last().copied().unwrap_or_default()
    };
    Laid {
        marks: marks.into_iter().filter(|(_, l)| l.len() > 1).map(|(m, l)| (m, Line::polyline(l))).collect(),
        notches: [corners(gap, 0), corners(gap, 1)].into_iter().flatten().flatten().collect(),
        arrows: ways.iter().filter_map(|(a, b)| arrow(place(a), place(b))).collect(),
        layers: layers(gap, raw, &folds),
        width,
        loose: loose(gap),
        stacked,
        off: gap.trimmed.iter().flatten().map(|t| t.off).fold(0.0, f64::max),
    }
}

/// The first `cm` of a way from place to place.
fn up_to(way: &[Point], cm: f64) -> Vec<Point> {
    let mut left = cm;
    let mut out: Vec<Point> = way.first().copied().into_iter().collect();
    for w in way.windows(2) {
        let &[a, b] = w else { continue };
        let long = a.distance(b);
        if left <= long {
            out.push(a.lerp(b, left / long.max(SAME)));
            break;
        }
        out.push(b);
        left -= long;
    }
    out
}

/// An arrow from `a` to `b`, as one line that ends at one tip of its head.
pub(super) fn arrow(a: Point, b: Point) -> Option<Line> {
    let v = b - a;
    if !v.is_finite() || v.hypot() < 0.05 {
        return None;
    }
    let along = v.normalize() * HEAD.min(0.4 * v.hypot());
    let side = Vec2::new(-along.y, along.x) * 0.4;
    Some(Line::polyline([a, b, b - along + side, b, b - along - side]))
}

/// The layers between the folds, stretch by stretch.
fn layers(gap: &Gap, raw: &Raw, folds: &[Vec<Point>]) -> Vec<Layer> {
    let mut frames: Vec<Frame> = vec![];
    frames.extend(bent(gap, raw, 0));
    frames.push(gap.main);
    frames.extend(bent(gap, raw, 1));
    let count = frames.len();
    let mut out = vec![];
    for (s, frame) in frames.iter().enumerate() {
        for (j, (pair, laid)) in folds.windows(2).zip(motions(frame, gap.home, gap.under)).enumerate() {
            let [a, b] = pair else { continue };
            let (Some(p), Some(q), Some(r), Some(t)) = (a.get(s), b.get(s), b.get(s + 1), a.get(s + 1)) else { continue };
            let run = |k: usize| {
                let runs = gap.trimmed[k].as_ref().map(|t| t.runs.as_slice()).unwrap_or(&[]);
                runs.get(if k == 0 { j } else { runs.len().saturating_sub(j + 1) }).cloned()
            };
            let top = if s == 0 { run(0) } else { None }.unwrap_or_else(|| Line::polyline([*p, *q]));
            // The edge at the far end runs back from the last side to the first.
            let foot = if s + 1 == count { run(1) } else { None }.unwrap_or_else(|| Line::polyline([*r, *t]));
            out.push(Layer { outline: ring([&top, &Line::polyline([*q, *r]), &foot, &Line::polyline([*t, *p])]), laid });
        }
    }
    out
}
