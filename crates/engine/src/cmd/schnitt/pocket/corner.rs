//! The corner that an opening at the front takes off its piece.

use craft_geom::{PathData, Point};
use schnitt_kern::pocket::{Part, Rest, What};
use schnitt_kern::{Line, meet::inside};
use vectorcraft_doc::{Document, NodeId};
use vectorcraft_tools::schnitt::bridge::{self, Found, subpath_of};
use vectorcraft_tools::schnitt::pocket::place::down_of;

use super::super::super::draw2::set_geometry;
use super::super::placket::given_for;
use super::super::{allowance, marks};
use crate::Result;

/// A notch this near to an edge is on it (cm).
const ON: f64 = 0.01;

/// Leave `rest` of the piece `found`: its outline, the lines on it and what its seams were given. Returns
/// where the notches were that go with the corner.
pub(super) fn take_off(d: &mut Document, found: &Found, rest: &Rest) -> Result<Vec<Point>> {
    let mut ids: Vec<NodeId> = found.lines.iter().map(|(id, _)| *id).collect();
    ids.dedup();
    for id in ids {
        let was: Vec<&Line> = found.lines.iter().zip(&found.piece.inner).filter(|((of, _), _)| *of == id).map(|(_, l)| l).collect();
        let from = |i: &usize| found.lines.get(*i).is_some_and(|(of, _)| *of == id);
        let stays: Vec<&Line> = rest.piece.inner.iter().zip(&rest.from).filter(|(_, i)| from(i)).map(|(l, _)| l).collect();
        if stays.is_empty() {
            d.remove(id)?;
        } else if stays != was {
            set_geometry(d, id, PathData::new(stays.into_iter().map(subpath_of).collect()))?;
        }
    }
    let outline = &rest.piece.outline;
    let mut gone = vec![];
    let mut grain = None;
    for (id, middle) in &found.others {
        let Some(n) = d.node(*id) else { continue };
        if bridge::is_notch(n) {
            let at = marks::line_of(d, *id).and_then(|l| l.nodes.first().map(|n| n.p));
            if let Some(at) = at.filter(|p| outline.nearest(*p).is_none_or(|n| n.distance > ON)) {
                gone.push(at);
                d.remove(*id)?;
            }
        } else if bridge::is_grain(n) && inside(&rest.corner.to_path(), *middle) {
            grain = Some(down_of(d, found));
            d.remove(*id)?;
        }
    }
    set_geometry(d, found.outline, PathData::single(subpath_of(outline)))?;
    if let Some(given) = given_for(found, outline, &rest.segments) {
        allowance::renew(d, found.outline, found.cutting, outline, &given)?;
    } else {
        marks::renew(d, found.outline, outline, None)?;
    }
    if let Some(grain) = grain {
        let whole = Part { what: What::Cloth, outline: outline.clone(), lines: vec![], grain };
        if let Some(at) = whole.grain_at() {
            marks::add_grain(d, found.outline, outline, at, grain)?;
        }
    }
    Ok(gone)
}

/// A notch that went with the corner, on the large bag. Beyond a dart that was closed there it is
/// somewhere else, and is left out.
pub(super) fn on_bag(d: &mut Document, bag: NodeId, outline: &Line, at: Point) -> Result<()> {
    if outline.nearest(at).is_some_and(|n| n.distance < ON) {
        marks::add_notch(d, bag, outline, None, at)?;
    }
    Ok(())
}
