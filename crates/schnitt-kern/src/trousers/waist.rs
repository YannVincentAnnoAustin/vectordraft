//! The waist of trousers and its darts: lowering it to the hip, raising it as a band cut in one, and
//! doing without the dart in front.

use kurbo::{Point, Vec2};

use super::legs::Pair;
use super::run::{Run, unit};
use super::{Leg, TrouserError};
use crate::shape::Line;
use crate::split::darts;

/// The narrowest and the widest mouth, and the shortest leg of a dart (cm).
const MOUTH: (f64, f64) = (0.1, 9.0);
const SHORTEST: f64 = 2.0;

/// A dart at the waist: where its mouth begins on the side towards the side seam, its tip, and where the
/// mouth ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dart {
    pub a: Point,
    pub tip: Point,
    pub b: Point,
}

impl Dart {
    pub fn wide(&self) -> f64 {
        self.a.distance(self.b)
    }

    /// The same with its mouth `wide`, taken off or added at both legs alike; they stay equally long.
    pub(crate) fn resized(&self, wide: f64) -> Self {
        let (m, half) = (self.a.midpoint(self.b), 0.5 * (self.b - self.a) * wide / self.wide().max(1e-9));
        Self { a: m - half, b: m + half, ..*self }
    }
}

/// The waist in its parts: seams and between them darts, from the side to the centre.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Waist {
    pub seams: Vec<Run>,
    pub darts: Vec<Dart>,
}

impl Waist {
    /// Once the darts are closed.
    pub fn length(&self) -> f64 {
        self.seams.iter().map(Run::length).sum()
    }

    /// The waist as an edge again: between the seams it runs down and up the darts.
    pub fn edge(&self, legs: Option<usize>) -> Run {
        let mut out = Run::default();
        for (i, seam) in self.seams.iter().enumerate() {
            if let Some(d) = i.checked_sub(1).and_then(|k| self.darts.get(k)) {
                let from = out.end();
                out = out.then(Run::straight([from, d.tip, seam.start()], legs));
            }
            out = out.then(seam.clone());
        }
        out
    }
}

impl Leg {
    /// Darts that are drawn at the waist as lines are cut out of the edge, as the others are.
    pub fn cut_darts(&mut self) {
        let piece = crate::shape::Piece { outline: self.outline(), inner: self.inner.iter().map(|i| i.line.clone()).collect() };
        for d in darts(&piece).into_iter().filter(|d| d.other.is_none()) {
            let [Some(p), Some(q)] = d.legs.each_ref().map(|l| l.nodes.last().map(|n| n.p)) else { continue };
            let (a, b) = if p.x < q.x { (p, q) } else { (q, p) };
            let near = |p: Point| self.waist.line.nearest(p).filter(|n| n.distance < 0.1);
            if self.waist.line.nodes.iter().any(|n| n.p.distance(d.tip) < 0.05) || !(MOUTH.0..MOUTH.1).contains(&a.distance(b)) {
                continue;
            }
            let (Some(first), Some(_)) = (near(a), near(b)) else { continue };
            let (left, rest) = self.waist.split(&first);
            let Some(second) = rest.line.nearest(b) else { continue };
            let right = rest.split(&second).1;
            self.waist = left.then(Run::straight([first.p, d.tip, second.p], None)).then(right);
            let cloth = Line::polygon([a, d.tip, b]);
            let on = |p: Point| crate::shape::inside(&cloth.to_path(), p) || cloth.nearest(p).is_some_and(|n| n.distance < 0.02);
            self.inner.retain(|i| i.line.closed || !i.line.nodes.iter().all(|n| on(n.p)));
        }
    }

    /// The waist and its darts.
    pub(crate) fn parts_of_waist(&mut self) -> Waist {
        self.cut_darts();
        let line = &self.waist.line;
        let corners: Vec<usize> = (1..line.nodes.len().saturating_sub(1)).filter(|i| crate::measure::is_corner(line, *i)).collect();
        let at = |i: usize| line.nodes.get(i).map(|n| n.p).unwrap_or_default();
        let (mut seams, mut darts, mut from) = (vec![], vec![], 0);
        let mut left = corners.as_slice();
        while let [i, t, k, ..] = *left {
            let d = Dart { a: at(i), tip: at(t), b: at(k) };
            let deep = (d.tip - d.a.midpoint(d.b)).hypot();
            let below = d.tip.y > d.a.y.max(d.b.y);
            if below && deep > SHORTEST && deep > d.wide() && (MOUTH.0..MOUTH.1).contains(&d.wide()) {
                seams.push(self.stretch(from, i));
                darts.push(d);
                from = k;
                left = left.get(3..).unwrap_or(&[]);
            } else {
                left = left.get(1..).unwrap_or(&[]);
            }
        }
        seams.push(self.stretch(from, line.nodes.len().saturating_sub(1)));
        Waist { seams, darts }
    }

