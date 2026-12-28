//! Comparing two seams that are sewn together. Each may run over several pieces; darts on the way count as
//! closed, so their legs are left out. For every notch the place it meets on the other side is worked out.

use kurbo::{ParamCurve, ParamCurveArclen, Point};

use crate::allowance::darts;
use crate::measure::{seams, segment_length};
use crate::seam::Stretch;
use crate::shape::Line;

const ACCURACY: f64 = 1e-9;
/// A notch may be this far beside its seam (cm).
const BESIDE: f64 = 0.3;

/// One stretch of a seam on one piece, with the notches on it. It runs along the outline, or against it when
/// `back`.
#[derive(Clone, Debug, PartialEq)]
pub struct Strand {
    pub outline: Line,
    pub stretch: Stretch,
    pub back: bool,
    pub notches: Vec<Point>,
}

/// Where a notch belongs on the other side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Match {
    /// As many centimetres from the start: what is longer is left over at the end.
    #[default]
    Length,
    /// At the same share of the length: what is longer is spread evenly.
    Share,
}

/// Why two seams can't be compared.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CompareError {
    #[error("Choose a seam on both sides")]
    NoSeam,
    #[error("One of the seams has no length")]
    NoLength,
}

/// A place on a side: on which of its strands, where, and how far from the side's start (cm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub strand: usize,
    pub p: Point,
    pub along: f64,
}

/// A notch and what it meets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub at: Place,
    /// The place on the other side; none when that is shorter.
    pub meets: Option<Place>,
    /// The number of the other side's notch nearest to that place, and how much farther along it is (cm).
    pub notch: Option<(usize, f64)>,
}

/// One side: how long it is with its darts closed, and its notches in order.
#[derive(Clone, Debug, PartialEq)]
pub struct Side {
    pub length: f64,
    pub strands: Vec<f64>,
    pub marks: Vec<Mark>,
    /// The distances from the start to the first notch, from notch to notch, and from the last to the end.
    pub gaps: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Comparison {
    pub sides: [Side; 2],
    /// How much longer the first side is (cm), and that in percent of the second.
    pub difference: f64,
    pub percent: f64,
}

/// A segment on the way: its strand, its number there, its length and where it begins on the side.
struct Step {
    strand: usize,
    seg: usize,
    length: f64,
    from: f64,
}

struct Way<'a> {
    strands: &'a [Strand],
    steps: Vec<Step>,
    length: f64,
}

impl<'a> Way<'a> {
    fn of(strands: &'a [Strand]) -> Result<Self, CompareError> {
        if strands.is_empty() {
            return Err(CompareError::NoSeam);
        }
        let (mut steps, mut length) = (vec![], 0.0);
        for (strand, s) in strands.iter().enumerate() {
            let mut segs = without_darts(s);
            if s.back {
                segs.reverse();
            }
            for seg in segs {
                let l = segment_length(&s.outline, seg);
                steps.push(Step { strand, seg, length: l, from: length });
                length += l;
            }
        }
        if length > 1e-6 && length.is_finite() { Ok(Self { strands, steps, length }) } else { Err(CompareError::NoLength) }
    }

    fn strand_length(&self, strand: usize) -> f64 {
        self.steps.iter().filter(|s| s.strand == strand).map(|s| s.length).sum()
    }

    fn at(&self, along: f64) -> Option<Place> {
        if !(-1e-6..=self.length + 1e-6).contains(&along) {
            return None;
        }
        let step = self.steps.iter().find(|s| along <= s.from + s.length).or(self.steps.last())?;
        let strand = self.strands.get(step.strand)?;
        let c = strand.outline.segment(step.seg)?;
        let into = (along - step.from).clamp(0.0, step.length);
        let into = if strand.back { step.length - into } else { into };
        let straight = c.p1 == c.p0 && c.p2 == c.p3;
        let t = if step.length < 1e-9 {
            0.0
        } else if straight {
            into / step.length
        } else {
            c.inv_arclen(into, ACCURACY)
        };
        let p = if straight { c.p0.lerp(c.p3, t) } else { c.eval(t) };
        Some(Place { strand: step.strand, p, along })
    }

