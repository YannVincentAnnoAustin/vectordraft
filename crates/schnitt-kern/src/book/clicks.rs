//! What the functions read from the values and the clicks.

use kurbo::{Point, Shape};

use super::{Ask, Given, Taken, Work};
use crate::measure::{Seam, seams};
use crate::shape::{Line, inside};

impl Work<'_> {
    /// The value `key`; 0 for one the kind doesn't have.
    pub fn get(&self, key: &str) -> f64 {
        self.kind.field(key).map_or(0.0, |f| self.values.get(f))
    }

    pub fn on(&self, key: &str) -> bool {
        self.get(key) > 0.5
    }

    pub fn count(&self, key: &str) -> usize {
        self.get(key).round().max(0.0) as usize
    }

    /// The first thing that still has to be clicked.
    pub fn missing(&self) -> Option<&Ask> {
        self.kind.asks.iter().enumerate().find(|(i, a)| self.all(*i).len() < a.least).map(|(_, a)| a)
    }

    /// Everything clicked for the ask `i`.
    pub fn all(&self, i: usize) -> &[Taken] {
        self.input.taken.get(i).map_or(&[], Vec::as_slice)
    }

    /// What was clicked for the ask `i`, with its piece.
    pub fn taken(&self, i: usize) -> Option<(&Taken, &Given)> {
        self.all(i).first().and_then(|t| Some((t, self.input.pieces.get(t.piece)?)))
    }

    /// The seam clicked for the ask `i`, with its piece.
    pub fn seam(&self, i: usize) -> Option<(&Taken, &Given, Seam)> {
        let (t, given) = self.taken(i)?;
        Some((t, given, seam_of(t, given)?))
    }

    /// The lengths of all seams clicked for the ask `i`.
    pub fn lengths(&self, i: usize) -> Vec<f64> {
        let one = |t: &Taken| self.input.pieces.get(t.piece).and_then(|g| seam_of(t, g)).map(|s| s.length);
        self.all(i).iter().filter_map(one).collect()
    }
}

pub fn seam_of(t: &Taken, given: &Given) -> Option<Seam> {
    seams(&given.piece.outline).get(t.seam).copied()
}

/// A place well within a closed line: the middle of its box, or else one in from the edge nearest to it.
pub fn within(outline: &Line) -> Point {
    let path = outline.to_path();
    let middle = path.bounding_box().center();
    if inside(&path, middle) {
        return middle;
    }
    let near = outline.nearest(middle).map_or(middle, |n| n.p);
    let on = (near - middle).normalize();
    [8.0, 4.0, 2.0, 1.0, 0.5].into_iter().map(|cm| near + on * cm).find(|p| p.is_finite() && inside(&path, *p)).unwrap_or(near)
}