    fn stretch(&self, from: usize, to: usize) -> Run {
        let mut nodes = self.waist.line.nodes.get(from..=to).unwrap_or(&[]).to_vec();
        if let Some(n) = nodes.first_mut() {
            *n = n.without_in();
        }
        if let Some(n) = nodes.last_mut() {
            *n = n.without_out();
        }
        Run { line: Line { nodes, closed: false }, from: self.waist.from.get(from..to).unwrap_or(&[]).to_vec() }
    }

    /// How long the waist is once its darts are closed.
    pub fn waist_width(&self) -> f64 {
        self.clone().parts_of_waist().length()
    }

    /// The darts at its waist.
    pub fn darts(&self) -> Vec<Dart> {
        self.clone().parts_of_waist().darts
    }

    /// The dart nearest to the centre moved along the waist, until its mouth ends no farther right than at
    /// `x`. The edge between closes up behind it, so the waist stays as long.
    pub fn dart_aside(&mut self, x: f64) -> Result<Option<Dart>, TrouserError> {
        let mut w = self.parts_of_waist();
        let (Some(dart), Some(last), Some(seam)) = (w.darts.pop(), w.seams.pop(), w.seams.pop()) else { return Ok(None) };
        let by = dart.b.x - x;
        if by <= 0.0 {
            return Ok(Some(dart));
        }
        if seam.length() < by + 1.0 {
            return Err(TrouserError::NoRoom);
        }
        let mouth = dart.b - dart.a;
        let (rest, passed) = seam.split_along(seam.length() - by);
        let to = rest.end();
        let moved = Dart { a: to, tip: dart.tip + (to - dart.a), b: to + mouth };
        w.seams.extend([rest, passed.moved(mouth).then(last)]);
        w.darts.push(moved);
        let edge = w.edge(self.dart_legs());
        self.waist = edge;
        Ok(Some(moved))
    }

    pub(crate) fn dart_legs(&self) -> Option<usize> {
        self.waist.first()
    }

    /// The upper ends of the side seam and of the centre moved to the right by so much; it fades out to the
    /// seat line, where both run on without a bend.
    pub(crate) fn tops_moved(&mut self, side: f64, centre: f64) {
        let seat = self.seat();
        let faded = |top: Point, by: f64| {
            move |p: Point| {
                let s = ((seat - p.y) / (seat - top.y).max(1.0)).max(0.0);
                Vec2::new(by * s * s, 0.0)
            }
        };
        let split = |r: &Run| r.at_height(seat).map(|at| r.split(&at));
        if side != 0.0
            && let Some((below, above)) = split(&self.side)
        {
            self.side = below.then(above.bent_by(faded(self.side.end(), side)));
        }
        if centre != 0.0
            && let Some((above, below)) = split(&self.centre)
        {
            self.centre = above.bent_by(faded(self.centre.start(), centre)).then(below);
        }
    }

    /// One waistline in place of all of it, square to the centre and to the side.
    pub(super) fn smooth_waist(&mut self) {
        let (a, b) = (self.side.end(), self.centre.start());
        let level = unit(b - a);
        let (side, centre) = (self.side.into_end(), self.centre.out());
        // Square to the seams, but never steeper than the waist can be.
        let near = |v: Vec2| if v.dot(level) > 0.94 { v } else { level };
        self.waist = Run::bent(a, near(Vec2::new(-side.y, side.x)), b, near(Vec2::new(centre.y, -centre.x)), self.dart_legs());
    }
}

/// How a waist is lowered or loses its dart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lowered {
    /// So far down along the side and the centre.
    pub by: f64,
    /// The dart in front goes; so much of what is left of it is taken off at the centre (0 to 1), the rest at
    /// the side.
    pub at_centre: f64,
    /// The back is taken in at the side like the front and as much at its centre, and its dart gets smaller by that.
    pub back: bool,
}

