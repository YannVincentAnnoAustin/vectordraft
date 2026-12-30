//! An outline seen from one of its seams: the seam begins at the end that matters (the waist, the hem),
//! whichever way round the outline was drawn, and what is put in its place remembers its allowances.

use kurbo::{Affine, ParamCurve, Point, Vec2};

use super::draw::{MOVE, Res};
use crate::allowance::edge::beside;
use crate::book::{Change, Given, Taken};
use crate::made::curve::{along, chain, part};
use crate::measure::{Seam, directions, length, seam_line, seams, segment_length};
use crate::meet::hits;
use crate::shape::{Line, SAME, backwards};
use crate::split::crossings;

/// How far a seam that has to be straight may be off its chord (cm).
const OFF: f64 = 0.05;
const FAR: f64 = 1000.0;

/// Which end of the clicked seam it is measured from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// The one farther up the page (y points down).
    Upper,
    Lower,
    /// The one nearer to the click.
    Clicked,
}

/// A line, and for each of its segments the segment of the old outline it takes the place of.
pub type Bit = (Line, Vec<Option<usize>>);

/// All segments of `line` take the place of `from`.
pub fn bit(line: Line, from: Option<usize>) -> Bit {
    let n = line.segments();
    (line, vec![from; n])
}

/// `bit` from its end to its start.
pub fn reversed((line, mut from): Bit) -> Bit {
    from.reverse();
    (backwards(&line), from)
}

/// Bits that follow each other as one.
pub fn way(bits: Vec<Bit>) -> Bit {
    let bits: Vec<Bit> = bits.into_iter().filter(|(l, _)| length(l) > 10.0 * SAME).collect();
    let lines: Vec<Line> = bits.iter().map(|(l, _)| l.clone()).collect();
    (chain(&lines), bits.into_iter().flat_map(|(_, f)| f).collect())
}

/// Bits that follow each other all around a piece. Each begins a seam of its own.
pub fn around(bits: Vec<Bit>) -> Bit {
    let bits: Vec<Bit> = bits.into_iter().filter(|(l, _)| length(l) > 10.0 * SAME).collect();
    let lines: Vec<Line> = bits.iter().map(|(l, _)| l.clone()).collect();
    (crate::made::curve::closed(&lines), bits.into_iter().flat_map(|(_, f)| f).collect())
}

/// Where `cm` along an open line is, and the way the line runs there.
pub fn walk(line: &Line, cm: f64) -> (Point, Vec2) {
    let p = along(line, cm);
    let long = length(line);
    let (a, b) = (along(line, (cm - 0.01).max(0.0)), along(line, (cm + 0.01).min(long)));
    let v = b - a;
    (p, if v.hypot() > SAME { v.normalize() } else { Vec2::new(1.0, 0.0) })
}

/// `v` mirrored at a line that runs along `t` (1 long).
pub fn mirrored(v: Vec2, t: Vec2) -> Vec2 {
    2.0 * v.dot(t) * t - v
}

/// The outline of a piece from the end of a seam on.
#[derive(Clone, Debug)]
pub struct Edge {
    pub line: Line,
    pub from: Vec<Option<usize>>,
    turned: bool,
    /// The seam as an open line, from the end that matters.
    pub seam: Line,
    pub length: f64,
    pub a: Point,
    pub b: Point,
    sign: f64,
}

/// The layers a straight edge was given, folded to and fro on the piece.
pub struct Layers {
    /// The folds; the first one is where the edge was.
    pub folds: Vec<Line>,
    /// How each layer goes from where it lies when folded to where it is cut.
    pub cut: Vec<Affine>,
}

impl Edge {
    pub fn of(outline: &Line, seam: &Seam, from_start: bool) -> Res<Self> {
        let n = outline.nodes.len();
        if !outline.closed || n < 3 || seams(outline).len() < 2 {
            return Err(super::draw::NO_SEAM.into());
        }
        let area = outline.signed_area();
        let (line, from, s) = if from_start {
            (outline.clone(), (0..n).map(Some).collect::<Vec<_>>(), *seam)
        } else {
            let s = Seam { from: (n - 1 - seam.to % n) % n, to: (n - 1 - seam.from % n) % n, start: seam.end, end: seam.start, length: seam.length };
            (backwards(outline), (0..n).map(|k| Some((2 * n - 2 - k) % n)).collect(), s)
        };
        let own = seam_line(&line, &s);
        let sign = if (area > 0.0) == from_start { 1.0 } else { -1.0 };
        Ok(Self { line, from, turned: !from_start, seam: own, length: s.length, a: s.start, b: s.end, sign })
    }

