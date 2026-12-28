//! Half a piece in a frame of its own: the centre runs from the origin straight up, the piece lies to its
//! right, and the outline goes up the centre, along the neck, down the side and back along the lower edge.

use kurbo::{Affine, Point, Shape, Vec2};

use super::curve::pt;
use super::{Base, MadeError};
use crate::allowance::darts;
use crate::cut::{Amount, Cut, Side};
use crate::lapel::straight;
use crate::measure::{bends, is_corner, length, seams};
use crate::meet::hits;
use crate::over::over;
use crate::seam::Stretch;
use crate::shape::{Line, Node, Piece, backwards};
use crate::split::split;

/// How near a place counts as the same (cm).
pub(super) const NEAR: f64 = 1e-3;
const FAR: f64 = 1000.0;

/// A dart in the outline: both ends of its mouth, in the outline's order, and its tip.
#[derive(Clone, Copy, Debug)]
pub(super) struct Mouth {
    pub first: Point,
    pub tip: Point,
    pub second: Point,
}

#[derive(Clone, Debug)]
pub(super) struct Half {
    pub outline: Line,
    /// The upper end of the centre.
    pub top: Point,
    /// The lower outer corner.
    pub side: Point,
}

/// A bodice with its armhole.
#[derive(Clone, Debug)]
pub(super) struct Bodice {
    pub half: Half,
    /// Where the armhole begins at the shoulder and ends at the side seam.
    pub shoulder: Point,
    pub under: Point,
}

/// The index of the point of `line` at `p`.
pub(super) fn index(line: &Line, p: Point) -> Option<usize> {
    let near = |i: &usize| line.nodes.get(*i).map_or(f64::INFINITY, |n| n.p.distance(p));
    (0..line.nodes.len()).min_by(|a, b| near(a).total_cmp(&near(b))).filter(|i| near(i) < NEAR)
}

/// The part of the closed `line` from the point at `a` on to the one at `b`, as an open line.
pub(super) fn run(line: &Line, a: Point, b: Point) -> Option<Line> {
    let s = Stretch { from: index(line, a)?, to: index(line, b)? };
    let n = line.nodes.len();
    let count = s.segments(line).count();
    let mut nodes: Vec<Node> = (0..=count).filter_map(|k| line.nodes.get((s.from + k) % n).copied()).collect();
    if let Some(n) = nodes.first_mut() {
        *n = n.without_in();
    }
    if let Some(n) = nodes.last_mut() {
        *n = n.without_out();
    }
    Some(Line { nodes, closed: false })
}

/// `line` with the stretch between the points at `a` and `b` replaced by `by`, which runs between the two or
/// moves them.
pub(super) fn replaced(line: &Line, a: Point, b: Point, by: &Line) -> Option<Line> {
    let rest = run(line, b, a)?;
    let mut nodes = by.nodes.clone();
    if let (Some(last), Some(first)) = (nodes.last_mut(), rest.nodes.first()) {
        last.h_out = if first.h_out == first.p { last.p } else { first.h_out + (last.p - first.p) };
    }
    if let (Some(first), Some(last)) = (nodes.first_mut(), rest.nodes.last()) {
        first.h_in = if last.h_in == last.p { first.p } else { last.h_in + (first.p - last.p) };
    }
    let count = rest.nodes.len();
    nodes.extend_from_slice(rest.nodes.get(1..count.saturating_sub(1)).unwrap_or(&[]));
    Some(Line { nodes, closed: true })
}

/// `line` with the mouth of a dart shut by a straight edge, as if the cloth in it was there.
pub(super) fn filled(line: &Line, m: &Mouth) -> Option<Line> {
    replaced(line, m.first, m.second, &Line::polyline([m.first, m.second]))
}

