//! A cut along a line that was drawn beforehand, for a cut exact to the millimetre: where on the
//! piece it starts and which point it turns around.

use kurbo::{Line as Straight, ParamCurve, Point, Vec2};

use super::{Cut, CutError, NARROWEST_DART, TAU, WIDEST_DART, leg, node, turn_between};
use crate::meet::{hits, winding};
use crate::shape::{Line, Piece, SAME, bend, inside};

/// An end this near to the edge or a dart's tip is on it (cm): lines drawn by hand are no finer.
const NEAR: f64 = 0.1;
/// A line that stays this near to the straight way between its ends is straight (cm).
const LEVEL: f64 = 0.01;
/// A line end inside the piece and no farther than this from a tip was meant to reach it (cm).
const MEANT: f64 = 3.0;
/// Less of a line than this on the piece is no cut (cm).
const SHORTEST: f64 = 0.5;

/// Why a drawn line on a piece is no cut. The distances are in millimetres.
#[derive(Clone, Copy, Debug, PartialEq, thiserror::Error)]
pub enum DrawnError {
    #[error("The line has a corner: cut along a straight line")]
    Corner,
    #[error("The line is curved: cut along a straight line")]
    Curved,
    #[error("The line ends {mm} mm before the dart's tip", mm = millimetres(.0))]
    ShortOfTip(f64),
    #[error("The line passes {mm} mm beside the dart's tip", mm = millimetres(.0))]
    BesideTip(f64),
    #[error("The line ends {mm} mm before the edge", mm = millimetres(.0))]
    ShortOfEdge(f64),
    #[error(transparent)]
    Cut(#[from] CutError),
}

/// Whole millimetres without a decimal place, otherwise one.
fn millimetres(mm: &f64) -> String {
    let tenths = (mm * 10.0).round() / 10.0;
    if tenths.fract() == 0.0 { format!("{tenths:.0}") } else { format!("{tenths:.1}") }
}

/// The tips of the darts that are open in `outline`.
pub fn dart_tips(outline: &Line) -> Vec<Point> {
    let n = outline.nodes.len();
    if !outline.closed || n < 3 {
        return vec![];
    }
    let sense = if outline.signed_area() < 0.0 { -1.0 } else { 1.0 };
    let region = outline.to_path();
    let mut turned = outline.clone();
    let mut tips = vec![];
    for i in 0..n {
        turned.clone_from(outline);
        turned.start_at(i);
        let (before, after) = (leg(&turned, 0, true), leg(&turned, 0, false));
        let t = node(&turned, 0).p;
        let (back, out) = (before.end - t, after.end - t);
        if back.hypot() < SAME || out.hypot() < SAME {
            continue;
        }
        let open = if sense > 0.0 { turn_between(back, out) } else { turn_between(out, back) };
        // Turned past closed, a dart's legs overlap.
        let past = open > TAU - WIDEST_DART && winding(&region, t.lerp(before.end.midpoint(after.end), 0.5)).abs() > 1;
        if past || (NARROWEST_DART..=WIDEST_DART).contains(&open) {
            tips.push(t);
        }
    }
    tips
}

/// The cut that the drawn `line` gives on the piece `outline`: where it starts on the edge and the
/// point it turns around, which is a dart's tip when the line runs to one. Without a dart the end
/// nearer to `near` is where it opens. None when the line does not lie on this piece.
pub fn drawn_cut(outline: &Line, line: &Line, near: Point) -> Option<Result<(Point, Point), DrawnError>> {
    Some(ends(outline, line, near)?.and_then(|(start, tip)| {
        let piece = Piece { outline: outline.clone(), inner: vec![] };
        Cut::plan(&piece, start, tip, 1e-3)?;
        Ok((start, tip))
    }))
}

fn ends(outline: &Line, line: &Line, near: Point) -> Option<Result<(Point, Point), DrawnError>> {
    if !outline.closed || line.closed || line.nodes.len() < 2 {
        return None;
    }
    let region = outline.to_path();
    let deep = |p: Point| inside(&region, p) && outline.nearest(p).is_some_and(|n| n.distance > NEAR);
    if !line.iter_segments().any(|s| (1..8).any(|k| deep(s.eval(f64::from(k) / 8.0)))) {
        return None;
    }
    let (a, b) = (line.nodes.first()?.p, line.nodes.last()?.p);
    let length = a.distance(b);
    if length < SHORTEST {
        return None;
    }
    let way = (b - a) / length;
    let along = |p: Point| (p - a).dot(way);
    let beside = |p: Point| (p - a).cross(way).abs();
    if line.iter_segments().any(|s| bend(&s) > LEVEL) {
        return Some(Err(DrawnError::Curved));
    }
    let mut last = f64::NEG_INFINITY;
    for n in &line.nodes {
        if beside(n.p) > LEVEL || along(n.p) <= last {
            return Some(Err(DrawnError::Corner));
        }
        last = along(n.p);
    }
    let tips = dart_tips(outline);
    let click = along(near).clamp(0.0, length);
    let through = tips.iter().copied().filter(|t| beside(*t) <= NEAR && (-NEAR..=length + NEAR).contains(&along(*t)));
    let on = |from: Point, to: Point| end_on_edge(outline, &tips, from, to);
    if let Some(tip) = through.min_by(|p, q| (along(*p) - click).abs().total_cmp(&(along(*q) - click).abs())) {
        // The end on the side of the click first.
        let mut ends = [(a, along(tip)), (b, length - along(tip))];
        if click > along(tip) {
            ends.swap(0, 1);
        }
        let mut why = None;
        for (end, _) in ends.into_iter().filter(|e| e.1 > SHORTEST) {
            match on(tip, end) {
                Ok(start) => return Some(Ok((start, tip))),
                Err(e) => why = why.or(Some(e)),
            }
        }
        return why.map(Err);
    }
    // The stretches of the straight way that lie on the piece, as far as the line covers them.
    let long = Straight::new(a - way * 1_000.0, b + way * 1_000.0);
    let mut at: Vec<f64> = outline.iter_segments().flat_map(|c| hits(&c, long)).map(|h| along(long.eval(h.on_line))).collect();
    at.sort_by(f64::total_cmp);
    at.dedup_by(|p, q| (*p - *q).abs() < 1e-6);
    let covered = |s: &(f64, f64)| s.1.min(length) - s.0.max(0.0);
    let stretches = at.windows(2).filter_map(|w| Some((*w.first()?, *w.last()?)));
    let on_piece = stretches.filter(|s| covered(s) > SHORTEST && inside(&region, a + way * (0.5 * (s.0 + s.1))));
    let holds = |s: &(f64, f64)| (s.0..=s.1).contains(&click);
    let (lo, hi) = on_piece.max_by(|p, q| holds(p).cmp(&holds(q)).then(covered(p).total_cmp(&covered(q))))?;
    let middle = a + way * (0.5 * (lo.max(0.0) + hi.min(length)));
    Some(on(middle, a).and_then(|first| {
        let second = on(middle, b)?;
        Ok(if click < 0.5 * (lo + hi) { (first, second) } else { (second, first) })
    }))
}

/// The point of the edge that the line from `from`, on the piece, to its end `end` stands for: the end
/// itself or, drawn out beyond the piece, where it leaves it.
fn end_on_edge(outline: &Line, tips: &[Point], from: Point, end: Point) -> Result<Point, DrawnError> {
    let reach = from.distance(end);
    let way: Vec2 = (end - from) / reach;
    let ray = Straight::new(from + way * NEAR, from + way * 1_000.0);
    let mut at: Vec<f64> = outline.iter_segments().flat_map(|c| hits(&c, ray)).map(|h| from.distance(ray.eval(h.on_line))).collect();
    at.sort_by(f64::total_cmp);
    at.dedup_by(|p, q| (*p - *q).abs() < 1e-3);
    let first = at.first().copied();
    let edge = outline.nearest(end).filter(|n| n.distance <= NEAR);
    let found = match first {
        Some(d) if reach >= d - NEAR => {
            if at.get(1).is_some_and(|next| *next <= reach + NEAR && *next > d + NEAR) {
                return Err(CutError::Crosses.into());
            }
            match edge {
                Some(n) if n.distance < 1e-6 => end,
                _ => from + way * d,
            }
        }
        _ => match edge {
            Some(n) => n.p,
            None => {
                let tip = tips.iter().copied().min_by(|p, q| p.distance(end).total_cmp(&q.distance(end)));
                return Err(match tip.filter(|t| t.distance(end) <= MEANT) {
                    Some(t) if (t - end).cross(way).abs() <= NEAR => DrawnError::ShortOfTip(10.0 * t.distance(end)),
                    Some(t) => DrawnError::BesideTip(10.0 * t.distance(end)),
                    None => match first {
                        Some(d) => DrawnError::ShortOfEdge(10.0 * (d - reach)),
                        None => CutError::Outside.into(),
                    },
                });
            }
        },
    };
    // Aimed at a corner, it takes the corner.
    let corner = outline.nodes.iter().map(|n| n.p).min_by(|p, q| p.distance(found).total_cmp(&q.distance(found)));
    Ok(corner.filter(|c| c.distance(found) <= NEAR).unwrap_or(found))
}
