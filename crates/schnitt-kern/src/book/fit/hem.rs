//! Darts that lie open in an edge, and a hem that moves with them.

use kurbo::{Affine, Point, Vec2};

use super::form::shifted;
use crate::book::NO_ROOM;
use crate::book::darts::shared::Res;
use crate::lay_on::run::{at, chain, cut, end, far_along, long, start};
use crate::shape::{Line, backwards};

/// The darts that are open in `run`, a part of the edge `line`: both ends of the mouth and the tip.
pub fn open_in(line: &Line, run: &Line) -> Vec<[Point; 3]> {
    let on = |p: Point| run.nearest(p).filter(|n| n.distance < 0.02).map(|_| far_along(run, p));
    let ends = |d: &crate::closed::OpenDart| {
        let (a, b, _) = (on(d.ends[0])?, on(d.ends[1])?, on(d.tip)?);
        let (a, b) = whole_dart(run, a.min(b), a.max(b));
        Some([at(run, a)?, at(run, b)?, d.tip])
    };
    crate::closed::open_darts(line).iter().filter_map(ends).collect()
}

/// `hem` with its ends moved: the `darts` that are open in it turn about their tips and stay as they are, what lies
/// between them moves by its share.
pub fn hem_moved(hem: &Line, darts: &[[Point; 3]], first: Vec2, last: Vec2) -> Res<Line> {
    let whole = long(hem);
    let mut darts: Vec<(f64, f64, Point)> = darts.iter().map(|[a, b, tip]| (far_along(hem, *a), far_along(hem, *b), *tip)).collect();
    darts.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut parts: Vec<Line> = vec![];
    let (mut rest, mut from, mut by) = (hem.clone(), 0.0, first);
    for (a, b, tip) in darts {
        let [before, after] = cut(&rest, a - from).ok_or(NO_ROOM)?;
        let [legs, after] = cut(&after, b - a).ok_or(NO_ROOM)?;
        let (legs, more) = alike(legs, tip);
        let after = shifted(&after, more, false);
        let (p, q) = (start(&legs), end(&legs));
        let share = a / whole;
        let middle = p.midpoint(q);
        let to = middle + first * (1.0 - share) + last * share;
        let turn = Affine::rotate_about((middle - tip).cross(to - tip).atan2((middle - tip).dot(to - tip)), tip);
        parts.push(shifted(&shifted(&before, by, false), turn * p - p, true));
        parts.push(legs.turned(turn));
        (rest, from, by) = (after, b, turn * q - q);
    }
    parts.push(shifted(&shifted(&rest, by, false), last, true));
    Ok(chain(&parts.iter().collect::<Vec<_>>()))
}

/// The legs of a dart, the second one as the mirror of the first if a cut across left it a little longer or shorter; and
/// how that moved its end.
fn alike(legs: Line, tip: Point) -> (Line, Vec2) {
    let whole = long(&legs);
    let Some([first, second]) = cut(&legs, far_along(&legs, tip)) else { return (legs, Vec2::ZERO) };
    let (p, q) = (start(&first), end(&second));
    let off = long(&first) - long(&second);
    if !(1e-4..0.3).contains(&off.abs()) {
        return (legs, Vec2::ZERO);
    }
    let (v, w) = (p - tip, q - tip);
    let half = (0.5 * p.distance(q) / v.hypot().max(0.01 * whole)).clamp(0.0, 1.0).asin();
    let axis = Affine::rotate(if v.cross(w) > 0.0 { half } else { -half }) * v.to_point();
    let mirror = Affine::reflect(tip, axis.to_vec2());
    let made = chain(&[&first, &backwards(&first.turned(mirror))]);
    let by = end(&made) - q;
    (made, by)
}

/// The dart in `hem` between these places with what its legs run on in below a bend, as long as both are alike.
fn whole_dart(hem: &Line, mut a: f64, mut b: f64) -> (f64, f64) {
    let marks: Vec<f64> = hem.nodes.iter().map(|n| far_along(hem, n.p)).collect();
    let mouth = |a: f64, b: f64| at(hem, a).zip(at(hem, b)).map_or(0.0, |(p, q)| p.distance(q));
    loop {
        let up = marks.iter().copied().filter(|m| *m < a - 0.05).fold(f64::NAN, f64::max);
        let on = marks.iter().copied().filter(|m| *m > b + 0.05).fold(f64::NAN, f64::min);
        if !((a - up - on + b).abs() < 0.05 && mouth(up, on) < 1.6 * mouth(a, b)) {
            return (a, b);
        }
        (a, b) = (up, on);
    }
}
