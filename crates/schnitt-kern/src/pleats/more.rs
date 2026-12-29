//! What comes before the pleats: where their lines run, and dividing a dart among them. And the plain
//! piece of cloth that is pleated before the piece is cut from it.

use kurbo::{ParamCurve, Point, Shape};

use super::raw::wedges;
use super::{Hand, PleatError};
use crate::cut::{Cut, Side};
use crate::meet::hits;
use crate::shape::{Line, Piece, SAME};

/// How far a line is looked along for the edge (cm).
const FARTHEST: f64 = 2_000.0;
/// A place this near to the end of a dart's leg is at the dart (cm).
const BESIDE_LEG: f64 = 0.3;

/// `count` lines side by side, `spacing` apart (cm), the first of them from `start` to `end`, the others
/// on its `to` side. Each runs from edge to edge as the first one does; when that ends inside the piece,
/// all do, at the same length.
pub fn row(outline: &Line, start: Point, end: Point, count: usize, spacing: f64, to: Hand, reach: f64) -> Result<Vec<(Point, Point)>, PleatError> {
    let long = start.distance(end);
    if long < 10.0 * SAME || !spacing.is_finite() || spacing.abs() < 10.0 * SAME {
        return Err(PleatError::NoRoom);
    }
    let along = (end - start) / long;
    let on = |p: Point| outline.nearest(p).is_some_and(|n| n.distance <= reach.max(SAME));
    let whole = on(end);
    if !on(start) {
        return Err(PleatError::StartOffEdge);
    }
    let line = |k: usize| {
        if k == 0 {
            return Ok((start, end));
        }
        let by = to.square(along) * (spacing * k as f64);
        let ray = kurbo::Line::new(start + by - along * FARTHEST, start + by + along * FARTHEST);
        let at: Vec<f64> = outline.iter_segments().flat_map(|s| hits(&s, ray)).map(|h| h.on_line * 2.0 * FARTHEST - FARTHEST).collect();
        let near = |cm: f64| at.iter().copied().min_by(|a, b| (a - cm).abs().total_cmp(&(b - cm).abs()));
        let first = near(0.0).ok_or(PleatError::TooDeep)?;
        let last = if whole { near(long).ok_or(PleatError::TooDeep)? } else { first + long };
        let place = |cm: f64| start + by + along * cm;
        if last - first < 10.0 * SAME { Err(PleatError::TooDeep) } else { Ok((place(first), place(last))) }
    };
    (0..count).map(line).collect()
}

/// Close the dart whose opening is at `dart` and open one of the same width at each of `starts`, all with
/// the old dart's tip. At a start beside one of its legs the old dart keeps that much. Returns the piece and the places of the new openings, for
/// [`Course::Dart`](super::Course::Dart), and their width straight across (cm).
pub fn share_dart(piece: &Piece, dart: Point, starts: &[Point], reach: f64) -> Result<(Piece, Vec<Point>, f64), PleatError> {
    let all = wedges(&piece.outline);
    let near = all.iter().min_by(|a, b| a.away(dart).total_cmp(&b.away(dart))).filter(|d| d.away(dart) <= reach.max(SAME));
    let old = *near.ok_or(PleatError::NoDart)?;
    let tip = old.tip;
    if starts.is_empty() {
        return Err(PleatError::NoPleat);
    }
    let mut legs = old.legs;
    let whole = { (legs[0] - tip).cross(legs[1] - tip).atan2((legs[0] - tip).dot(legs[1] - tip)).abs() };
    let own = |p: &Point| old.legs.iter().any(|l| l.distance(*p) < BESIDE_LEG);
    let on = |p: &Point| piece.outline.nearest(*p).filter(|n| n.distance <= reach.max(SAME)).map(|n| n.p);
    let starts = starts.iter().map(|p| on(p).ok_or(PleatError::StartOffEdge)).collect::<Result<Vec<_>, _>>()?;
    let angle = |width: f64, start: &Point| 2.0 * (width / (2.0 * start.distance(tip))).min(1.0).asin();
    let width = widest(whole, |w| starts.iter().map(|s| angle(w, s)).sum());
    let mut made = piece.clone();
    // Both edges of each opening; before it is opened they are one place.
    let mut mouths: Vec<[Point; 2]> = starts.iter().map(|p| [*p, *p]).collect();
    let stays = starts.iter().position(own);
    let cuts: Vec<usize> = (0..starts.len()).filter(|i| Some(*i) != stays).collect();
    for i in cuts.iter().copied() {
        let Some(&[start, _]) = mouths.get(i) else { break };
        let cut = Cut::plan(&made, start, tip, reach)?;
        // The part beside the old dart turns, over the dart.
        let away = legs[0].midpoint(legs[1]);
        let within = |p: Point, from: Point| p.lerp(tip, 0.01) + (p - from).normalize() * (1e-3 * p.distance(tip)).min(0.01);
        let beside = |side: Side| {
            let leg = if side == Side::A { legs[1] } else { legs[0] };
            cut.contains(side, within(leg, away))
        };
        let smaller = cut.smaller();
        let side = [smaller, smaller.other()].into_iter().find(|s| beside(*s)).ok_or(PleatError::NoDart)?;
        let left = cut.dart(side).ok_or(PleatError::NoDart)?.angle;
        let last = stays.is_none() && cuts.last() == Some(&i);
        let turn = if last { left } else { starts.get(i).map_or(0.0, |s| angle(width, s)) };
        let by = cut.motion(side, turn);
        let moved = |p: Point, from: Option<Point>| {
            let look = from.map_or_else(|| p.lerp(tip, 0.01), |f| within(p, f));
            if cut.contains(side, look) { by * p } else { p }
        };
        for (k, m) in mouths.iter_mut().enumerate().filter(|(k, _)| *k != i) {
            let middle = (k < i).then(|| m[0].midpoint(m[1]));
            *m = m.map(|p| moved(p, middle));
        }
        mouths.iter_mut().skip(i).take(1).for_each(|m| *m = [start, by * start]);
        legs = if side == Side::A { [legs[0], by * legs[1]] } else { [by * legs[0], legs[1]] };
        made = cut.turn(side, turn).into_piece();
    }
    if let Some(m) = stays.and_then(|i| mouths.get_mut(i)) {
        *m = legs;
    }
    Ok((made, mouths.iter().map(|m| m[0].midpoint(m[1])).collect(), width))
}

/// The width whose angles add up to `whole`.
fn widest(whole: f64, sum: impl Fn(f64) -> f64) -> f64 {
    let (mut low, mut high) = (0.0, 200.0);
    for _ in 0..80 {
        let middle = 0.5 * (low + high);
        if sum(middle) < whole { low = middle } else { high = middle }
    }
    0.5 * (low + high)
}

/// The plain piece of cloth to pleat before the piece `outline`, with its pleats in it, is cut out: a
/// rectangle around it that is `margin` larger all round (cm), its sides along and square to `along`.
pub fn rough(outline: &Line, along: kurbo::Vec2, margin: f64) -> Line {
    let turn = kurbo::Affine::rotate(-along.atan2());
    let r = (turn * outline.to_path()).bounding_box().inflate(margin, margin);
    Line::polygon([(r.x0, r.y0), (r.x1, r.y0), (r.x1, r.y1), (r.x0, r.y1)]).turned(turn.inverse())
}

/// The place halfway along each segment of an outline. For telling what it was before.
pub(super) fn middles(line: &Line) -> impl Iterator<Item = Point> + '_ {
    line.iter_segments().map(|s| s.eval(0.5))
}
