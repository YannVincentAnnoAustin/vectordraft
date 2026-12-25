//! Pockets whose opening is drawn on the piece: with two welts, with one broad welt, with a flap.

use kurbo::{Point, Vec2};

use super::{Field, Made, Measures, Part, PocketError, Settings, Tick, What, upright, welt_pocket};
use crate::seam;
use crate::shape::Line;

/// The bag is at least this deep below the lower end of a slanted opening (cm).
const LEAST: f64 = 3.0;
/// How round the lower corners of a bag are (cm).
const ROUND: f64 = 3.0;
/// Ends that run with the grain need an opening that turns away from it by so much (the cosine).
const STEEP: f64 = 0.82;

/// Two narrow welts, as [`welt_pocket`] draws them.
pub(super) fn welt(start: Point, along: Vec2, set: &Settings, down: Vec2) -> Result<Made, PocketError> {
    let m = Measures {
        length: set.get(Field::Length),
        welt: set.get(Field::Welt),
        depth: set.get(Field::Depth),
        beyond: set.get(Field::Beyond),
        strip: set.get(Field::Strip),
    };
    let flip = set.has(Tick::Flip);
    let p = welt_pocket(start, along, flip, &m)?;
    let mut made = Made::default();
    let mut lines = vec![p.welts];
    lines.extend(p.opening);
    made.drawn.push((What::Welts, lines));
    if set.has(Tick::Bag) {
        made.parts.push(Part::new(What::Bag, upright(&p.bag, along), Vec2::new(0.0, 1.0)));
        made.drawn.push((What::Bag, vec![p.bag]));
    }
    if set.has(Tick::Strips) {
        made.parts.push(Part::new(What::Strip, p.strip, Vec2::new(1.0, 0.0)));
    }
    if set.has(Tick::Flap) {
        // It hangs from the upper welt, over the other one and the opening.
        let (a, side) = (along.normalize(), if flip { -1.0 } else { 1.0 });
        let square = Vec2::new(-a.y, a.x) * side;
        let frame = Frame { o: start - square * m.welt, a, s: square, l: m.length };
        let flap = flap_of(&frame, set);
        made.parts.push(Part::new(What::Flap, flap.clone(), down));
        made.drawn.push((What::Flap, vec![flap]));
    }
    Ok(made)
}

/// The opening from `o` along `a`, `l` long, and the way `s` its ends and the bag hang.
struct Frame {
    o: Point,
    a: Vec2,
    s: Vec2,
    l: f64,
}

impl Frame {
    /// It hangs on the side that `down` points to, or on the other one.
    fn of(start: Point, along: Vec2, set: &Settings, down: Vec2) -> Result<Self, PocketError> {
        if along.hypot() < 1e-9 || !start.is_finite() || !along.is_finite() {
            return Err(PocketError::Measures);
        }
        let a = along.normalize();
        let square = Vec2::new(-a.y, a.x);
        let side = if square.dot(down) < -1e-9 { -1.0 } else { 1.0 } * if set.has(Tick::Flip) { -1.0 } else { 1.0 };
        let square = square * side;
        let with_grain = set.has(Tick::Upright) && a.dot(down).abs() < STEEP;
        let s = if !with_grain {
            square
        } else if square.dot(down) > 0.0 {
            down
        } else {
            -down
        };
        Ok(Self { o: start, a, s, l: set.get(Field::Length) })
    }

    /// `u` along the opening and `v` down its ends.
    fn at(&self, u: f64, v: f64) -> Point {
        self.o + u * self.a + v * self.s
    }

    /// The bag: its sides hang from the opening, its lower edge is square to them, `depth` below `from` at
    /// the end that lies higher.
    fn bag(&self, set: &Settings, from: f64) -> Result<Line, PocketError> {
        let beyond = set.get(Field::Beyond);
        let (a, b) = (self.at(-beyond, 0.0), self.at(self.l + beyond, 0.0));
        let off = |p: Point| (p - self.o).dot(self.s);
        let low = off(a).min(off(b)) + from + set.get(Field::Depth);
        if low < off(a).max(off(b)) + from + LEAST {
            return Err(PocketError::Shallow);
        }
        let (c, d) = (b + (low - off(b)) * self.s, a + (low - off(a)) * self.s);
        Ok(rounded(Line::polygon([a, b, c, d]), [c, d], ROUND))
    }
}

