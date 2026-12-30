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

/// A place well within a closed line: the middle of its box, or where that lies near the edge a better one level
/// with it, or else the best one in from the edge nearest to it.
pub fn within(outline: &Line) -> Point {
    const STEPS: u32 = 40;
    let path = outline.to_path();
    let b = path.bounding_box();
    let middle = b.center();
    let room = |p: Point| outline.nearest(p).map_or(0.0, |n| n.distance);
    if inside(&path, middle) {
        let level = (1..STEPS).map(|k| Point::new(b.x0 + b.width() * f64::from(k) / f64::from(STEPS), middle.y));
        let best = level.filter(|p| inside(&path, *p)).max_by(|p, q| room(*p).total_cmp(&room(*q)));
        return best.filter(|p| room(*p) > 2.0 * room(middle)).unwrap_or(middle);
    }
    let near = outline.nearest(middle).map_or(middle, |n| n.p);
    let on = (near - middle).normalize();
    let inwards = [8.0, 4.0, 2.0, 1.0, 0.5].map(|cm| near + on * cm).into_iter().filter(|p| p.is_finite() && inside(&path, *p));
    inwards.max_by(|p, q| room(*p).total_cmp(&room(*q))).unwrap_or(near)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Node;

    /// A facing that leans over at the top: the middle of its box lies outside, and as far in as the strip is wide
    /// would be its other edge.
    #[test]
    fn a_leaning_strip_is_marked_well_within() {
        let nodes = [(0.0, 60.0), (0.0, 0.0), (19.0, 0.0), (8.5, 25.0), (7.0, 60.0)].map(Node::corner).to_vec();
        let strip = Line { nodes, closed: true };
        let at = within(&strip);
        assert!(inside(&strip.to_path(), at) && strip.nearest(at).is_some_and(|n| n.distance > 2.0), "{at:?}");
    }
}