/// Where the ray from `from` in the direction `along` first meets `line`.
pub(super) fn ray(line: &Line, from: Point, along: Vec2) -> Option<Point> {
    let ray = kurbo::Line::new(from, from + along.normalize() * FAR);
    let ends = line.iter_segments().flat_map(|c| hits(&c, ray)).map(|h| h.on_line).filter(|t| *t * FAR > 1e-6);
    ends.min_by(f64::total_cmp).map(|t| ray.p0.lerp(ray.p1, t))
}

impl Half {
    pub fn of(base: &Base) -> Result<(Self, Affine), MadeError> {
        let old = &base.piece.outline;
        let centre = base.seams.first().and_then(|i| seams(old).get(*i).copied()).ok_or(MadeError::Centre)?;
        if !old.closed || !straight(old, &centre) {
            return Err(MadeError::Centre);
        }
        let (low, high) = if centre.start.y > centre.end.y { (centre.start, centre.end) } else { (centre.end, centre.start) };
        let up = high - low;
        let mut by = Affine::rotate(-std::f64::consts::FRAC_PI_2 - up.atan2()) * Affine::translate(-low.to_vec2());
        if (by * old.to_path().bounding_box().center()).x < 0.0 {
            by = Affine::FLIP_X * by;
        }
        let mut outline = old.turned(by);
        if outline.signed_area() < 0.0 {
            outline = backwards(&outline);
        }
        let mut half = Self { outline, top: by * high, side: Point::ORIGIN };
        half.settle()?;
        Ok((half, by))
    }

    /// Begin the outline at the origin again and find the lower outer corner.
    fn settle(&mut self) -> Result<(), MadeError> {
        let first = index(&self.outline, Point::ORIGIN).ok_or(MadeError::Centre)?;
        self.outline.start_at(first);
        let outer = |i: &usize| self.outline.nodes.get(*i).map_or(f64::MIN, |n| n.p.x + n.p.y);
        let corners = (1..self.outline.nodes.len()).filter(|i| is_corner(&self.outline, *i));
        let at = corners.max_by(|a, b| outer(a).total_cmp(&outer(b))).ok_or(MadeError::Centre)?;
        self.side = self.outline.nodes.get(at).map(|n| n.p).ok_or(MadeError::Centre)?;
        Ok(())
    }

    pub fn darts(&self) -> Vec<Mouth> {
        let all = seams(&self.outline);
        let n = all.len().max(1);
        let one = |d: &crate::allowance::DartAt| {
            let (a, b) = (all.get(d.corner)?, all.get((d.corner + 1) % n)?);
            Some(Mouth { first: a.start, tip: d.tip, second: b.end })
        };
        darts(&self.outline).iter().filter_map(one).collect()
    }

    /// Does the point at `p` come after the one at `q` on the way round?
    pub fn after(&self, p: Point, q: Point) -> bool {
        index(&self.outline, p) > index(&self.outline, q)
    }

    /// How wide the piece is at height `y`.
    pub fn width(&self, y: f64) -> Result<f64, MadeError> {
        if y >= self.side.y.min(0.0) - NEAR {
            return Ok(self.side.x);
        }
        let level = kurbo::Line::new((-FAR, y), (FAR, y));
        let ends = self.outline.iter_segments().flat_map(|c| hits(&c, level)).map(|h| level.p0.lerp(level.p1, h.on_line).x);
        ends.max_by(f64::total_cmp).ok_or(MadeError::NoRoom)
    }

    /// The place straight below or above on the lower edge.
    pub fn lower(&self, x: f64) -> Result<Point, MadeError> {
        let edge = run(&self.outline, self.side, Point::ORIGIN).ok_or(MadeError::NoRoom)?;
        let line = kurbo::Line::new((x, -FAR), (x, FAR));
        let hit = edge.iter_segments().flat_map(|c| hits(&c, line)).map(|h| line.p0.lerp(line.p1, h.on_line));
        hit.max_by(|a, b| a.y.total_cmp(&b.y)).ok_or(MadeError::NoRoom)
    }