/// Lower `leg` by `by`. Darts that end above the new waist go; the others keep their legs.
fn lowered(leg: &mut Leg, by: f64) -> Result<Waist, TrouserError> {
    let waist = leg.parts_of_waist();
    if by <= 0.0 {
        return Ok(waist);
    }
    let seat = leg.seat();
    let side = leg.side.split_along(leg.side.length() - by).0;
    let centre = leg.centre.split_along(by).1;
    if side.end().y > seat - 1.0 || centre.start().y > seat - 1.0 {
        return Err(TrouserError::TooLow);
    }
    let (from, to) = (side.end(), centre.start());
    let mut ends = vec![from];
    let mut kept = vec![];
    for d in &waist.darts {
        let long = d.a.distance(d.tip).min(d.b.distance(d.tip));
        if long > by + 0.5 {
            let (a, b) = (d.a + by * unit(d.tip - d.a), d.b + by * unit(d.tip - d.b));
            kept.push(Dart { a, b, ..*d });
            ends.extend([a, b]);
        }
    }
    ends.push(to);
    // The seams keep their shape. Where a dart is gone the two beside it are one straight way.
    let all = kept.len() == waist.darts.len();
    let seam = |(i, p): (usize, &[Point])| match (p, waist.seams.get(i)) {
        ([a, b], Some(old)) if all => old.fitted(*a, *b),
        ([a, b], _) => Run::straight([*a, *b], leg.waist.first()),
        _ => Run::default(),
    };
    let seams = ends.chunks(2).enumerate().map(seam).collect();
    (leg.side, leg.centre) = (side, centre);
    Ok(Waist { seams, darts: kept })
}

impl Pair {
    /// Lower the waist to the hip and take the front's dart into its seams.
    pub fn lowered(mut self, how: Lowered) -> Result<(Self, [f64; 2]), TrouserError> {
        let before = [self.front.side.length(), self.back.side.length()];
        let front = lowered(&mut self.front, how.by)?;
        let back = lowered(&mut self.back, how.by)?;
        let widths = [front.length(), back.length()];
        let rest: f64 = front.darts.iter().map(Dart::wide).sum();
        let mut taken = 0.0;
        let legs = self.front.dart_legs();
        if rest > 0.0 {
            // As wide as the waist was there with its dart closed: a little more or less makes the curve so.
            let from = self.front.clone();
            let (mut all, mut last) = (rest, 0.0);
            for _ in 0..40 {
                self.front = from.clone();
                self.front.tops_moved(all * (1.0 - how.at_centre), -all * how.at_centre);
                self.front.smooth_waist();
                last = self.front.waist.length() - widths[0];
                if last.abs() < 1e-9 {
                    break;
                }
                all += last;
            }
            if last.abs() > 1e-6 {
                return Err(TrouserError::NoRoom);
            }
            taken = all * (1.0 - how.at_centre);
        } else {
            self.front.waist = front.edge(legs);
        }
        let legs = self.back.dart_legs();
        let spare: f64 = back.darts.iter().map(Dart::wide).sum();
        // The side seams are sewn together from the hem up: they end at the same length.
        let side = self.front.side.length() - before[0] + before[1];
        if how.back && taken > 0.0 && spare > 0.0 {
            restored(&mut self.back, &back, 2.0 * taken.min(0.5 * spare), 0.5, widths[1], side)?;
        } else {
            self.back.side = self.back.side.with_length(side).ok_or(TrouserError::NoRoom)?;
            self.back.waist = back.edge(legs);
            let end = self.back.side.end();
            if let Some(n) = self.back.waist.line.nodes.first_mut() {
                *n = crate::split::moved(*n, end);
            }
        }
        self.front.fit_lines();
        self.back.fit_lines();
        let bad = [&self.front, &self.back].iter().any(|l| crate::shape::crosses_itself(&l.outline()));
        if bad { Err(TrouserError::NoRoom) } else { Ok((self, widths)) }
    }
}