    /// The same with the first `long` of its seam straight, to a first end that lies `cm` farther out along the
    /// neighbouring edge; less than 0 is farther in.
    pub fn flared(&self, long: f64, cm: f64) -> Res<Self> {
        let mut e = self.clone();
        let stop = e.at(long).0;
        let a = e.a - e.neighbour() * cm;
        let rest = e.stretch(long, e.length)?;
        let k = e.point(stop)?;
        // The outline begins at the seam's first end, so that nothing has to go round.
        let (i, n) = (e.index(e.a).ok_or(MOVE)?, e.line.nodes.len());
        let steps = (k + n - i) % n;
        let turn = |j: usize| (i + j) % n;
        let mut nodes: Vec<_> = (0..n).filter(|j| *j == 0 || *j >= steps).filter_map(|j| e.line.nodes.get(turn(j)).copied()).collect();
        let own = e.from.get(i).copied().flatten();
        e.from = std::iter::once(own).chain((steps..n).map(|j| e.from.get(turn(j)).copied().flatten())).collect();
        if let Some(first) = nodes.first_mut() {
            *first = crate::split::moved(*first, a).without_out();
        }
        if let Some(second) = nodes.get_mut(1) {
            *second = second.without_in();
        }
        let low = Line::polyline([a, stop]);
        (e.a, e.seam) = (a, chain(&[low, rest]));
        e.length = length(&e.seam);
        e.line = Line { nodes, closed: true };
        Ok(e)
    }

    /// The seam that was clicked, from the end `end`; from the other one with `other`.
    pub fn clicked((t, given): (&Taken, &Given), end: End, other: bool) -> Res<Self> {
        let s = super::super::clicks::seam_of(t, given).ok_or(super::draw::NO_SEAM)?;
        let first = match end {
            End::Upper => s.start.y <= s.end.y,
            End::Lower => s.start.y > s.end.y,
            End::Clicked => t.at.distance(s.start) <= t.at.distance(s.end) + 1e-6,
        };
        Self::of(&given.piece.outline, &s, first != other)
    }

    /// Away from the piece, for a line along the outline that runs `v`.
    pub fn out(&self, v: Vec2) -> Vec2 {
        let v = v.normalize();
        self.sign * Vec2::new(v.y, -v.x)
    }

    /// From the seam's first end to its last one, 1 long.
    pub fn chord(&self) -> Vec2 {
        (self.b - self.a).normalize()
    }

    pub fn at(&self, cm: f64) -> (Point, Vec2) {
        walk(&self.seam, cm)
    }

    /// The seam between two places on it.
    pub fn stretch(&self, from: f64, to: f64) -> Res<Line> {
        if from < -1e-6 || to > self.length + 1e-6 || to - from < 0.01 { Err(MOVE.into()) } else { Ok(part(&self.seam, from, to)) }
    }

    /// `line`, which runs along the seam, `cm` farther out; less than 0 is inside.
    pub fn beside(&self, line: &Line, cm: f64) -> Res<Line> {
        if cm.abs() < SAME {
            return Ok(line.clone());
        }
        let back = (cm > 0.0) != (self.sign > 0.0);
        let line = if back { backwards(line) } else { line.clone() };
        let curves: Vec<_> = line.iter_segments().collect();
        let made = beside(&curves, cm.abs()).ok_or("The seam bends too much for this width")?;
        let each: Vec<Line> = made
            .iter()
            .map(|c| Line { nodes: vec![crate::shape::Node::new(c.p0, c.p0, c.p1), crate::shape::Node::new(c.p3, c.p2, c.p3)], closed: false })
            .collect();
        let made = chain(&each);
        Ok(if back { backwards(&made) } else { made })
    }

