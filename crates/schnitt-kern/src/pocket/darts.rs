//! Darts in the way of a pocket. In a bag they are closed: the bag opens at its lower edge instead,
//! which only gives it more room there.

use kurbo::{ParamCurveNearest, Point, Vec2};

use super::{ON, What};
use crate::cut::{Amount, Cut, Side, place};
use crate::measure::directions;
use crate::meet::hits;
use crate::over::Seams;
use crate::shape::{Line, Node, Piece, STRAIGHT, backwards, bend};
use crate::split::{Dart, darts};

/// The ends of a drawn dart's legs are no farther off the edge than this (cm).
const REACH: f64 = 0.02;
/// The widest mouth of a dart (cm).
const MOUTH: f64 = 8.0;
/// Legs that differ by less than this meet halfway in a bag, whose upper edge is caught in a seam (cm).
const STEP: f64 = 0.5;
/// Where the lower edge of a bag is looked for from the tip of a dart (degrees off its middle line).
const WAYS: [f64; 9] = [0.0, 8.0, -8.0, 16.0, -16.0, 28.0, -28.0, 40.0, -40.0];

/// The outline of `piece` with the darts drawn on it as lines cut out of its edge `mouth`, and the drawn
/// darts that it could not be done with.
pub(super) fn notched(piece: &Piece, mouth: &Line) -> (Line, Vec<Dart>) {
    let mut out = piece.outline.clone();
    let mut left = vec![];
    for d in darts(piece) {
        let [a, b] = d.legs.each_ref().map(|l| l.nodes.last().map(|n| n.p).unwrap_or_default());
        let at_mouth = d.other.is_none() && [a, b].iter().all(|p| mouth.nearest(*p).is_some_and(|n| n.distance < REACH)) && a.distance(b) < MOUTH;
        // One that the outline has as a notch already.
        let there = piece.outline.nodes.iter().any(|n| n.p.distance(d.tip) < REACH);
        if there || (d.other.is_none() && !at_mouth) {
            continue;
        }
        match cut_out(&out, &d, [a, b]).filter(|_| at_mouth) {
            Some(new) => out = new,
            None => left.push(d),
        }
    }
    (out, left)
}

fn cut_out(outline: &Line, d: &Dart, ends: [Point; 2]) -> Option<Line> {
    if d.legs.iter().flat_map(Line::iter_segments).any(|c| bend(&c) > STRAIGHT) {
        return None;
    }
    let mut line = outline.clone();
    for p in ends {
        place(&mut line, p, REACH)?;
    }
    let n = line.nodes.len();
    let near = |p: Point| (0..n).min_by(|i, k| at(&line, *i).distance(p).total_cmp(&at(&line, *k).distance(p)));
    let (i, k) = (near(ends[0])?, near(ends[1])?);
    let run = |from: usize, to: usize| (to + n - from) % n;
    let long = |from: usize, to: usize| (0..run(from, to)).map(|j| crate::measure::segment_length(&line, (from + j) % n)).sum::<f64>();
    // From the end of the mouth round to its start, and in to the tip.
    let (start, end) = if long(i, k) <= long(k, i) { (i, k) } else { (k, i) };
    let mut nodes: Vec<Node> = (0..=run(end, start)).filter_map(|j| line.nodes.get((end + j) % n).copied()).collect();
    if let Some(first) = nodes.first_mut() {
        *first = first.without_in();
    }
    if let Some(last) = nodes.last_mut() {
        *last = last.without_out();
    }
    nodes.push(Node::corner(d.tip));
    Some(Line { nodes, closed: true })
}

fn at(line: &Line, i: usize) -> Point {
    line.nodes.get(i).map(|n| n.p).unwrap_or_default()
}

/// Do the legs of a dart of `outline` cross `line` or lie on it?
pub(super) fn in_way(outline: &Line, line: &Line) -> bool {
    let at = Seams::of(outline);
    let near = |p: Point| line.nearest(p).is_some_and(|n| n.distance < ON);
    at.darts.iter().any(|d| {
        let n = at.all.len().max(1);
        let ends = [at.all.get(d.corner).map(|s| s.start), at.all.get((d.corner + 1) % n).map(|s| s.end)];
        ends.into_iter().flatten().any(|m| {
            let leg = kurbo::Line::new(m, d.tip);
            line.iter_segments().any(|s| hits(&s, leg).iter().any(|h| h.on_line > 1e-3)) || near(d.tip)
        })
    })
}

