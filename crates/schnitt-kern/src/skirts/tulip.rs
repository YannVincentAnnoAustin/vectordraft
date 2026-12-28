//! A tulip skirt: slanting folds from the waist to the side seam round the front, and the hem is narrower.

use kurbo::Point;

use super::{Half, SkirtError, first, last};
use crate::made::curve::along;
use crate::measure::length;
use crate::pleats::{Hand, Kind, Pleat, Pleated, Taper, lay};
use crate::shape::{Line, Piece};
use crate::split::crossings;

/// The front `half` with two folds, `deep` at the waist, that run out at the side seam. The first one takes in
/// the front's dart and points over its tip; the second lies `apart` from it. The waist keeps its length.
pub fn tulip(half: &Half, deep: [f64; 2], apart: f64) -> Result<Pleated, SkirtError> {
    let [own] = half.legs.as_slice() else { return Err(SkirtError::NoDart) };
    let (a, b, tip) = (first(&own[0]), last(&own[1]), last(&own[0]));
    let wide = a.distance(b);
    if deep[0] < wide {
        return Err(SkirtError::DartsTooSmall);
    }
    let flat = half.filled();
    // The lines slant from before the dart over its tip to the side.
    let start = along(&flat.level(), (length(&first_part(half)) - 1.5).max(1.0));
    let way = (tip - start).normalize();
    let across = kurbo::Vec2::new(-way.y, way.x);
    let line = |by: f64| {
        let ray = |v: f64| start - across * by + way * v;
        let long = Line::polyline([ray(-30.0), ray(120.0)]);
        let top = crossings(&flat.level(), &long).into_iter().next().ok_or(SkirtError::NoRoom)?;
        let low = crossings(&half.side, &long).into_iter().next().ok_or(SkirtError::NoRoom)?;
        Ok::<[Point; 2], SkirtError>([top, low])
    };
    let lines = [line(0.0)?, line(apart)?];
    let fold = |k: usize, [top, low]: [Point; 2]| {
        let under = Hand::of(top, low, Point::new(-10.0, low.y + 20.0));
        // The dart's cloth lies in the first fold: the waist gets that much shorter.
        let taken = if k == 0 { wide } else { 0.0 };
        let mut p = Pleat::new(top, low, Kind::OneWay { under }, [deep[k.min(1)] - taken, 0.0]);
        if taken > 0.0 {
            p.taper[0] = Taper { narrower: taken, over: a.distance(tip).max(2.0) };
        }
        p
    };
    let pleats: Vec<Pleat> = lines.into_iter().enumerate().map(|(k, l)| fold(k, l)).collect();
    let piece = Piece { outline: flat.outline(), inner: vec![] };
    Ok(lay(&piece, &pleats, Some(first(&half.centre) + kurbo::Vec2::new(1.0, -1.0)), 0.05)?)
}

fn first_part(half: &Half) -> Line {
    half.waist.first().cloned().unwrap_or_default()
}
