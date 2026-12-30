//! Strips along the waist of trousers with their darts closed, as bands and yokes are, and the waist with its
//! dart moved to another place.

use kurbo::{Affine, Point, Vec2};

use super::run::{Run, unit};
use super::waist::{Dart, Waist};
use super::{Leg, TrouserError};
use crate::bridge::bridged;
use crate::shape::Line;

/// An edge over a closed dart is evened out no farther than this from the dart (cm).
const REACH: f64 = 3.0;
/// A dart that ends less than this below a strip ends at its edge: the rest would be too short to sew (cm).
const SPARE: f64 = 2.1;

/// Several seams in a row, each where it lies once the darts between them are closed, as one even edge.
fn even(seams: &[Run], by: &[Affine]) -> Run {
    let lines: Vec<Line> = seams.iter().zip(by).map(|(r, m)| r.line.turned(*m)).collect();
    let from = seams.iter().find_map(Run::first);
    match lines.as_slice() {
        [one] => Run { line: one.clone(), from: seams.first().map(|r| r.from.clone()).unwrap_or_default() },
        _ => Run::of(bridged(&lines, REACH), from),
    }
}

/// The turn about `tip` that closes a dart from `a` to `b`.
pub(crate) fn closing(a: Point, tip: Point, b: Point) -> Affine {
    let (u, v) = (a - tip, b - tip);
    Affine::rotate_about(u.cross(v).atan2(u.dot(v)), tip)
}

/// How each seam between `darts` lies once they are closed one after the other from the centre on. The one at the
/// centre stays.
pub(crate) fn closings(darts: &[Dart]) -> Vec<Affine> {
    let mut by = Affine::IDENTITY;
    let mut all = vec![by];
    for d in darts.iter().rev() {
        by *= closing(d.a, d.tip, d.b);
        all.push(by);
    }
    all.reverse();
    all
}

/// The motion that lays the way from `a` to `b` along the one from `c` to `d`, middle on middle.
pub(crate) fn over([a, b]: [Point; 2], [c, d]: [Point; 2]) -> Affine {
    let (v, w) = (b - a, d - c);
    Affine::translate(c.midpoint(d).to_vec2()) * Affine::rotate(v.cross(w).atan2(v.dot(w))) * Affine::translate(-a.midpoint(b).to_vec2())
}

/// A strip with its darts closed, its centre where it was.
#[derive(Clone, Debug)]
pub(crate) struct Strip {
    /// The edges from the side to the centre.
    pub top: Run,
    pub low: Run,
    /// How each of its parts moved, from the side to the centre.
    pub by: Vec<Affine>,
    /// Where the darts were at the lower edge.
    pub joints: Vec<Point>,
}

impl Strip {
    /// The seams `tops` and `lows` of its parts, moved by `by` and evened out. Both edges stay as long as their
    /// seams are together: for that the outermost part moves a little more.
    pub fn new(tops: &[Run], lows: &[Run], mut by: Vec<Affine>) -> Result<Self, TrouserError> {
        let bad = TrouserError::NoRoom;
        let want = [tops, lows].map(|all| all.iter().map(Run::length).sum::<f64>());
        let first = by.first().copied().ok_or(bad)?;
        let joints: Vec<Point> = lows.iter().zip(&by).take(by.len().saturating_sub(1)).map(|(r, m)| *m * r.end()).collect();
        if let (Some(joint), Some(low)) = (joints.first().copied(), lows.first()) {
            let along = unit(joint - first * low.start());
            let made = |x: f64, turn: f64| {
                let mut all = by.clone();
                if let Some(m) = all.first_mut() {
                    *m = Affine::translate(-x * along) * Affine::rotate_about(turn, joint) * first;
                }
                let off = [even(tops, &all).length() - want[0], even(lows, &all).length() - want[1]];
                (all, off)
            };
            let (mut x, mut turn) = (0.0, 0.0);
            let mut off = made(x, turn).1;
            for _ in 0..30 {
                if off.iter().all(|v| v.abs() < 1e-9) {
                    break;
                }
                let (dx, dt) = (1e-4, 1e-5);
                let (one, two) = (made(x + dx, turn).1, made(x, turn + dt).1);
                let [a, b, c, d] = [(one[0] - off[0]) / dx, (two[0] - off[0]) / dt, (one[1] - off[1]) / dx, (two[1] - off[1]) / dt];
                let det = a * d - b * c;
                if det.abs() < 1e-9 {
                    return Err(bad);
                }
                x -= (d * off[0] - b * off[1]) / det;
                turn -= (a * off[1] - c * off[0]) / det;
                off = made(x, turn).1;
            }
            if off.iter().any(|v| v.is_nan() || v.abs() > 1e-6) || x.abs() > 2.0 || turn.abs() > 0.3 {
                return Err(bad);
            }
            by = made(x, turn).0;
        }
        Ok(Self { top: even(tops, &by), low: even(lows, &by), by, joints })
    }

    /// How its outermost part moved.
    pub fn outer(&self) -> Affine {
        self.by.first().copied().unwrap_or_default()
    }

    /// Its outline, with these runs down the centre and up the side; the side is given where it was.
    pub fn ring(&self, centre: Run, side: &Run) -> Run {
        Run::ring([self.top.clone(), centre, self.low.back(), side.turned(self.outer())])
    }
}