    /// Is `line` straight, as far as cloth can tell?
    pub fn is_straight(line: &Line) -> bool {
        let (Some(a), Some(b)) = (line.nodes.first(), line.nodes.last()) else { return false };
        let v = b.p - a.p;
        line.iter_segments().flat_map(|c| (1..8).map(move |k| c.eval(f64::from(k) / 8.0))).all(|p| (v.cross(p - a.p) / v.hypot()).abs() < OFF)
    }

    /// The seam is straight, or else the sentence that says it has to be.
    pub fn straight(&self) -> Res<()> {
        if Self::is_straight(&self.seam) { Ok(()) } else { Err("This seam must be straight here".into()) }
    }

    /// The centre front is straight, so that a placket can be folded along it.
    pub fn foldable(&self) -> Res<()> {
        self.straight().map_err(|_| {
            "The centre front of this piece bends, and cloth is only folded along a straight edge: take the attached front band, or a front with a straight centre such as a shirt's"
                .into()
        })
    }

    pub fn index(&self, p: Point) -> Option<usize> {
        self.line.nodes.iter().position(|n| n.p.distance(p) < 10.0 * SAME)
    }

    /// Put a point on the outline at `p` and say which one it is.
    pub fn point(&mut self, p: Point) -> Res<usize> {
        let at = self.line.nearest(p).filter(|n| n.distance < 1e-3).ok_or(MOVE)?;
        let before = self.line.nodes.len();
        let i = self.line.insert(at.seg, at.t).ok_or(MOVE)?;
        if self.line.nodes.len() > before {
            let own = self.from.get(at.seg).copied().flatten();
            self.from.insert(at.seg + 1, own);
        }
        Ok(i)
    }

    /// The outline from the point at `p` on to the one at `q`.
    pub fn run(&self, p: Point, q: Point) -> Res<Bit> {
        let (i, k, n) = (self.index(p).ok_or(MOVE)?, self.index(q).ok_or(MOVE)?, self.line.nodes.len());
        let steps = (k + n - i) % n;
        let mut nodes: Vec<_> = (0..=steps).filter_map(|j| self.line.nodes.get((i + j) % n).copied()).collect();
        if let Some(n) = nodes.first_mut() {
            *n = n.without_in();
        }
        if let Some(n) = nodes.last_mut() {
            *n = n.without_out();
        }
        Ok((Line { nodes, closed: false }, (0..steps).map(|j| self.from.get((i + j) % n).copied().flatten()).collect()))
    }

    /// Put `new` in the place of the outline from its first point on to its last one.
    pub fn replace(&mut self, (new, from): Bit) -> Res<()> {
        let (Some(a), Some(b)) = (new.nodes.first().copied(), new.nodes.last().copied()) else { return Err(MOVE.into()) };
        let (i, k, n) = (self.index(a.p).ok_or(MOVE)?, self.index(b.p).ok_or(MOVE)?, self.line.nodes.len());
        let steps = (i + n - k) % n;
        let mut nodes: Vec<_> = (0..=steps).filter_map(|j| self.line.nodes.get((k + j) % n).copied()).collect();
        let mut kept: Vec<_> = (0..steps).map(|j| self.from.get((k + j) % n).copied().flatten()).collect();
        if let Some(first) = nodes.first_mut() {
            (first.h_in, first.smooth) = (if b.h_in == b.p { first.p } else { b.h_in }, false);
        }
        if let Some(last) = nodes.last_mut() {
            (last.h_out, last.smooth) = (if a.h_out == a.p { last.p } else { a.h_out }, false);
        }
        let count = new.nodes.len();
        nodes.extend(new.nodes.get(1..count.saturating_sub(1)).unwrap_or(&[]).iter().copied());
        kept.extend(from);
        (self.line, self.from) = (Line { nodes, closed: true }, kept);
        Ok(())
    }

    /// The segment of the old outline that ends where the seam begins, the seam's own first one, and the one
    /// that begins where it ends.
    pub fn sides(&self) -> [Option<usize>; 3] {
        let n = self.line.nodes.len().max(1);
        let of = |i: Option<usize>| i.and_then(|i| self.from.get(i % n).copied().flatten());
        let (a, b) = (self.index(self.a), self.index(self.b));
        [of(a.map(|i| i + n - 1)), of(a), of(b)]
    }