/// Take `extra` cm off the waist, by the share `at_side` (0 to 1) at the side and the rest at the centre, and make the darts
/// as wide as it takes for the waist to be `wide` once they are closed. The side seam gets `side` long. Without
/// darts it is taken off at the seams until the waist is right.
pub(crate) fn restored(leg: &mut Leg, waist: &Waist, extra: f64, at_side: f64, wide: f64, side: f64) -> Result<(), TrouserError> {
    let from = leg.clone();
    let legs = leg.dart_legs();
    let made = |extra: f64, darts: f64| -> Option<(Leg, Waist)> {
        let mut leg = from.clone();
        leg.tops_moved(extra * at_side, -extra * (1.0 - at_side));
        leg.side = leg.side.with_length(side)?;
        let darts: Vec<Dart> = waist.darts.iter().map(|d| d.resized(d.wide() * darts)).collect();
        let mut ends = vec![leg.side.end()];
        ends.extend(darts.iter().flat_map(|d| [d.a, d.b]));
        ends.push(leg.centre.start());
        let seams = ends.chunks(2).zip(&waist.seams).map(|(p, old)| if let [a, b] = p { old.fitted(*a, *b) } else { old.clone() }).collect();
        Some((leg, Waist { seams, darts }))
    };
    let mut now = made(extra, 1.0).ok_or(TrouserError::NoRoom)?;
    if waist.darts.is_empty() {
        let mut all = extra;
        for _ in 0..40 {
            let missing = now.1.length() - wide;
            if missing.abs() < 1e-10 {
                break;
            }
            all += missing;
            now = made(all, 1.0).ok_or(TrouserError::NoRoom)?;
        }
    } else {
        let (mut low, mut high) = (0.0, 4.0);
        for _ in 0..60 {
            let m = 0.5 * (low + high);
            now = made(extra, m).ok_or(TrouserError::NoRoom)?;
            if now.1.length() > wide { low = m } else { high = m }
        }
    }
    if (now.1.length() - wide).abs() > 1e-6 {
        return Err(TrouserError::NoRoom);
    }
    // What is left of a dart that is all but gone would only be a notch: the seams take it.
    if !now.1.darts.is_empty() && now.1.darts.iter().all(|d| d.wide() < 0.15) {
        let whole = Waist { seams: vec![Run::straight([now.0.side.end(), now.0.centre.start()], legs)], darts: vec![] };
        return restored(leg, &whole, extra, at_side, wide, side);
    }
    *leg = now.0;
    leg.waist = now.1.edge(legs);
    Ok(())
}

/// The upper edge of a band cut on above the waist: a seam for each one of the waist, and the darts with their
/// ends up there, before and behind each.
type Raised = (Vec<Run>, Vec<(Point, Dart, Point)>);

/// The edge `up` above `waist`: the side goes straight up, out by `out`, the centre goes on as it runs or square to
/// the waist, and the darts are `narrower` up there.
pub(crate) fn above(leg: &Leg, waist: &Waist, up: f64, out: f64, narrower: f64, square: bool) -> Raised {
    let (s, c) = (leg.side.end(), leg.centre.start());
    let side = s + Vec2::new(-out, -(up * up - out * out).max(0.0).sqrt());
    let over = |r: &Run| up * Vec2::new(r.into_end().y, -r.into_end().x);
    let on = match waist.seams.last() {
        Some(last) if square => over(last),
        _ => -up * leg.centre.out(),
    };
    let centre = c + on;
    let mut darts = vec![];
    let mut ends = vec![side];
    for d in &waist.darts {
        let across = unit(d.b - d.a);
        let way = up * Vec2::new(across.y, -across.x);
        let half = 0.5 * narrower.min(d.wide() - 0.1).max(0.0);
        let (a, b) = (d.a + way + half * across, d.b + way - half * across);
        darts.push((a, *d, b));
        ends.extend([a, b]);
    }
    ends.push(centre);
    let seams = ends.chunks(2).zip(&waist.seams).map(|(p, old)| if let [a, b] = p { old.fitted(*a, *b) } else { old.clone() }).collect();
    (seams, darts)
}

/// Raise the waist by `up` as a band cut in one with the piece: the side goes straight up, out by `out`, the centre goes on as it
/// runs, and the darts go on to the upper edge, where they are `narrower`. Returns the old waistline and the
/// length of the upper edge with the darts closed.
pub fn raised(leg: &mut Leg, up: f64, out: f64, narrower: f64, square: bool) -> Result<(Vec<Line>, f64), TrouserError> {
    let waist = leg.parts_of_waist();
    let (s, c) = (leg.side.end(), leg.centre.start());
    let (seams, darts) = above(leg, &waist, up, out, narrower, square);
    let side = seams.first().map_or(s, Run::start);
    let centre = seams.last().map_or(c, Run::end);
    let legs = leg.dart_legs();
    let mut edge = Run::default();
    for (i, seam) in seams.iter().enumerate() {
        if let Some((a, d, b)) = i.checked_sub(1).and_then(|k| darts.get(k)) {
            edge = edge.then(Run::straight([*a, d.a, d.tip, d.b, *b], legs));
        }
        edge = edge.then(seam.clone());
    }
    let long = seams.iter().map(Run::length).sum();
    let (of_side, of_centre) = (leg.side.last(), leg.centre.first());
    leg.side = leg.side.clone().then(Run::straight([s, side], of_side));
    leg.centre = Run::straight([centre, c], of_centre).then(leg.centre.clone());
    leg.waist = edge;
    leg.fit_lines();
    if crate::shape::crosses_itself(&leg.outline()) {
        return Err(TrouserError::NoRoom);
    }
    Ok((waist.seams.into_iter().map(|r| r.line).collect(), long))
}
