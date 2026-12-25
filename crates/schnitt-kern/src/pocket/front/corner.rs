//! The corner between the waist and the side seam that an opening at the front takes off.

use kurbo::{Point, Vec2};

use super::super::darts::notched;
use super::super::{ON, PocketError};
use crate::cut::place;
use crate::measure::{directions, length, place_on, seam_line};
use crate::over::Seams;
use crate::shape::{Line, Node, Piece, backwards};
use crate::split::Dart;

/// A place this near to the mouth of a dart is at its corner (cm).
const AT_END: f64 = 0.01;

/// The two seams at a corner of a piece, and two places on them. A dart on the way counts as closed.
#[derive(Clone, Debug)]
pub struct Corner {
    /// Runs from the waist through the corner on to the side seam. Darts drawn at the waist as lines are
    /// cut out of it.
    pub(super) outline: Line,
    /// The darts that are drawn on the piece otherwise.
    pub(super) others: Vec<Dart>,
    seams: Seams,
    /// The parts of the waist from the corner back, and of the side from the corner on.
    waist: Vec<usize>,
    side: Vec<usize>,
    /// How far the two places are from the corner (cm).
    pub from_corner: [f64; 2],
}

impl Corner {
    /// The corner between the seams that `waist` and `side` lie on.
    pub fn find(piece: &Piece, waist: Point, side: Point) -> Result<Self, PocketError> {
        let first = Self::on(piece.outline.clone(), waist, side)?;
        let (outline, others) = notched(piece, &first.whole_waist());
        if outline == piece.outline {
            return Ok(Self { others, ..first });
        }
        Ok(Self { others, ..Self::on(outline, waist, side)? })
    }

    /// The corner of the piece nearest to `p`. Of its two seams the waist is the one more level, seen
    /// with the grain `down`.
    pub fn nearest(piece: &Piece, p: Point, down: Vec2) -> Result<(Self, Point), PocketError> {
        let at = Seams::of(&piece.outline);
        let n = at.all.len();
        let free = |i: &usize| !at.is_leg(*i) && !at.is_leg((i + 1) % n.max(1));
        let far = |i: &usize| at.all.get(*i).map_or(f64::INFINITY, |s| s.end.distance(p));
        let i = (0..n).filter(free).min_by(|a, b| far(a).total_cmp(&far(b))).filter(|_| n > 1).ok_or(PocketError::NoCorner)?;
        let (Some(a), Some(b)) = (at.all.get(i), at.all.get((i + 1) % n)) else { return Err(PocketError::NoCorner) };
        let level = |s: &crate::measure::Seam| (s.end - s.start).normalize().dot(down).abs();
        let (waist, side) = if level(a) <= level(b) { (a, b) } else { (b, a) };
        let middle = |s| place_on(&piece.outline, s, 0.5 * s.length);
        Ok((Self::find(piece, middle(waist), middle(side))?, a.end))
    }

    fn on(outline: Line, waist: Point, side: Point) -> Result<Self, PocketError> {
        if !outline.closed || outline.segments() < 3 {
            return Err(PocketError::NoOutline);
        }
        let turned = backwards(&outline);
        let ways = [outline, turned].map(|o| Self::along(o, waist, side));
        let far = |c: &Result<Self, PocketError>| c.as_ref().map_or(f64::INFINITY, |c| c.from_corner[0] + c.from_corner[1]);
        let [a, b] = ways;
        if far(&b) < far(&a) { b } else { a }
    }

    /// The corner that comes after `waist` along `outline`.
    fn along(outline: Line, waist: Point, side: Point) -> Result<Self, PocketError> {
        let seams = Seams::of(&outline);
        let n = seams.all.len();
        let seam = |p: Point| {
            let near = outline.nearest(p).ok_or(PocketError::NoOutline)?;
            let i = seams.all.iter().position(|s| crate::allowance::keep::holds(&outline, s, near.seg)).ok_or(PocketError::NoOutline)?;
            if !seams.is_leg(i) {
                return Ok((i, near.p));
            }
            // At the mouth of a dart the seam beside it is meant.
            let at_mouth = |(k, s): (usize, &crate::measure::Seam)| {
                (!seams.is_leg(k)).then(|| [s.start, s.end].into_iter().find(|q| q.distance(p) < AT_END).map(|q| (k, q))).flatten()
            };
            seams.all.iter().enumerate().find_map(at_mouth).ok_or(PocketError::OnDart)
        };
        let ((first, on_waist), (last, on_side)) = (seam(waist)?, seam(side)?);
        // The whole waist, over its darts.
        let run = |on: bool| {
            let mut out = vec![first];
            while let Some((_, next)) = out.last().and_then(|i| seams.beyond(*i, on)) {
                if out.contains(&next) || seams.is_leg(next) {
                    break;
                }
                out.push(next);
            }
            out
        };
        let (ahead, behind) = (run(true), run(false));
        let whole: Vec<usize> = ahead.iter().rev().chain(behind.iter().skip(1)).copied().collect();
        if whole.contains(&last) {
            return Err(PocketError::NoCorner);
        }
        let corner = *whole.first().ok_or(PocketError::NoCorner)?;
        let after = (1..n).map(|k| (corner + k) % n);
        let side: Vec<usize> = after.take_while(|i| !whole.contains(i)).filter(|i| !seams.is_leg(*i)).collect();
        let mut out = Self { outline, others: vec![], seams, waist: whole, side, from_corner: [0.0; 2] };
        let to = |parts: &[usize], i: usize, p: Point, back: bool| {
            let before: f64 = parts.iter().take_while(|k| **k != i).filter_map(|k| out.seams.all.get(*k)).map(|s| s.length).sum();
            let s = out.seams.all.get(i)?;
            let line = seam_line(&out.outline, s);
            let near = line.nearest(p)?;
            let into: f64 = (0..near.seg).map(|k| crate::measure::segment_length(&line, k)).sum::<f64>() + line.into_segment(&near);
            Some(before + if back { s.length - into } else { into })
        };
        let a = to(&out.waist, first, on_waist, true).ok_or(PocketError::NoCorner)?;
        let b = to(&out.side, last, on_side, false).ok_or(PocketError::NoCorner)?;
        out.from_corner = [a, b];
        Ok(out)
    }