    /// What becomes of the piece number `piece`.
    pub fn change(&self, piece: usize) -> Change {
        let n = self.line.nodes.len().max(1);
        let (outline, segments) = if self.turned {
            (backwards(&self.line), (0..n).map(|k| self.from.get((2 * n - 2 - k) % n).copied().flatten()).collect())
        } else {
            (self.line.clone(), self.from.clone())
        };
        Change { piece, outline: Some(outline), segments, ..Change::default() }
    }

    /// The way the outline goes on from the seam's first end, away from the seam.
    pub fn neighbour(&self) -> Vec2 {
        let v = self.index(self.a).and_then(|i| directions(&self.line, i).0);
        v.map_or(-self.out(self.chord()), |v| -v)
    }

    /// The seam between two places `cm` farther out. Where it begins at the seam's first end it reaches the
    /// neighbouring edge mirrored at the seam: folded back, it lies on that edge.
    pub fn outset(&self, from: f64, to: f64, cm: f64) -> Res<Line> {
        let mut line = self.beside(&self.stretch(from, to)?, cm)?;
        if from < SAME {
            let (a, t) = self.at(0.0);
            let (away, out) = (mirrored(self.neighbour(), t), self.out(t));
            if away.dot(out) > 0.35
                && let Some(first) = line.nodes.first_mut()
            {
                *first = crate::split::moved(*first, a + away * (cm / away.dot(out)));
            }
        }
        Ok(line)
    }

    /// The outline from the seam's first end (or the last one) away from the seam, until it is `deep` inside,
    /// square to the straight line along `t` through that end.
    pub fn beyond(&self, at_end: bool, t: Vec2, deep: f64) -> Res<Bit> {
        let (i, n) = (self.index(if at_end { self.b } else { self.a }).ok_or(MOVE)?, self.line.nodes.len());
        let p = if at_end { self.b } else { self.a };
        let level = p - self.out(self.chord()) * deep;
        let line = kurbo::Line::new(level - t * FAR, level + t * FAR);
        let mut bits = vec![];
        for k in 0..n - 1 {
            let seg = if at_end { (i + k) % n } else { (i + n - 1 - k) % n };
            let c = self.line.segment(seg).ok_or(MOVE)?;
            let c = if at_end { c } else { kurbo::CubicBez::new(c.p3, c.p2, c.p1, c.p0) };
            let own = self.from.get(seg).copied().flatten();
            let whole = Line { nodes: vec![crate::shape::Node::new(c.p0, c.p0, c.p1), crate::shape::Node::new(c.p3, c.p2, c.p3)], closed: false };
            let hit = hits(&c, line).into_iter().map(|h| h.on_curve).filter(|t| *t > 1e-9).min_by(f64::total_cmp);
            let Some(hit) = hit else {
                bits.push(bit(whole, own));
                continue;
            };
            let mut cut = whole.clone();
            // A straight segment counts its places evenly, a curve doesn't.
            let place = whole.nearest(c.eval(hit)).ok_or(MOVE)?;
            let put = cut.insert(0, place.t).unwrap_or(1);
            cut.nodes.truncate(put + 1);
            if let Some(last) = cut.nodes.last_mut() {
                *last = last.without_out();
            }
            bits.push(bit(cut, own));
            return Ok(way(bits));
        }
        Err("The piece is not wide enough for this".into())
    }

    /// The seam between two places `cm` farther in, from edge to edge of the piece where it begins at the
    /// seam's first end or ends at its last one.
    pub fn inset(&self, from: f64, to: f64, cm: f64) -> Res<Line> {
        let line = self.beside(&self.stretch(from, to)?, -cm)?;
        let line = if from < SAME { self.to_edge(&line, cm)? } else { line };
        Ok(if to > self.length - SAME { backwards(&self.to_edge(&backwards(&line), cm)?) } else { line })
    }

