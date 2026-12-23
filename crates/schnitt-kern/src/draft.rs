//! The pieces in a draft: what its lines enclose as a whole, and which of its lines lie on a piece.

use kurbo::{ParamCurve, Point, Shape};

use crate::areas::{AreaError, Areas, JOIN};
use crate::block::GAP;
use crate::cut::divide_at;
use crate::measure::{area, length};
use crate::shape::{Line, inside};
use crate::split::crossings;

/// An area beside a larger one that is narrower than this on average is no piece of its own (cm).
const NARROW: f64 = 1.5;
/// A line that stays nearer than this to another one runs along it (cm).
const ALONG: f64 = 0.05;
/// Parts of lines shorter than this are left off a piece (cm).
const SHORT: f64 = 0.2;
/// How many places of a segment are looked at.
const PLACES: u32 = 8;

/// A piece that the lines of a draft enclose.
#[derive(Clone, Debug, PartialEq)]
pub struct Enclosed {
    pub outline: Line,
    /// The outlines of the areas it runs all around, such as a waist dart.
    pub darts: Vec<Line>,
}

/// What the lines of a draft enclose.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Enclosures {
    pub pieces: Vec<Enclosed>,
    /// How many narrow strips beside a piece were left out, such as those between two shoulder lines.
    pub strips: usize,
}

/// Places along `line`, evenly in each segment and none on its ends.
fn places(line: &Line) -> impl Iterator<Item = Point> + '_ {
    let ts = (0..PLACES).map(|k| (f64::from(k) + 0.5) / f64::from(PLACES));
    line.iter_segments().flat_map(move |s| ts.clone().map(move |t| s.eval(t)))
}

fn away(line: &Line, p: Point) -> f64 {
    line.nearest(p).map_or(f64::MAX, |n| n.distance)
}

/// The pieces that `lines` enclose, each with the darts in it.
pub fn enclosed(lines: &[Line]) -> Result<Enclosures, AreaError> {
    let areas = Areas::of(lines)?;
    let outlines: Vec<Line> = (0..areas.len()).map(|i| areas.copy_out(&[i]).map(|c| c.outline)).collect::<Result<_, _>>()?;
    let sizes: Vec<f64> = outlines.iter().map(area).collect();
    // Does `b` run all around area `a`? A dart may touch the edge of its piece with its tip.
    let lies_in = |a: usize, b: usize| {
        let (Some(inner), Some(outer), Some(small), Some(large)) = (outlines.get(a), outlines.get(b), sizes.get(a), sizes.get(b)) else {
            return false;
        };
        let region = outer.to_path();
        small < large && places(inner).all(|p| away(outer, p) <= JOIN || inside(&region, p))
    };
    let all = 0..outlines.len();
    let outer: Vec<usize> = all.clone().filter(|i| !all.clone().any(|k| k != *i && lies_in(*i, k))).collect();
    let touches = |a: &Line, b: &Line| places(a).any(|p| away(b, p) <= JOIN);
    let mut out = Enclosures::default();
    for i in &outer {
        let (Some(outline), Some(size)) = (outlines.get(*i), sizes.get(*i)) else { continue };
        let narrow = 2.0 * size / length(outline) < NARROW;
        let beside = |k: &usize| k != i && sizes.get(*k).is_some_and(|s| s > size) && outlines.get(*k).is_some_and(|o| touches(outline, o));
        if narrow && outer.iter().any(beside) {
            out.strips += 1;
            continue;
        }
        let within: Vec<usize> = all.clone().filter(|k| k != i && lies_in(*k, *i)).collect();
        let whole: Vec<usize> = within.iter().copied().chain([*i]).collect();
        let darts = within.iter().filter_map(|k| outlines.get(*k).cloned()).collect();
        out.pieces.push(Enclosed { outline: areas.copy_out(&whole)?.outline, darts });
    }
    Ok(out)
}

/// The parts of `lines` that lie on the piece `outline`, each with the number of the line it is of.
/// What runs along the outline, along a line of `drawn` or along an earlier part is left out.
pub fn lines_on(outline: &Line, drawn: &[Line], lines: &[Line]) -> Vec<(Line, usize)> {
    let region = outline.to_path();
    let bounds = region.bounding_box().inflate(JOIN, JOIN);
    let mut out: Vec<(Line, usize)> = vec![];
    for (i, line) in lines.iter().enumerate() {
        if !line.to_path().bounding_box().inflate(JOIN, JOIN).overlaps(bounds) {
            continue;
        }
        for part in divide_at(line, &crossings(line, outline)) {
            // The place farthest from the edge tells on which side of it the part is.
            let far = places(&part).map(|p| (away(outline, p), p)).max_by(|a, b| a.0.total_cmp(&b.0));
            let on = far.is_some_and(|(d, p)| d > ALONG && inside(&region, p));
            let along = |other: &Line| places(&part).all(|p| away(other, p) < ALONG);
            if on && length(&part) > SHORT && !drawn.iter().chain(out.iter().map(|(l, _)| l)).any(along) {
                out.push((part, i));
            }
        }
    }
    out
}

/// At how many of the places looked at `outline` runs along none of `lines`. A piece that a draft
/// was given does not fit it any more when this number grows.
pub fn off(outline: &Line, lines: &[Line]) -> usize {
    places(outline).filter(|p| !lines.iter().any(|l| away(l, *p) < 1.5 * GAP)).count()
}