    /// The waist from end to end, with the darts that are cut into it.
    fn whole_waist(&self) -> Line {
        let ends = self.waist.last().zip(self.waist.first()).and_then(|(a, b)| Some((self.seams.all.get(*a)?.from, self.seams.all.get(*b)?.to)));
        let Some((from, to)) = ends else { return Line::default() };
        let n = self.outline.nodes.len().max(1);
        let count = (to + n - from) % n;
        Line { nodes: (0..=count).filter_map(|k| self.outline.nodes.get((from + k) % n).copied()).collect(), closed: false }
    }

    /// Where waist and side seam meet.
    pub fn point(&self) -> Point {
        self.waist.first().and_then(|i| self.seams.all.get(*i)).map(|s| s.end).unwrap_or_default()
    }

    /// How long the waist is without its darts.
    pub(super) fn waist_length(&self) -> f64 {
        self.waist.iter().filter_map(|i| self.seams.all.get(*i)).map(|s| s.length).sum()
    }

    /// The place on the waist that is `cm` from the corner; none beyond its other end.
    pub fn on_waist(&self, cm: f64) -> Option<Point> {
        let mut left = cm;
        for s in self.waist.iter().filter_map(|i| self.seams.all.get(*i)) {
            if left <= s.length {
                return Some(place_on(&self.outline, s, s.length - left));
            }
            left -= s.length;
        }
        None
    }

    /// The place on the side seam that is `cm` from the corner.
    pub fn on_side(&self, cm: f64) -> Option<Point> {
        let mut left = cm;
        for s in self.side.iter().filter_map(|i| self.seams.all.get(*i)) {
            if left <= s.length {
                return Some(place_on(&self.outline, s, left));
            }
            left -= s.length;
        }
        None
    }

    /// The other end of the waist, and the place `cm` from there along the next seam: the centre front.
    pub(super) fn on_centre(&self, cm: f64) -> Option<(Point, Point)> {
        let last = *self.waist.last()?;
        let n = self.seams.all.len();
        let centre = (last + n - 1) % n;
        let s = self.seams.all.get(centre).filter(|s| !self.seams.is_leg(centre) && s.length > cm)?;
        Some((s.end, place_on(&self.outline, s, s.length - cm)))
    }

    /// The outline with points at `places`.
    pub(super) fn with(&self, places: &[Point]) -> Option<Line> {
        let mut line = self.outline.clone();
        for p in places {
            place(&mut line, *p, ON)?;
        }
        Some(line)
    }

    /// The way into the piece, square to its edge at `p`.
    pub(super) fn into(&self, line: &Line, p: Point) -> Option<Vec2> {
        let i = position(line, p)?;
        let (a, b) = directions(line, i);
        let along = (a? + b?).normalize();
        let square = Vec2::new(-along.y, along.x);
        // An outline that turns from x to y has its piece on that side.
        Some(if line.signed_area() > 0.0 { square } else { -square })
    }
}

/// The point of `line` at `p`.
pub(super) fn position(line: &Line, p: Point) -> Option<usize> {
    let near = |i: &usize| line.nodes.get(*i).map_or(f64::INFINITY, |n| n.p.distance(p));
    (0..line.nodes.len()).min_by(|a, b| near(a).total_cmp(&near(b))).filter(|i| near(i) < ON)
}

/// The edge of `line` from its point at `from` on to that at `to`.
pub(super) fn edge(line: &Line, from: Point, to: Point) -> Option<Line> {
    let (i, k, n) = (position(line, from)?, position(line, to)?, line.nodes.len());
    let mut nodes: Vec<Node> = (0..=(k + n - i) % n).filter_map(|j| line.nodes.get((i + j) % n).copied()).collect();
    if let Some(first) = nodes.first_mut() {
        *first = first.without_in();
    }
    if let Some(last) = nodes.last_mut() {
        *last = last.without_out();
    }
    let out = Line { nodes, closed: false };
    debug_assert!(length(&out).is_finite());
    Some(out)
}
