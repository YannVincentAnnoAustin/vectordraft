//! A pleat in a seam that runs down to the hem: each of the two pieces gets an extension from the height
//! on where the pleat opens, and a piece of cloth lies behind both of them.

use kurbo::Point;

use super::edge::nearly_straight;
use super::fold::{Fold, chained, ring, upto};
use super::more::middles;
use super::{Hand, PleatError};
use crate::measure::{place_on, seam_line, seams};
use crate::points::place_from;
use crate::shape::{Line, Piece, SAME, backwards};

/// How much the seam may bend where it becomes the pleat's fold (cm).
const BENDS: f64 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeamPleatMeasures {
    /// How high the pleat opens above the hem (cm; 5 to 150).
    pub opening: f64,
    /// How wide each extension is at that height and at the hem (cm; 0.5 to 20). An inverted pleat is four
    /// times as deep as that, one that is laid to one side twice.
    pub top: f64,
    pub hem: f64,
    /// How far above the opening the extension runs out on the seam (cm; 0 to 30).
    pub slant: f64,
    /// How much longer the piece behind the pleat is, at its top (cm; 0 to 5).
    pub longer: f64,
}

impl Default for SeamPleatMeasures {
    fn default() -> Self {
        Self { opening: 40.0, top: 4.0, hem: 6.0, slant: 6.0, longer: 1.0 }
    }
}

/// A piece with an extension for a pleat in its seam.
#[derive(Clone, Debug, PartialEq)]
pub struct SeamPleat {
    pub outline: Line,
    /// For each segment of the outline, the one of the old outline that it is or lies beside.
    pub from: Vec<usize>,
    /// The pleat's fold, from the opening to the hem.
    pub fold: Line,
    /// Stitched across the extension so that it doesn't hang.
    pub stitch: Line,
    /// The piece behind an inverted pleat, where it lies behind this piece: its middle is on the fold. A
    /// pleat that is laid to one side has none; there the extensions of both pieces are sewn together.
    pub underlay: Line,
    /// The outer edge of the extension below the opening (cm); the underlay's edge there is as long.
    pub side: f64,
}

/// An extension for a pleat at seam number `seam` of `piece`, whose hem is at the seam's end, or at its
/// start when not `hem_at_end`.
pub fn seam_pleat(piece: &Piece, seam: usize, hem_at_end: bool, m: &SeamPleatMeasures) -> Result<SeamPleat, PleatError> {
    if !hem_at_end {
        // The same piece run through backwards, whose seams come in the opposite order.
        let back = Piece { outline: backwards(&piece.outline), inner: vec![] };
        let all = seams(&piece.outline);
        let s = all.get(seam).ok_or(PleatError::NotStraight)?;
        let same = |t: &crate::measure::Seam| t.start.distance(s.end) < SAME && t.end.distance(s.start) < SAME && (t.length - s.length).abs() < 1e-6;
        let i = seams(&back.outline).iter().position(same).ok_or(PleatError::NotStraight)?;
        let made = seam_pleat(&back, i, true, m)?;
        let n = piece.outline.segments();
        let outline = backwards(&made.outline);
        // The last segment of a closed line leads back to its first point, so it stays the last one.
        let turned = |v: &[usize]| v.iter().rev().skip(1).chain(v.last()).map(|s| if *s + 1 == n { n - 1 } else { n - 2 - s }).collect();
        return Ok(SeamPleat { outline, from: turned(&made.from), ..made });
    }
    if !((0.5..=20.0).contains(&m.top) && (0.5..=20.0).contains(&m.hem) && (0.0..=5.0).contains(&m.longer)) {
        return Err(PleatError::Depth);
    }
    let outline = &piece.outline;
    let all = seams(outline);
    let s = all.get(seam).filter(|_| outline.closed && all.len() > 1).ok_or(PleatError::NotStraight)?;
    if !(m.opening >= 5.0 && m.slant >= 0.0 && m.opening + m.slant < s.length) {
        return Err(PleatError::NoRoom);
    }
    let (open, high) = (place_on(outline, s, s.length - m.opening), place_on(outline, s, s.length - m.opening - m.slant));
    // The seam down to where the extension begins, and the rest of the outline from the hem on.
    let part = |from: Point, to: Point| {
        let mut line = seam_line(outline, s);
        let a = line.nearest(from).and_then(|p| line.insert(p.seg, p.t));
        let b = line.nearest(to).and_then(|p| line.insert(p.seg, p.t));
        let nodes = a.zip(b).and_then(|(a, b)| line.nodes.get(a..=b)).unwrap_or(&[]).to_vec();
        Line { nodes, closed: false }
    };
    if !nearly_straight(&part(open, s.end), BENDS) {
        return Err(PleatError::NotStraight);
    }
    let fold = Fold::through(open, s.end);
    let clockwise = outline.signed_area() >= 0.0;
    let out = if clockwise { Hand::Left } else { Hand::Right }.square(fold.d);
    let mut rest = outline.clone();
    let n = rest.nodes.len();
    rest.nodes.rotate_left(s.to % n);
    rest.nodes.truncate((s.from + n - s.to) % n + 1);
    rest.closed = false;
    // Folded back, the extension's hem lies on the piece's.
    let far = place_from(&rest, 0, true, m.hem).map_err(|_| PleatError::TooDeep)?.p;
    let inner = open - out * m.top;
    let hem = upto(&rest, Fold::through(inner, far)).ok_or(PleatError::TooDeep)?.0;
    let corner = hem.nodes.last().map(|n| n.p).ok_or(PleatError::TooDeep)?;
    let mirror = fold.mirror();
    let added = [part(s.start, high), Line::polyline([high, mirror * inner, mirror * corner]), backwards(&hem).turned(mirror)];
    let line = ring(std::iter::once(&rest).chain(&added));
    let from = middles(&line).map(|p| outline.nearest(p).filter(|n| n.distance < 1e-6).or_else(|| outline.nearest(mirror * p)).map_or(0, |a| a.seg));
    let from = from.collect();
    Ok(SeamPleat {
        outline: line,
        from,
        fold: Line::polyline([open, s.end]),
        stitch: Line::polyline([mirror * inner, open]),
        underlay: underlay(&hem, (open, inner), fold, m.longer),
        side: inner.distance(corner),
    })
}

/// The piece behind the pleat, around its middle on `fold`: with `hem` from the middle to its side, and
/// at the top `open` and `inner`.
fn underlay(hem: &Line, (open, inner): (Point, Point), fold: Fold, longer: f64) -> Line {
    let corner = hem.nodes.last().map_or(inner, |n| n.p);
    let up = Fold::through(corner, inner);
    // Longer by the same height all across.
    let rise = longer / up.d.dot(fold.d).abs().max(0.1);
    let (top, side) = (open - fold.d * longer, inner + up.d * rise);
    let half = chained([hem, &Line::polyline([corner, inner, side, top])]);
    ring([&half, &backwards(&half.turned(fold.mirror()))])
}
