//! Wrap skirts: the front goes on past its centre, with a straight, a rounded or a slanting edge, and may be
//! draped in folds from the waist.

use kurbo::{Affine, Point, Vec2};

use super::yoke::shut_waist;
use super::{Half, SkirtError, arrives, first, last};
use crate::made::curve::{along, chain, closed, part};
use crate::measure::length;
use crate::pleats::{Hand, Kind, Pleat, Pleated, lay};
use crate::shape::{Line, Node, Piece, backwards};
use crate::split::crossings;

/// The front edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edge {
    /// Straight down, `over` past the centre. `round` cuts the corner at the hem: so far up, and so far along
    /// the hem (cm).
    Down { over: f64, round: Option<[f64; 2]> },
    /// From the waist `from_side` before the other side seam to a corner `past` the centre and `up` above the
    /// hem, and from there to the hem, halfway to the side.
    Across { from_side: f64, past: f64, up: f64 },
    /// From there over the centre `up` above the hem and on to the hem in one curve.
    Crossing { from_side: f64, up: f64 },
}

/// The front `half` gone on past its centre. What is beyond the centre is the other half with its darts closed.
pub fn wrapped(half: &Half, edge: Edge) -> Result<Half, SkirtError> {
    let level = shut_waist(half);
    let other = level.turned(Affine::FLIP_X);
    let far = match edge {
        Edge::Down { over, .. } => over,
        Edge::Across { from_side, .. } | Edge::Crossing { from_side, .. } => length(&level) - from_side,
    };
    if !(far > 0.5 && far < length(&level) - 0.3) {
        return Err(SkirtError::OverlapTooWide);
    }
    let beyond = part(&other, 0.0, far);
    let start = last(&beyond);
    let mut waist = half.waist.clone();
    if let Some(l) = waist.first_mut() {
        *l = chain(&[backwards(&beyond), l.clone()]);
    }
    let low = first(&half.centre);
    // The hem of both halves, from the side seam over the centre.
    let hem = chain(&[half.hem.clone(), backwards(&half.hem.turned(Affine::FLIP_X))]);
    let to = |p: Point| {
        let n = hem.nearest(p);
        n.map_or(0.0, |n| (0..n.seg).map(|k| crate::measure::segment_length(&hem, k)).sum::<f64>() + hem.into_segment(&n))
    };
    let (hem, centre) = match edge {
        Edge::Down { round, .. } => {
            let down = Line::polyline([start, Point::new(start.x, low.y + 60.0)]);
            let corner = crossings(&hem, &down).into_iter().next().ok_or(SkirtError::OverlapTooWide)?;
            let end = to(corner);
            match round {
                None => (part(&hem, 0.0, end), Line::polyline([corner, start])),
                Some([up, along_hem]) => {
                    if up > corner.y - start.y - 1.0 || along_hem > end - 1.0 {
                        return Err(SkirtError::NoRoom);
                    }
                    let kept = part(&hem, 0.0, end - along_hem);
                    let (a, b) = (last(&kept), corner - Vec2::new(0.0, up));
                    let curve = Line {
                        nodes: vec![
                            Node::new(a, a, a + arrives(&kept) * (0.6 * along_hem)),
                            Node { smooth: true, ..Node::new(b, b + Vec2::new(0.0, 0.6 * up), b) },
                            Node::corner(start),
                        ],
                        closed: false,
                    };
                    (kept, curve)
                }
            }
        }
        Edge::Across { past, up, .. } => {
            let corner = Point::new(-past, low.y - up);
            let kept = part(&hem, 0.0, length(&half.hem) + 0.5 * length(&half.hem));
            let down = (corner - start).hypot() / 3.0;
            let curve =
                Line { nodes: vec![Node::corner(corner), Node::new(start, start + (corner - start).normalize() * down, start)], closed: false };
            let mut edge = chain(&[Line::polyline([last(&kept), corner]), curve]);
            // It comes down to the corner upright.
            edge.nodes.iter_mut().skip(1).take(1).for_each(|n| n.h_out = n.p - Vec2::new(0.0, down));
            (kept, edge)
        }
        Edge::Crossing { up, .. } => {
            let cross = low - Vec2::new(0.0, up);
            let kept = part(&hem, 0.0, 0.25 * length(&half.hem));
            let way = Vec2::new(1.0, 1.1).normalize();
            let one = bow_long(start, 0.6 * Vec2::new(0.0, 1.0) + 0.4 * (cross - start).normalize(), cross, way);
            let two = bow_long(cross, way, last(&kept), -arrives(&kept));
            (kept, backwards(&chain(&[one, two])))
        }
    };
    if hem.nodes.len() < 2 {
        return Err(SkirtError::NoRoom);
    }
    Ok(Half { waist, legs: half.legs.clone(), side: half.side.clone(), hem, centre })
}

/// A curve with handles that follow its ends further than those of an arc.
fn bow_long(a: Point, out: Vec2, b: Point, into: Vec2) -> Line {
    let (h, out) = (0.42 * a.distance(b), out.normalize());
    Line { nodes: vec![Node::new(a, a, a + out * h), Node { smooth: true, ..Node::new(b, b - into * h, b) }], closed: false }
}

/// Both halves as one piece: `half` on the right and `other`, mirrored, on the left.
pub fn whole(half: &Half, other: &Half) -> Line {
    let left = other.turned(Affine::FLIP_X);
    let mut parts = vec![];
    let mut edges = half.edges().into_iter().map(|(_, l)| l.clone());
    let mut others = left.edges().into_iter().map(|(_, l)| backwards(l));
    let (Some(a), Some(b)) = (edges.next(), others.next()) else { return Line::default() };
    parts.push(chain(&[b, a]));
    let mut right: Vec<Line> = edges.collect();
    let mut rest: Vec<Line> = others.collect();
    // Without the centres.
    right.pop();
    rest.pop();
    let (Some(c), Some(d)) = (right.pop(), rest.pop()) else { return Line::default() };
    parts.extend(right);
    parts.push(chain(&[c, d]));
    parts.extend(rest.into_iter().rev());
    closed(&parts)
}

/// The front `half` as a wrap part whose edge crosses the centre `up` above the hem, with `count` folds
/// `deep` from the waist near that edge, which run out at the hem and the other side seam.
pub fn draped(half: &Half, from_side: f64, up: f64, count: usize, deep: f64) -> Result<(Half, Pleated), SkirtError> {
    let plain = wrapped(half, Edge::Crossing { from_side, up })?;
    let waist = plain.waist.first().ok_or(SkirtError::NoWaist)?;
    let count = count.max(1);
    let apart = 2.5;
    let pleats = (0..count).map(|k| {
        let start = along(waist, 1.5 + apart * k as f64);
        // From the centre's crossing over the hem to the lower part of the side seam.
        let share = k as f64 / count as f64;
        let [cross, hem, side] =
            [first(&half.centre) - Vec2::new(0.0, up), along(&plain.hem, 0.5 * length(&plain.hem)), along(&half.side, 0.72 * length(&half.side))];
        let end = match k {
            0 => cross,
            _ if share < 0.6 => hem,
            _ => side,
        };
        let under = Hand::of(start, end, last(&half.side) - Vec2::new(0.0, 30.0));
        Pleat::new(start, end, Kind::OneWay { under }, [deep, 0.0])
    });
    let hold = along(&half.side, 0.9 * length(&half.side)) - Vec2::new(0.2, 0.0);
    let made = lay(&Piece { outline: plain.outline(), inner: vec![] }, &pleats.collect::<Vec<_>>(), Some(hold), 0.05)?;
    Ok((plain, made))
}