    /// The notches that lie on the way, in its order.
    fn notches(&self) -> Vec<Place> {
        let mut out = vec![];
        for (i, s) in self.strands.iter().enumerate() {
            for p in &s.notches {
                let on = self.steps.iter().filter(|k| k.strand == i).filter_map(|k| {
                    let one = Line { nodes: ends(&s.outline, k.seg)?, closed: false };
                    let at = one.nearest(*p)?;
                    let into = one.into_segment(&at);
                    Some((at.distance, k.from + if s.back { k.length - into } else { into }))
                });
                let near = on.min_by(|a, b| a.0.total_cmp(&b.0)).filter(|(d, _)| *d < BESIDE);
                out.extend(near.and_then(|(_, along)| self.at(along)).map(|at| Place { strand: i, ..at }));
            }
        }
        out.sort_by(|a, b| a.along.total_cmp(&b.along));
        // Both ends of a dart's mouth are one place once it is closed.
        out.dedup_by(|a, b| (a.along - b.along).abs() < 1e-3);
        out
    }

    fn side(&self, other: &Self, how: Match) -> Side {
        let (own, theirs) = (self.notches(), other.notches());
        let mark = |at: &Place| {
            let to = match how {
                Match::Length => at.along,
                Match::Share => at.along * other.length / self.length,
            };
            let near = theirs.iter().enumerate().min_by(|a, b| (a.1.along - to).abs().total_cmp(&(b.1.along - to).abs()));
            Mark { at: *at, meets: other.at(to), notch: near.map(|(i, n)| (i, n.along - to)) }
        };
        let mut before = 0.0;
        let stops = own.iter().map(|p| p.along).chain([self.length]);
        let gaps = stops.map(|a| a - std::mem::replace(&mut before, a)).collect();
        let strands = (0..self.strands.len()).map(|i| self.strand_length(i)).collect();
        Side { length: self.length, strands, marks: own.iter().map(mark).collect(), gaps }
    }
}

/// Segment `i` of `line` as the two points it runs between.
fn ends(line: &Line, i: usize) -> Option<Vec<crate::shape::Node>> {
    Some(vec![*line.nodes.get(i)?, *line.nodes.get((i + 1) % line.nodes.len())?])
}

/// The segments of a strand but those of darts it runs around as a whole.
fn without_darts(s: &Strand) -> Vec<usize> {
    let segs: Vec<usize> = s.stretch.segments(&s.outline).collect();
    let all = seams(&s.outline);
    let n = s.outline.nodes.len().max(1);
    let of =
        |i: usize| all.get(i % all.len().max(1)).map(|l| Stretch { from: l.from, to: l.to }.segments(&s.outline).map(|k| k % n).collect::<Vec<_>>());
    let legs: Vec<Vec<usize>> = darts(&s.outline).iter().filter_map(|d| Some([of(d.corner)?, of(d.corner + 1)?].concat())).collect();
    let around = |leg: &&Vec<usize>| leg.iter().all(|k| segs.contains(k));
    let gone: Vec<usize> = legs.iter().filter(around).flatten().copied().collect();
    if gone.len() == segs.len() { segs } else { segs.into_iter().filter(|k| !gone.contains(k)).collect() }
}

/// The length of a seam that may run over several pieces, its darts closed (cm).
pub fn length(strands: &[Strand]) -> Result<f64, CompareError> {
    Way::of(strands).map(|w| w.length)
}

/// The place `along` a seam from its start (cm); none beyond its ends.
pub fn place(strands: &[Strand], along: f64) -> Result<Option<Place>, CompareError> {
    Way::of(strands).map(|w| w.at(along))
}

/// Lay two seams beside each other, both from their start.
pub fn compare(first: &[Strand], second: &[Strand], how: Match) -> Result<Comparison, CompareError> {
    let (a, b) = (Way::of(first)?, Way::of(second)?);
    let difference = a.length - b.length;
    Ok(Comparison { sides: [a.side(&b, how), b.side(&a, how)], difference, percent: 100.0 * difference / b.length })
}