    /// `line` run on or cut off so that it begins on the outline.
    fn to_edge(&self, line: &Line, cm: f64) -> Res<Line> {
        let (p, t) = walk(line, 0.0);
        let ext = 4.0 * cm + 1.0;
        let long = chain(&[Line::polyline([p - t * ext, p]), line.clone()]);
        let near = crossings(&long, &self.line).into_iter().min_by(|a, b| a.distance(p).total_cmp(&b.distance(p))).ok_or(MOVE)?;
        let on = long.nearest(near).ok_or(MOVE)?;
        let before: f64 = (0..on.seg).map(|i| segment_length(&long, i)).sum();
        let mut line = part(&long, before + long.into_segment(&on), length(&long));
        // A straight beginning is one segment again.
        let flat = |i: usize| line.segment(i).is_some_and(|c| c.p1 == c.p0 && c.p2 == c.p3);
        if line.nodes.len() > 2 && flat(0) && flat(1) && walk(&line, 0.0).1.cross(t).abs() < 1e-9 {
            line.nodes.remove(1);
        }
        Ok(line)
    }

    /// Give the seam, which is straight, layers of these widths that are folded to and fro on the piece: the
    /// first one under it from the edge inwards, the next one back out, and so on. Their ends are cut as the
    /// edges they lie on.
    pub fn layers(&mut self, widths: &[f64]) -> Res<Layers> {
        self.straight()?;
        let (t, out) = (self.chord(), self.out(self.chord()));
        // From where to where each layer lies, how far inside.
        let mut lies = vec![];
        let mut p = 0.0;
        for (k, w) in widths.iter().enumerate() {
            let q = if k % 2 == 0 { p + w } else { p - w };
            if q < -1e-6 {
                return Err("The layers reach over the edge. Make them narrower".into());
            }
            lies.push((p, q.max(0.0)));
            p = q.max(0.0);
        }
        let most = lies.iter().map(|(p, q)| p.max(*q)).fold(0.0, f64::max);
        let ends = [self.beyond(false, t, most)?, self.beyond(true, t, most)?];
        let mut paths = [vec![], vec![]];
        let mut cut = vec![];
        let mut reach = 0.0;
        for (p, q) in &lies {
            let by = if q > p {
                let c = self.a + out * (0.5 * (reach - p));
                Affine::reflect(c, t)
            } else {
                Affine::translate(out * (reach + p))
            };
            cut.push(by);
            for ((line, from), path) in ends.iter().zip(&mut paths) {
                let level = |deep: f64| depth_at(line, self.a, out, t, deep).ok_or("The edge turns back here. Make it narrower");
                let (x, y) = (level(p.min(*q))?, level(p.max(*q))?);
                let own = part(line, x, y);
                let own = if q > p { own } else { backwards(&own) };
                path.push(bit(own.turned(by), from.first().copied().flatten()));
            }
            reach += (q - p).abs();
        }
        let [top, bottom] = paths;
        let end = |bits: &[Bit], k: usize| bits.get(k).and_then(|(l, _)| l.nodes.first()).map(|n| n.p);
        let folds = (0..lies.len()).filter_map(|k| Some(Line::polyline([end(&top, k)?, end(&bottom, k)?]))).collect();
        let last = |bits: &[Bit]| bits.last().and_then(|(l, _)| l.nodes.last()).map(|n| n.p);
        let (x, y) = (last(&top).ok_or(MOVE)?, last(&bottom).ok_or(MOVE)?);
        let own = self.sides()[1];
        let mut all = top;
        all.push(bit(Line::polyline([x, y]), own));
        all.push(reversed(way(bottom)));
        self.replace(way(all))?;
        Ok(Layers { folds, cut })
    }
}

/// How far along `line` it is `deep` inside the straight line through `a` along `t`.
fn depth_at(line: &Line, a: Point, out: Vec2, t: Vec2, deep: f64) -> Option<f64> {
    if deep < 1e-9 {
        return Some(0.0);
    }
    let long = length(line);
    let end = line.nodes.last()?.p;
    if ((a - end).dot(out) - deep).abs() < 1e-7 {
        return Some(long);
    }
    let level = kurbo::Line::new(a - out * deep - t * FAR, a - out * deep + t * FAR);
    let mut before = 0.0;
    for (i, c) in line.iter_segments().enumerate() {
        if let Some(h) = hits(&c, level).into_iter().min_by(|a, b| a.on_curve.total_cmp(&b.on_curve)) {
            let p = level.p0.lerp(level.p1, h.on_line);
            return Some(before + line.into_segment(&crate::shape::Place { seg: i, t: h.on_curve, p, distance: 0.0 }));
        }
        before += segment_length(line, i);
    }
    None
}