/// The seams of the waist `by` below it. Darts that end above there meet at one place.
pub(crate) fn below(leg: &Leg, waist: &Waist, by: f64) -> Vec<Run> {
    let mut ends = vec![leg.side.split_along(leg.side.length() - by).0.end()];
    for d in &waist.darts {
        let down = |p: Point| {
            let long = p.distance(d.tip);
            if long > by { p + by * unit(d.tip - p) } else { d.tip }
        };
        ends.extend([down(d.a), down(d.b)]);
    }
    ends.push(leg.centre.split_along(by).1.start());
    let seam = |(p, old): (&[Point], &Run)| if let [a, b] = p { old.fitted(*a, *b) } else { old.clone() };
    ends.chunks(2).zip(&waist.seams).map(seam).collect()
}

/// Cut the strip from `from` to `to` cm below the waist off `leg`, and what is above it. The leg keeps the darts that go on
/// below it. Returns the strip and its outline.
pub(crate) fn cut_strip(leg: &mut Leg, from: f64, to: f64) -> Result<(Strip, Run), TrouserError> {
    let mut waist = leg.parts_of_waist();
    let (side, centre) = (leg.side.length(), leg.centre.length());
    if to > side - 5.0 || to > centre - 5.0 {
        return Err(TrouserError::TooLow);
    }
    // A dart that ends inside the strip or just below it runs out at its lower edge.
    for d in &mut waist.darts {
        let m = d.a.midpoint(d.b);
        if d.tip.distance(m) < to + SPARE {
            d.tip = m + to * unit(d.tip - m);
        }
    }
    let ending = |d: &Dart| d.tip.distance(d.a.midpoint(d.b)) < to + 1e-6;
    let (tops, mut lows) = (below(leg, &waist, from), below(leg, &waist, to));
    for (i, d) in waist.darts.iter().enumerate().filter(|(_, d)| ending(d)) {
        // Both seams meet at the tip then.
        for (k, at_end) in [(i, true), (i + 1, false)] {
            if let Some(r) = lows.get_mut(k) {
                *r = if at_end { r.fitted(r.start(), d.tip) } else { r.fitted(d.tip, r.end()) };
            }
        }
    }
    lows.iter_mut().for_each(|r| r.from.iter_mut().for_each(|f| *f = None));
    if lows.iter().any(|r| r.length() < 0.3) {
        return Err(TrouserError::NoRoom);
    }
    let seat = leg.seat();
    if lows.first().is_some_and(|r| r.start().y > seat) || lows.last().is_some_and(|r| r.end().y > seat) {
        return Err(TrouserError::YokeTooLow);
    }
    let strip = Strip::new(&tops, &lows, closings(&waist.darts))?;
    let (beside, middle) = (leg.side.part(side - to, side - from), leg.centre.part(from, to));
    let ring = strip.ring(middle, &beside);
    let kept: Vec<bool> = waist.darts.iter().map(|d| !ending(d)).collect();
    let mut seams: Vec<Run> = vec![];
    let mut darts = vec![];
    for (i, low) in lows.iter().enumerate() {
        let after = i.checked_sub(1);
        match after.and_then(|k| Some((k, kept.get(k)?))) {
            Some((_, false)) => {
                if let Some(last) = seams.pop() {
                    seams.push(last.then(low.clone()));
                }
            }
            Some((k, true)) => {
                if let (Some(d), Some(last)) = (waist.darts.get(k), seams.last()) {
                    darts.push(Dart { a: last.end(), b: low.start(), tip: d.tip });
                }
                seams.push(low.clone());
            }
            None => seams.push(low.clone()),
        }
    }
    (leg.side, leg.centre) = (leg.side.part(0.0, side - to), leg.centre.part(to, centre));
    leg.waist = Waist { seams, darts }.edge(None);
    leg.fit_lines();
    Ok((strip, ring))
}

/// The waist from the side and the one to the centre, with nothing between them but the cloth of all its darts:
/// that lies `from` cm from the centre now. The parts beside the darts only slide along.
pub(crate) fn dart_moved(waist: &Waist, from: f64) -> Result<(Run, Run), TrouserError> {
    let place = waist.length() - from;
    if from < 0.5 || place < 0.5 {
        return Err(TrouserError::NoRoom);
    }
    let mouths: Vec<Vec2> = waist.darts.iter().map(|d| d.b - d.a).collect();
    let mut left = Run::default();
    let mut slid = Vec2::ZERO;
    for (i, r) in waist.seams.iter().enumerate() {
        left = left.then(r.moved(slid));
        slid -= mouths.get(i).copied().unwrap_or_default();
    }
    let mut right = Run::default();
    slid = Vec2::ZERO;
    for (i, r) in waist.seams.iter().enumerate().rev() {
        right = r.moved(slid).then(right);
        slid += i.checked_sub(1).and_then(|k| mouths.get(k)).copied().unwrap_or_default();
    }
    Ok((left.split_along(place).0, right.split_along(place).1))
}

/// The edge of the cloth in a fold that runs out at `apex`: from `edge`, which leads away from the fold where it is seen,
/// round the inner fold at half of `angle`, to where the visible fold is laid.
pub(crate) fn fold_edge(edge: &Run, apex: Point, angle: f64) -> Option<[Run; 2]> {
    let p = edge.start();
    let ray = p - apex;
    let turned = edge.turned(Affine::reflect(apex, ray));
    let half = (Affine::rotate(0.5 * angle) * ray.to_point()).to_vec2();
    let far = 3.0 * ray.hypot();
    let inner = kurbo::Line::new(apex, apex + far * unit(half));
    let hit = turned.line.iter_segments().enumerate().find_map(|(i, s)| {
        let h = crate::meet::hits(&s, inner).into_iter().next()?;
        Some(crate::shape::Place { seg: i, t: h.on_curve, p: inner.p0.lerp(inner.p1, h.on_line), distance: 0.0 })
    })?;
    let first = turned.split(&hit).0;
    let second = first.turned(Affine::reflect(apex, half)).back();
    Some([first, second])
}