    /// The highest point between the centre and `end`: where the neck meets the shoulder.
    pub fn neck(&self, end: Point) -> Option<Point> {
        run(&self.outline, self.top, end)?.nodes.iter().map(|n| n.p).min_by(|a, b| a.y.total_cmp(&b.y))
    }
}

impl Bodice {
    pub fn of(base: &Base) -> Result<Self, MadeError> {
        let (half, by) = Half::of(base)?;
        let old = &base.piece.outline;
        let hole = base.seams.get(1).and_then(|i| seams(old).get(*i).copied()).ok_or(MadeError::NoSeam("Armhole"))?;
        // It goes on beyond a dart in it, and beyond a point that only divides it.
        let all = seams(old);
        let whole = base.seams.get(1).and_then(|i| over(old, *i)).map_or(vec![], |o| o.seams);
        let ends = whole.first().and_then(|i| all.get(*i)).zip(whole.last().and_then(|i| all.get(*i)));
        let (from, to) = ends.map_or((hole.from, hole.to), |(a, b)| (a.from, b.to));
        let n = old.nodes.len();
        let end =
            |from: usize, step: usize| (0..n).map(|k| (from + k * step) % n).find(|i| bends(old, *i)).and_then(|i| old.nodes.get(i)).map(|n| n.p);
        let (start, stop) = (end(from, n - 1), end(to, 1));
        let (a, b) = (by * start.ok_or(MadeError::NoSeam("Armhole"))?, by * stop.ok_or(MadeError::NoSeam("Armhole"))?);
        let (shoulder, under) = if half.after(a, b) { (b, a) } else { (a, b) };
        Ok(Self { half, shoulder, under })
    }

    /// End the piece `below` above its lower edge, at the waist.
    pub fn cropped(mut self, below: f64) -> Result<Self, MadeError> {
        if below < NEAR {
            return Ok(self);
        }
        let wide = self.half.width(-below)?;
        let level = Line::polyline([pt(0.0, -below), pt(wide, -below)]);
        let halves = split(&Piece { outline: self.half.outline.clone(), inner: vec![] }, &level, NEAR)?;
        let upper = halves.into_iter().map(|h| h.piece.outline).find(|l| index(l, self.half.top).is_some()).ok_or(MadeError::NoRoom)?;
        let down = Affine::translate((0.0, below));
        self.half.outline = upper.turned(down);
        (self.half.top, self.shoulder, self.under) = (down * self.half.top, down * self.shoulder, down * self.under);
        self.half.settle()?;
        Ok(self)
    }

    /// The bodice with its darts closed by turning everything beyond them, opened by `amount` at `start`
    /// towards `tip` instead. The centre stays.
    pub fn turned(&self, start: Point, tip: Point, amount: Amount) -> Result<(Self, Mouth), MadeError> {
        let piece = Piece { outline: self.half.outline.clone(), inner: vec![] };
        let cut = Cut::plan(&piece, start, tip, 0.01)?;
        // The centre is on the part with the origin, seen from a little inside.
        let held = if cut.contains(Side::A, pt(0.05, -0.05)) { Side::A } else { Side::B };
        let side = held.other();
        let made = cut.turn(side, cut.angle_for(amount, side)?);
        let start = cut.start();
        let moved = |p: Point| {
            let q = made.by * p;
            // Ends of legs that were evened out lie a little beside.
            let at = |p: Point| made.outline.nodes.iter().map(|n| n.p.distance(p)).fold(f64::INFINITY, f64::min);
            if at(p) < NEAR {
                p
            } else if at(q) < NEAR {
                q
            } else {
                p
            }
        };
        let (shoulder, under) = (moved(self.shoulder), moved(self.under));
        let mut out = Self { half: Half { outline: made.outline.clone(), top: moved(self.half.top), side: self.half.side }, shoulder, under };
        out.half.settle()?;
        let turned = made.by * start;
        let (first, second) = if out.half.after(turned, start) { (start, turned) } else { (turned, start) };
        Ok((out, Mouth { first, tip, second }))
    }

