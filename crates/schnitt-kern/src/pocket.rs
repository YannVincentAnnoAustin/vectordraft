//! A welt pocket: the opening drawn on the piece, the bag behind it, and the pieces to cut for it.
//! All of it is free once it is drawn.

use std::f64::consts::FRAC_PI_2;

use kurbo::{Affine, Point, Vec2};

use crate::shape::{Line, Node};

/// How far the handles of a quarter circle reach, for a radius of 1.
const QUARTER: f64 = 0.552_284_749_830_793_6;

/// The measures of a pocket (cm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measures {
    /// How long the opening is.
    pub length: f64,
    /// How wide each of the two welts shows.
    pub welt: f64,
    /// How deep the bag is, square to the opening.
    pub depth: f64,
    /// How far the bag and the strip reach beyond the opening at each end.
    pub beyond: f64,
    /// How wide the strip for a welt is cut.
    pub strip: f64,
}

impl Default for Measures {
    /// An opening that a hand fits through, and a bag at least as deep.
    fn default() -> Self {
        Self { length: 14.0, welt: 0.5, depth: 16.0, beyond: 2.0, strip: 5.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PocketError {
    #[error("The measures of the pocket must be larger than 0")]
    Measures,
}

/// A welt pocket.
#[derive(Clone, Debug, PartialEq)]
pub struct Pocket {
    /// The welts around the opening, on the piece.
    pub welts: Line,
    /// The line to cut open, between the welts, with the two short cuts into the corners at its ends.
    pub opening: Vec<Line>,
    /// The bag, as it lies behind the piece.
    pub bag: Line,
    /// The strip for a welt, upright, with its corner at the origin.
    pub strip: Line,
}

/// A pocket whose opening begins at `start` and runs `along`. The bag hangs on the side that y points to
/// for an opening along x, which is down the page; `flip` puts it on the other side.
pub fn welt_pocket(start: Point, along: Vec2, flip: bool, m: &Measures) -> Result<Pocket, PocketError> {
    let all = [m.length, m.welt, m.depth, m.strip];
    if !all.iter().all(|v| v.is_finite() && *v > 0.0) || !(m.beyond.is_finite() && m.beyond >= 0.0) || along.hypot() < 1e-9 || !start.is_finite() {
        return Err(PocketError::Measures);
    }
    // Drawn along x from the origin with the bag towards y, then put in its place.
    let place = Affine::translate(start.to_vec2()) * Affine::rotate(along.atan2()) * if flip { Affine::FLIP_Y } else { Affine::IDENTITY };
    let (l, w) = (m.length, m.welt);
    let welts = Line::polygon([(0.0, -w), (l, -w), (l, w), (0.0, w)]);
    // The cut stops short of the ends and forks into the corners.
    let fork = (1.0f64).min(l / 4.0);
    let opening = [
        Line::polyline([(fork, 0.0), (l - fork, 0.0)]),
        Line::polyline([(0.0, -w), (fork, 0.0), (0.0, w)]),
        Line::polyline([(l, -w), (l - fork, 0.0), (l, w)]),
    ];
    let (left, right) = (-m.beyond, l + m.beyond);
    let r = (m.depth / 3.0).min((right - left) / 3.0);
    let h = r * (1.0 - QUARTER);
    let d = m.depth;
    let bag = Line {
        nodes: vec![
            Node::corner((left, 0.0)),
            Node::corner((right, 0.0)),
            Node { smooth: true, ..Node::new((right, d - r), (right, d - r), (right, d - h)) },
            Node { smooth: true, ..Node::new((right - r, d), (right - h, d), (right - r, d)) },
            Node { smooth: true, ..Node::new((left + r, d), (left + r, d), (left + h, d)) },
            Node { smooth: true, ..Node::new((left, d - r), (left, d - h), (left, d - r)) },
        ],
        closed: true,
    };
    let strip = Line::polygon([(0.0, 0.0), (l + 2.0 * m.beyond, 0.0), (l + 2.0 * m.beyond, m.strip), (0.0, m.strip)]);
    Ok(Pocket { welts: welts.turned(place), opening: opening.iter().map(|o| o.turned(place)).collect(), bag: bag.turned(place), strip })
}

/// `line` turned so that the pocket's opening lies upright or flat as `along` lies flat.
pub fn upright(line: &Line, along: Vec2) -> Line {
    let turn = -along.atan2();
    let turn = if turn.abs() > FRAC_PI_2 { turn + std::f64::consts::PI } else { turn };
    line.turned(Affine::rotate(turn))
}