/// `line` with curves at its `corners` that begin `reach` before them, where there is room.
pub(super) fn rounded(mut line: Line, corners: [Point; 2], reach: f64) -> Line {
    for p in corners {
        // Rounding one moves the numbers of the others.
        let at = line.nodes.iter().position(|n| n.p.distance(p) < 1e-9);
        if let Some(round) = at.and_then(|i| seam::round(&line, i, reach).ok()) {
            line = round;
        }
    }
    line
}

/// A flap from the opening: straight sides, and an edge that comes down in the middle, or doesn't.
fn flap_of(f: &Frame, set: &Settings) -> Line {
    let (high, point) = (set.get(Field::FlapHeight), set.get(Field::Point));
    let mut nodes = vec![f.at(0.0, 0.0), f.at(f.l, 0.0), f.at(f.l, high)];
    if point > 0.0 {
        nodes.push(f.at(0.5 * f.l, high + point));
    }
    nodes.push(f.at(0.0, high));
    rounded(Line::polygon(nodes), [f.at(f.l, high), f.at(0.0, high)], set.get(Field::Rounding))
}

/// One broad welt. The line drawn is its upper edge; its lower edge is sewn on.
pub(super) fn single(start: Point, along: Vec2, set: &Settings, down: Vec2) -> Result<Made, PocketError> {
    let f = Frame::of(start, along, set, down)?;
    let w = set.get(Field::Welt);
    let welt = Line::polygon([f.at(0.0, 0.0), f.at(f.l, 0.0), f.at(f.l, w), f.at(0.0, w)]);
    let mut made = Made::default();
    if set.has(Tick::Bag) {
        let bag = f.bag(set, w)?;
        let mut part = Part::new(What::Bag, bag.clone(), down);
        part.lines.push((What::SewnOn, Line::polyline([f.at(0.0, w), f.at(f.l, w)])));
        made.parts.push(part);
        made.drawn.push((What::Bag, vec![bag]));
    }
    if set.has(Tick::WeltPiece) {
        let mut part = Part::new(What::SingleWelt, welt.clone(), down);
        if set.has(Tick::Doubled) {
            // Its back is its mirror image at the fold.
            let mirror = kurbo::Affine::reflect(f.o, f.a);
            part.outline = Line::polygon([f.at(0.0, w), f.at(0.0, 0.0), mirror * f.at(0.0, w), mirror * f.at(f.l, w), f.at(f.l, 0.0), f.at(f.l, w)]);
            part.lines.push((What::Fold, Line::polyline([f.at(0.0, 0.0), f.at(f.l, 0.0)])));
        }
        made.parts.push(part);
    }
    made.drawn.push((What::SingleWelt, vec![welt]));
    Ok(made)
}

/// A flap that is caught in the opening. The line drawn is the opening.
pub(super) fn flap(start: Point, along: Vec2, set: &Settings, down: Vec2) -> Result<Made, PocketError> {
    let f = Frame::of(start, along, set, down)?;
    let mut made = Made::default();
    if set.has(Tick::Bag) {
        let bag = f.bag(set, 0.0)?;
        made.parts.push(Part::new(What::Bag, bag.clone(), down));
        made.drawn.push((What::Bag, vec![bag]));
    }
    if set.has(Tick::Flap) {
        let flap = flap_of(&f, set);
        made.parts.push(Part::new(What::Flap, flap.clone(), down));
        made.drawn.push((What::Flap, vec![flap]));
    }
    made.drawn.push((What::Opening, vec![Line::polyline([f.at(0.0, 0.0), f.at(f.l, 0.0)])]));
    Ok(made)
}