/// A bag with the lines on it, whose darts are closed. The part of it at `stays` stays where it is.
/// None when a dart can't be closed.
pub(super) fn close(outline: Line, lines: Vec<(What, Line)>, stays: Point) -> Option<(Line, Vec<(What, Line)>)> {
    let (what, inner): (Vec<What>, Vec<Line>) = lines.into_iter().unzip();
    let mut now = Piece { outline, inner };
    let mut from: Vec<Option<usize>> = (0..now.inner.len()).map(Some).collect();
    for _ in 0..=Seams::of(&now.outline).darts.len() {
        let all = Seams::of(&now.outline);
        let Some(dart) = all.darts.first() else {
            let lines = now.inner.into_iter().zip(from).filter_map(|(l, i)| Some((*what.get(i?)?, l))).collect();
            return Some((now.outline, lines));
        };
        let n = all.all.len();
        let mouth = all.all.get(dart.corner)?.start.midpoint(all.all.get((dart.corner + 1) % n)?.end);
        let axis = (dart.tip - mouth).normalize();
        let (made, starts) = WAYS.iter().find_map(|w| {
            let q = first_hit(&now.outline, dart.tip, turned(axis, *w), stays)?;
            let cut = Cut::plan(&now, q, dart.tip, ON).ok()?;
            let far = |side: Side| cut.region(side).segments().map(|s| s.nearest(stays, 1e-9).distance_sq).fold(f64::INFINITY, f64::min);
            let side = if far(Side::A) < far(Side::B) { Side::B } else { Side::A };
            let made = cut.turn(side, cut.angle_for(Amount::Percent(100.0), side).ok()?);
            let by = made.by;
            (made.joined && made.step < STEP).then_some((made, [q, by * q]))
        })?;
        from = made.inner.iter().map(|i| i.from.and_then(|i| from.get(i).copied().flatten())).collect();
        let (tip, step) = (dart.tip, made.step);
        now = made.into_piece();
        if step > 0.0 {
            now.outline = without_step(now.outline)?;
        }
        now.outline = evened(now.outline, tip, starts)?;
    }
    None
}

fn turned(v: Vec2, degrees: f64) -> Vec2 {
    let (s, c) = degrees.to_radians().sin_cos();
    Vec2::new(v.x * c - v.y * s, v.x * s + v.y * c)
}

/// Where the edge is met first from `p` along `v`, if that is well away from `stays`.
fn first_hit(outline: &Line, p: Point, v: Vec2, stays: Point) -> Option<Point> {
    let ray = kurbo::Line::new(p, p + 200.0 * v);
    let all = outline.iter_segments().flat_map(|s| hits(&s, ray)).map(|h| h.on_line).filter(|t| *t > 1e-5);
    let q = p + all.min_by(f64::total_cmp)? * 200.0 * v;
    (q.distance(stays) > 0.5).then_some(q)
}

/// `outline` without the wedge that a cut from the edge to `tip` opened: the edge runs smoothly across it.
fn evened(mut outline: Line, tip: Point, starts: [Point; 2]) -> Option<Line> {
    let n = outline.nodes.len();
    let is = |p: Point, q: Point| p.distance(q) < ON;
    let beside = |i: usize| [at(&outline, (i + n - 1) % n), at(&outline, (i + 1) % n)];
    let ends = |i: usize| {
        let [a, b] = beside(i);
        (is(a, starts[0]) && is(b, starts[1])) || (is(a, starts[1]) && is(b, starts[0]))
    };
    let i = (0..n).find(|i| is(at(&outline, *i), tip) && ends(*i))?;
    let (a, b) = ((i + n - 1) % n, (i + 1) % n);
    let (arrive, leave) = (directions(&outline, a).0?, directions(&outline, b).1?);
    let reach = at(&outline, a).distance(at(&outline, b)) / 3.0;
    if let Some(n) = outline.nodes.get_mut(a) {
        (n.h_out, n.smooth) = (n.p + reach * arrive, true);
    }
    if let Some(n) = outline.nodes.get_mut(b) {
        (n.h_in, n.smooth) = (n.p - reach * leave, true);
    }
    outline.nodes.remove(i);
    Some(outline)
}

/// `outline` with the step evened out that a closed dart left between its first two points.
fn without_step(mut outline: Line) -> Option<Line> {
    let (a, b) = (*outline.nodes.first()?, *outline.nodes.get(1)?);
    let p = a.p.midpoint(b.p);
    let one = Node { p, h_in: if a.h_in == a.p { p } else { a.h_in }, h_out: if b.h_out == b.p { p } else { b.h_out }, smooth: false };
    outline.nodes.splice(0..2, [one]);
    (a.p.distance(b.p) < STEP + ON).then_some(outline)
}

/// Is any of the drawn `darts` on the bag?
pub(super) fn on_bag(darts: &[Dart], bag: &Line) -> bool {
    let region = bag.to_path();
    darts.iter().flat_map(|d| d.legs.iter()).any(|l| {
        let l = backwards(l);
        l.iter_segments().flat_map(|c| [0.1, 0.5, 0.9].map(|t| kurbo::ParamCurve::eval(&c, t))).any(|p| crate::meet::inside(&region, p))
    })
}
