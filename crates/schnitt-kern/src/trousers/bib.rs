//! The bib of dungarees: from the length of the waist it is sewn to, half of it at the fold.

use kurbo::Point;

use super::TrouserError;
use super::run::{Run, pt};
use crate::shape::Line;

/// Half a bib.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bib {
    /// The waist of the piece it is sewn to, once its darts are closed.
    pub waist: f64,
    /// Its height at the centre, and at the side.
    pub high: f64,
    pub side: f64,
    /// Half its upper edge.
    pub top: f64,
}

/// The outline of half a bib, its fold upright from the origin and its seam to the right.
pub fn bib(b: &Bib) -> Result<Line, TrouserError> {
    if b.top > b.waist - 1.0 || b.high < b.side + 3.0 {
        return Err(TrouserError::NoRoom);
    }
    let corner = pt(b.top, -b.high);
    let end = pt(b.waist, -b.side);
    let (w, h) = (end.x - corner.x, end.y - corner.y);
    let edge = Run::curve(corner, corner + (0.12 * w, 0.5 * h), end - (0.5 * w, 0.14 * h), end, None);
    let all = Run::straight([Point::ORIGIN, pt(0.0, -b.high), corner], None).then(edge).then(Run::straight([end, pt(b.waist, 0.0)], None));
    Ok(Line { closed: true, ..all.line })
}
