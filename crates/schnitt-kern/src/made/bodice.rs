//! What the close-fitting bodices have in common: how much falls away at the waist, and the lines there.

use kurbo::{Point, Vec2};

use super::curve::pt;
use super::frame::{Bodice, Half, Mouth, NEAR, filled};
use super::panels::{Take, shaped};
use super::{Input, MadeError, Need};
use crate::seam::round;
use crate::shape::{Line, Node};

pub(super) const NEEDS: &[Need] =
    &[Need::Piece { label: "Front", seams: &["Centre front", "Armhole"] }, Need::Piece { label: "Back", seams: &["Centre back", "Armhole"] }];

/// Where on the shoulder the bust dart goes when it has to be brought there.
const SHARE: f64 = 0.45;

/// Front and back, with the front's bust dart in the shoulder and the darts at their lower edges filled.
pub(super) fn both(input: &Input, below: f64, crop: bool) -> Result<[Bodice; 2], MadeError> {
    let of = |i: usize, name| Bodice::of(input.pieces.get(i).ok_or(MadeError::Missing(name))?);
    let done = |b: Bodice| if crop { b.cropped(below) } else { Ok(b) }?.without_low_darts();
    let (front, _) = of(0, "Front")?.bust_at_shoulder(SHARE)?;
    Ok([done(front)?, done(of(1, "Back")?)?])
}

/// `excess` shared out: first what `fixed` asks for, less of it when there is not enough, and what is left.
pub(super) fn shares<const N: usize>(excess: f64, fixed: [f64; N]) -> Result<([f64; N], f64), MadeError> {
    if excess < 0.0 {
        return Err(MadeError::Narrow);
    }
    let whole: f64 = fixed.iter().sum();
    if whole > excess { Ok((fixed.map(|f| f * excess / whole), 0.0)) } else { Ok((fixed, excess - whole)) }
}

/// Both edges from `tops` (in a straight line to `tip` first, when there is one) to the waist at `x`, where
/// `wide` falls away, and on to the lower edge.
pub(super) fn take(half: &Half, tops: [Point; 2], tip: Option<Point>, (x, wide): (f64, f64), below: f64, soft: f64) -> Result<Take, MadeError> {
    let edge = |top: Point, x: f64, hem: f64| -> Result<Line, MadeError> {
        let from = tip.unwrap_or(top);
        let mut line = if below < NEAR {
            let low = half.lower(x)?;
            if tip.is_some() { Line::polyline([from, low]) } else { shaped_down(from, low) }
        } else {
            shaped(from, pt(x, -below), half.lower(hem)?)
        };
        if tip.is_some() {
            line.nodes.insert(0, Node::corner(top));
            if soft > 0.0 {
                line = round(&line, 1, soft).unwrap_or(line);
            }
        }
        Ok(line)
    };
    let [a, b] = tops;
    Ok(Take { left: edge(a, x - 0.5 * wide, x)?, right: edge(b, x + 0.5 * wide, x)? })
}

/// From a place at the armhole or shoulder in a curve to the waist, where it arrives going down.
fn shaped_down(top: Point, low: Point) -> Line {
    let v = low - top;
    Line { nodes: vec![Node::new(top, top, top + v / 3.0), Node::new(low, low - Vec2::new(0.0, 0.35 * v.y), low)], closed: false }
}

/// The outline with the mouth of the bust dart filled.
pub(super) fn without(half: &Half, m: &Mouth) -> Result<Half, MadeError> {
    Ok(Half { outline: filled(&half.outline, m).ok_or(MadeError::DartStays)?, ..half.clone() })
}
