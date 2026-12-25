//! The free edges of the bags behind an opening at the front.

use kurbo::{Point, Vec2};

use super::super::{Field, PocketError, Settings, joined};
use super::corner::{Corner, edge};
use crate::cut::divide_at;
use crate::shape::{Line, Node, backwards, crosses_itself};
use crate::split::crossings;

/// The bag is at least so much deeper than its lower end at the side seam (cm).
const LEAST: f64 = 2.0;
/// How far the handles of a quarter circle reach, for a radius of 1.
const QUARTER: f64 = 0.55;

/// Both bags as they lie on the piece, with the darts open.
pub(super) struct Bags {
    pub small: Line,
    pub large: Line,
    /// The free edge of the small one: what is seen of it on the piece.
    pub free: Line,
}

/// The way across the piece towards the side, and down.
struct Frame {
    across: Vec2,
    down: Vec2,
}

impl Frame {
    /// The lower edge, from `from` in the direction it has there to the bag's lowest place at `m`, and up
    /// to the side seam at `s`.
    fn below(&self, m: Point, s: Point, before: f64) -> Result<[Node; 2], PocketError> {
        let (x, y) = ((s - m).dot(self.across), (m - s).dot(self.down));
        if y < LEAST || x < 1.0 {
            return Err(PocketError::Shallow);
        }
        let lowest = Node { smooth: true, ..Node::new(m, m - before * self.across, m + 0.5 * x * self.across) };
        // It leaves the side seam slanting down.
        let reach = (0.4 * s.distance(m)).min(y);
        let end = s + reach * (self.down - self.across).normalize();
        Ok([lowest, Node::new(s, end, s)])
    }
}

/// The bags for an `opening` from `a` at the waist to `b` at the side seam.
pub(super) fn bags(c: &Corner, set: &Settings, opening: &Line, down: Vec2) -> Result<Bags, PocketError> {
    let long = PocketError::SeamTooShort;
    let [a, b] = [opening.nodes.first(), opening.nodes.last()].map(|n| n.map(|n| n.p).unwrap_or_default());
    let (waist, side) = (set.get(Field::Waist), set.get(Field::Side));
    let s = c.on_side(side + set.get(Field::Below)).ok_or(long)?;
    let level = Vec2::new(-down.y, down.x);
    let frame = Frame { across: if (s - a).dot(level) < 0.0 { -level } else { level }, down };
    let at = |o: Point, x: f64, y: f64| o + x * frame.across + y * down;
    let depth = set.get(Field::Depth);
    let to_centre = set.get(Field::Centre);

    // Each free edge from its upper end round to the side seam.
    let (start, large, inner) = if to_centre > 0.0 {
        let (end, f) = c.on_centre(to_centre).ok_or(PocketError::SeamTooShort)?;
        let from_centre = set.get(Field::FromCentre);
        let w =
            c.on_waist(c.waist_length() - from_centre).filter(|_| c.waist_length() - from_centre > waist + 1.0).ok_or(PocketError::SeamTooShort)?;
        // Lowest halfway, counted from the waist there.
        let half = 0.5 * (s - f).dot(frame.across);
        let top = end.midpoint(c.point());
        let m = f + half * frame.across;
        let m = m + (depth - (m - top).dot(down)) * down;
        if (m - f).dot(down) < LEAST {
            return Err(PocketError::Shallow);
        }
        let [low, last] = frame.below(m, s, 0.55 * half)?;
        let free = Line { nodes: vec![Node::new(f, f, f + 0.45 * half * frame.across), low, last], closed: false };
        // The small one ends beside the centre front, along it.
        let ray = Line::polyline([w, w + 200.0 * (f - end).normalize()]);
        let p = crossings(&ray, &free).into_iter().min_by(|p, q| p.distance(w).total_cmp(&q.distance(w))).ok_or(PocketError::Bag)?;
        let mut rest = divide_at(&free, &[p]).pop().ok_or(PocketError::Bag)?;
        rest.nodes.insert(0, Node::corner(w));
        (f, free, (w, rest))
    } else {
        let w = c.on_waist(waist + set.get(Field::Past)).ok_or(PocketError::SeamTooShort)?;
        let wide = (s - w).dot(frame.across);
        let r = (0.25 * depth).min(wide / 3.0);
        if wide < LEAST || (s - w).dot(down) + LEAST > depth {
            return Err(PocketError::Shallow);
        }
        let [low, last] = frame.below(at(w, r, depth), s, QUARTER * r)?;
        let turn = Node { smooth: true, ..Node::new(at(w, 0.0, depth - r), at(w, 0.0, depth - r), at(w, 0.0, depth - (1.0 - QUARTER) * r)) };
        let free = Line { nodes: vec![Node::corner(w), turn, low, last], closed: false };
        (w, free.clone(), (w, free))
    };
    let (w, free) = inner;
    let line = c.with(&[a, b, s, w, start]).ok_or(PocketError::Bag)?;
    let part = |from: Point, to: Point| edge(&line, from, to).ok_or(PocketError::Bag);
    let mut small = vec![opening.clone()];
    if b.distance(s) > 1e-6 {
        small.push(part(b, s)?);
    }
    small.extend([backwards(&free), part(w, a)?]);
    let small = joined(&small);
    let large = joined(&[part(start, s)?, backwards(&large)]);
    if crosses_itself(&small) || crosses_itself(&large) {
        let darts = !crate::allowance::darts(&large).is_empty();
        return Err(if darts { PocketError::DartInBag } else { PocketError::Bag });
    }
    Ok(Bags { small, large, free })
}
