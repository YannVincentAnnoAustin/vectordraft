//! Measuring a seam from one point of an outline to another, and making it as long as another.

use kurbo::{ParamCurveArclen, Point};

use crate::measure::{directions, segment_length};
use crate::shape::{Line, Node, SAME};

/// How exactly a length is reached (cm).
const ACCURACY: f64 = 1e-9;

/// Part of a line: from point `from` on to point `to`, in the line's own order. On a closed line
/// `to` may be the number of points, which is its first point again, or lie before `from`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stretch {
    pub from: usize,
    pub to: usize,
}

impl Stretch {
    /// The segments of the stretch on `line`, in order.
    pub fn segments(self, line: &Line) -> impl Iterator<Item = usize> {
        let n = line.nodes.len().max(1);
        let count = if self.to > self.from {
            self.to - self.from
        } else if line.closed {
            self.to + n - self.from
        } else {
            0
        };
        (0..count.min(line.segments())).map(move |k| (self.from + k) % n)
    }
}

/// Why a seam can't get a length.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum FitError {
    #[error("The seam would have no length left")]
    TooShort,
    #[error("There is no seam to change")]
    NoSeam,
}

/// A line whose seam got a new length.
#[derive(Clone, Debug, PartialEq)]
pub struct Fit {
    pub line: Line,
    /// Where the seam is on the new line.
    pub stretch: Stretch,
}

/// The length of `stretch` on `line` (cm).
pub fn length(line: &Line, stretch: Stretch) -> f64 {
    stretch.segments(line).map(|i| segment_length(line, i)).sum()
}

/// `line` with `stretch` made `length` long by moving one of its ends: its end when `at_end`,
/// otherwise its start. The seam keeps its shape. A longer one goes on straight in its own
/// direction, a shorter one stops earlier; the edge beside it runs to the new end.
pub fn fit(line: &Line, stretch: Stretch, at_end: bool, length: f64) -> Result<Fit, FitError> {
    if !length.is_finite() || length <= 10.0 * SAME {
        return Err(FitError::TooShort);
    }
    if stretch.segments(line).next().is_none() || (line.closed && stretch.segments(line).count() >= line.segments()) {
        return Err(FitError::NoSeam);
    }
    if at_end {
        return fit_end(line, stretch, length);
    }
    // The start is the end of the line run through backwards.
    let last = line.nodes.len() - 1;
    let turn = |s: Stretch, last: usize| Stretch { from: last - s.to % (last + 1), to: last - s.from % (last + 1) };
    let back = fit_end(&reversed(line), turn(stretch, last), length)?;
    let last = back.line.nodes.len() - 1;
    Ok(Fit { stretch: turn(back.stretch, last), line: reversed(&back.line) })
}

fn reversed(line: &Line) -> Line {
    Line { nodes: line.nodes.iter().rev().map(|n| Node { h_in: n.h_out, h_out: n.h_in, ..*n }).collect(), closed: line.closed }
}

fn fit_end(line: &Line, stretch: Stretch, wanted: f64) -> Result<Fit, FitError> {
    let mut line = line.clone();
    let count = stretch.segments(&line).count();
    // A closed line starts at the seam's start then, so that the seam's points are in order.
    let from = if line.closed { 0 } else { stretch.from };
    if line.closed {
        line.start_at(stretch.from % line.nodes.len());
    }
    let to = from + count;
    let current = self::length(&line, Stretch { from, to });
    let to = if wanted > current + ACCURACY {
        let direction = directions(&line, to).0.ok_or(FitError::NoSeam)?;
        grow(&mut line, to, direction * (wanted - current))
    } else if wanted < current - ACCURACY {
        shrink(&mut line, from, to, wanted)?
    } else {
        to
    };
    Ok(Fit { line, stretch: Stretch { from, to } })
}

/// Move the end of the seam at point `end` on by `by`, in the direction the seam arrives in.
fn grow(line: &mut Line, end: usize, by: kurbo::Vec2) -> usize {
    let is_straight = line.segment(end.saturating_sub(1)).is_some_and(|s| s.p1 == s.p0 && s.p2 == s.p3);
    let Some(n) = line.nodes.get_mut(end) else { return end };
    let to: Point = n.p + by;
    let out = if n.h_out == n.p { to } else { n.h_out + by };
    if is_straight {
        *n = Node { p: to, h_in: to, h_out: out, smooth: false };
        return end;
    }
    // A curve keeps its shape and goes on straight from its old end.
    let old = Node { h_out: n.p, smooth: true, ..*n };
    *n = old;
    line.nodes.insert(end + 1, Node { p: to, h_in: to, h_out: out, smooth: false });
    end + 1
}

/// End the seam from point `from` to point `to` where it is `wanted` long.
fn shrink(line: &mut Line, from: usize, to: usize, wanted: f64) -> Result<usize, FitError> {
    let mut left = wanted;
    let mut seg = from;
    while seg < to {
        let l = segment_length(line, seg);
        if left <= l {
            break;
        }
        left -= l;
        seg += 1;
    }
    let s = line.segment(seg).ok_or(FitError::NoSeam)?;
    let old = line.nodes.get(to).copied().ok_or(FitError::NoSeam)?;
    let t = if s.p1 == s.p0 && s.p2 == s.p3 { left / segment_length(line, seg) } else { s.inv_arclen(left, ACCURACY) };
    let count = line.nodes.len();
    let at = line.insert(seg, t).ok_or(FitError::NoSeam)?;
    let old_to = to + (line.nodes.len() - count);
    if let Some(n) = line.nodes.get_mut(at) {
        // The edge after the seam keeps its direction at its start.
        n.h_out = if old.h_out == old.p { n.p } else { old.h_out + (n.p - old.p) };
        n.smooth = false;
    }
    // The seam's old end and what lay between it and the new end go.
    if at < old_to {
        line.nodes.drain(at + 1..=old_to);
    }
    Ok(at)
}
