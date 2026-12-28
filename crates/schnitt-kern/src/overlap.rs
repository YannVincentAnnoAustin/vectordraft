//! Where a piece lies on itself: an outline that crosses itself surrounds a part of the piece twice, or
//! turns it inside out. No cutting line can be drawn there until the outline is corrected.

use kurbo::{ParamCurve, Point, Vec2};

use crate::shape::{Line, STRAIGHT, bend};

/// Into how many straight pieces a curved segment is divided to look at it.
const STEPS: u32 = 24;
/// How far beside the edge is looked at what lies there (cm). What lies on itself by less, as the legs of
/// a closed curved dart do, shows on no pattern.
const BESIDE: f64 = 0.01;
/// A shorter stretch of the edge than this tells nothing (cm).
const SHORT: f64 = 2e-3;

/// The stretches of `outline` that bound what it surrounds twice or inside out, each as a row of points.
/// Empty when the piece lies nowhere on itself. Passing through one point twice, as two darts with one
/// tip do, is no overlap.
pub fn overlaps(outline: &Line) -> Vec<Vec<Point>> {
    let round = flat(outline);
    let n = round.len();
    if !outline.closed || n < 4 || !round.iter().all(|p| p.is_finite()) {
        return vec![];
    }
    let edge = |i: usize| Some((*round.get(i % n)?, *round.get((i + 1) % n)?));
    // Where each edge is met by another one, from 0 to 1.
    let mut met: Vec<Vec<f64>> = vec![vec![]; n];
    let mut any = false;
    for i in 0..n {
        for k in i + 1..n {
            let (Some(a), Some(b)) = (edge(i), edge(k)) else { continue };
            // Neighbours always meet at the point between them.
            let beside = k == i + 1 || (i == 0 && k + 1 == n);
            if let Some((u, v)) = meet(a, b).filter(|_| !beside) {
                any = true;
                met.get_mut(i).into_iter().for_each(|m| m.push(u));
                met.get_mut(k).into_iter().for_each(|m| m.push(v));
            }
        }
    }
    if !any {
        return vec![];
    }
    let area: f64 = (0..n).filter_map(edge).map(|(a, b)| a.to_vec2().cross(b.to_vec2())).sum();
    let way = if area < 0.0 { -1 } else { 1 };
    let mut out: Vec<Vec<Point>> = vec![];
    for (i, mut at) in met.into_iter().enumerate() {
        let Some((a, b)) = edge(i) else { continue };
        at.extend([0.0, 1.0]);
        at.sort_by(f64::total_cmp);
        for (from, to) in at.iter().zip(at.iter().skip(1)) {
            let (p, q) = (a.lerp(b, *from), a.lerp(b, *to));
            let (v, middle) = (q - p, p.midpoint(q));
            // Of the shortest pieces only those that go on from one that counted are kept.
            let joins = out.last().and_then(|l| l.last()).is_some_and(|l| l.distance(p) < 1e-9);
            if v.hypot() < SHORT {
                if joins && v.hypot() > 0.0 {
                    out.last_mut().into_iter().for_each(|l| l.push(q));
                }
                continue;
            }
            let side = Vec2::new(-v.y, v.x) * (BESIDE / v.hypot());
            let bad = [middle + side, middle - side].iter().any(|p| {
                let w = way * winding(&round, *p);
                !(0..=1).contains(&w)
            });
            match (bad, joins) {
                (true, true) => out.last_mut().into_iter().for_each(|l| l.push(q)),
                (true, false) => out.push(vec![p, q]),
                _ => {}
            }
        }
    }
    out.retain(|l| l.iter().zip(l.iter().skip(1)).map(|(a, b)| a.distance(*b)).sum::<f64>() >= SHORT);
    out
}

/// Does the piece lie on itself anywhere?
pub fn overlaps_itself(outline: &Line) -> bool {
    !overlaps(outline).is_empty()
}

/// The outline as a row of points, a curve in steps; none twice in a row.
pub(crate) fn flat(outline: &Line) -> Vec<Point> {
    let mut out: Vec<Point> = vec![];
    for s in outline.iter_segments() {
        let steps = if bend(&s) <= STRAIGHT { 1 } else { STEPS };
        for k in 0..steps {
            let p = s.eval(f64::from(k) / f64::from(steps));
            if out.last().is_none_or(|l| l.distance(p) > 1e-9) {
                out.push(p);
            }
        }
    }
    if out.len() > 1 && out.first().zip(out.last()).is_some_and(|(a, b)| a.distance(*b) < 1e-9) {
        out.pop();
    }
    out
}

/// Where two straight edges meet, at their ends too: how far along each. None for parallel ones.
pub(crate) fn meet((a, b): (Point, Point), (c, d): (Point, Point)) -> Option<(f64, f64)> {
    const REACH: f64 = 1e-9;
    let apart = |a: f64, b: f64, c: f64, d: f64| a.min(b) > c.max(d) + REACH || c.min(d) > a.max(b) + REACH;
    if apart(a.x, b.x, c.x, d.x) || apart(a.y, b.y, c.y, d.y) {
        return None;
    }
    let (v, w) = (b - a, d - c);
    let cross = v.cross(w);
    if cross.abs() < 1e-12 * v.hypot() * w.hypot() {
        return None;
    }
    let (u, t) = ((c - a).cross(w) / cross, (c - a).cross(v) / cross);
    let on = |t: f64, len: f64| t * len > -REACH && (t - 1.0) * len < REACH;
    (on(u, v.hypot()) && on(t, w.hypot())).then_some((u.clamp(0.0, 1.0), t.clamp(0.0, 1.0)))
}

/// How often the closed row of points runs around `p`: with the sign of its area.
pub(crate) fn winding(round: &[Point], p: Point) -> i32 {
    let edges = round.iter().zip(round.iter().cycle().skip(1));
    edges
        .map(|(a, b)| {
            let left = (*b - *a).cross(p - *a);
            match (a.y <= p.y, b.y <= p.y) {
                (true, false) if left > 0.0 => 1,
                (false, true) if left < 0.0 => -1,
                _ => 0,
            }
        })
        .sum()
}