    /// The bust dart: the widest one, those from the lower edge only when there is no other.
    pub fn bust(&self) -> Result<Mouth, MadeError> {
        let all = self.half.darts();
        let open = |m: &Mouth| {
            let (a, b) = (m.first - m.tip, m.second - m.tip);
            a.cross(b).atan2(a.dot(b)).abs()
        };
        let widest = |low: bool| all.iter().filter(|m| self.half.after(m.first, self.half.side) == low).max_by(|a, b| open(a).total_cmp(&open(b)));
        widest(false).or_else(|| widest(true)).copied().ok_or(MadeError::NoDart)
    }

    /// The darts at the lower edge filled: what is taken away at the waist is worked out anew.
    pub fn without_low_darts(mut self) -> Result<Self, MadeError> {
        // The only dart there is stays: it is the bust dart.
        let bust = self.bust().ok().map(|m| m.tip);
        for m in self.half.darts() {
            if self.half.after(m.tip, self.half.side) && bust.is_none_or(|t| t.distance(m.tip) > NEAR) {
                self.half.outline = filled(&self.half.outline, &m).ok_or(MadeError::DartStays)?;
            }
        }
        self.half.settle()?;
        Ok(self)
    }

    /// The bust dart in the shoulder, `from_neck` of the shoulder's length away from the neck when it has to be
    /// brought there.
    pub fn bust_at_shoulder(self, share: f64) -> Result<(Self, Mouth), MadeError> {
        let m = self.bust()?;
        let neck = self.half.neck(self.shoulder).ok_or(MadeError::NoRoom)?;
        let on = |p: Point| !self.half.after(neck, p) && !self.half.after(p, self.shoulder);
        if on(m.first) && on(m.second) {
            return Ok((self, m));
        }
        let edge = run(&self.half.outline, neck, self.shoulder).ok_or(MadeError::NoRoom)?;
        let start = super::curve::along(&edge, share * length(&edge));
        self.turned(start, m.tip, Amount::Percent(100.0))
    }

    /// The place on the armhole `cm` up from the underarm.
    pub fn on_hole(&self, cm: f64) -> Result<Point, MadeError> {
        let edge = run(&self.half.outline, self.shoulder, self.under).ok_or(MadeError::NoRoom)?;
        let long = length(&edge);
        if cm > long - 1.0 { Err(MadeError::NoRoom) } else { Ok(super::curve::along(&edge, long - cm)) }
    }

    /// How far the armhole comes in towards the centre.
    pub fn breadth(&self) -> Result<f64, MadeError> {
        let edge = run(&self.half.outline, self.shoulder, self.under).ok_or(MadeError::NoRoom)?;
        Ok(edge.to_path().bounding_box().x0)
    }

    /// The side seam drawn anew: `taken` further in at the waist, `below` above the lower edge, and `out`
    /// further out at the lower edge.
    pub fn with_side(mut self, below: f64, taken: f64, out: f64) -> Result<Self, MadeError> {
        let (under, side) = (self.under, self.half.side);
        if self.half.darts().iter().any(|m| self.half.after(m.tip, under) && self.half.after(side, m.tip)) {
            return Err(MadeError::DartStays);
        }
        let waist = pt(self.half.width(-below)? - taken, if below < NEAR { side.y } else { -below });
        let new = if below < NEAR {
            self.half.side = waist;
            Line::polyline([under, waist])
        } else {
            self.half.side = side + Vec2::new(out, 0.0);
            super::panels::shaped(under, waist, self.half.side)
        };
        self.half.outline = replaced(&self.half.outline, under, side, &new).ok_or(MadeError::NoRoom)?;
        let first = index(&self.half.outline, Point::ORIGIN).ok_or(MadeError::Centre)?;
        self.half.outline.start_at(first);
        Ok(self)
    }
}
