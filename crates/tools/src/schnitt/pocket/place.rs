//! Where a pocket goes on a piece: what the tool and the command share.

use craft_geom::{Point, Vec2};
use schnitt_kern::Piece;
use schnitt_kern::pocket::{At, Corner, PocketError};
use vectorcraft_doc::Document;

use super::super::bridge::{self, Found, to_cm};

/// How far from a corner a place may be that means it (cm).
const NEAR: f64 = 1.0;
/// The two seams at a corner are named by places this near to it (cm).
const BESIDE: f64 = 0.2;

/// The way down on a piece: along its grain line, or down the page.
pub fn down_of(doc: &Document, f: &Found) -> Vec2 {
    let page = Vec2::new(0.0, 1.0);
    let grain = f.others.iter().filter_map(|(id, _)| doc.node(*id)).find(|n| bridge::is_grain(n));
    let points: Vec<Point> =
        grain.and_then(|n| n.path_data()).into_iter().flat_map(|p| &p.subpaths).flat_map(|s| &s.anchors).map(|a| to_cm(a.p)).collect();
    // Its ends are what is farthest apart, whatever its arrowheads look like.
    let pairs = points.iter().enumerate().flat_map(|(i, a)| points.iter().skip(i + 1).map(move |b| *b - *a));
    let Some(way) = pairs.max_by(|a, b| a.hypot2().total_cmp(&b.hypot2())).filter(|v| v.hypot() > NEAR) else { return page };
    let way = way.normalize();
    if way.dot(page) < -1e-9 { -way } else { way }
}

/// The corner of the piece at `p` (cm), and where a pocket over it goes.
pub fn corner_at(piece: &Piece, p: Point, down: Vec2) -> Result<(Corner, At), PocketError> {
    let (corner, at) = Corner::nearest(piece, p, down)?;
    let places = corner.on_waist(BESIDE).zip(corner.on_side(BESIDE)).filter(|_| at.distance(p) <= NEAR);
    let (waist, side) = places.ok_or(PocketError::NoCorner)?;
    Ok((corner, At::Seams { waist, side }))
}

/// The corner between the places `a` and `b` on the edge of a piece (cm), and how far the waist's place
/// and that of the side seam are from it. The more level seam is the waist, whichever was given first.
pub fn between(piece: &Piece, a: Point, b: Point, down: Vec2) -> Result<(Point, [f64; 2]), PocketError> {
    let found = Corner::find(piece, a, b)?;
    let [from_a, from_b] = found.from_corner;
    let corner = found.point();
    let (level, _) = corner_at(piece, corner, down)?;
    let on = |p: Option<Point>| p.is_some_and(|p| piece.outline.nearest(a).is_some_and(|n| n.p.distance(p) < 1e-3));
    Ok((corner, if on(level.on_waist(from_a)) || !on(level.on_side(from_a)) { [from_a, from_b] } else { [from_b, from_a] }))
}
