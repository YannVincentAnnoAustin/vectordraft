//! Seams under the pointer: what the tools that work on whole seams share.

use craft_geom::Point;
use craft_geom::kurbo::{Affine, BezPath, ParamCurve, ParamCurveArclen};
use schnitt_kern::Line;
use schnitt_kern::allowance::keep::holds;
use schnitt_kern::measure::{Seam, seams, segment_length};
use vectorcraft_doc::{Document, NodeId, NodeKind};

use super::bridge::{self, Found, PT_PER_CM, to_cm};
use crate::ToolContext;

/// How near the pointer must be to a seam (screen pixels).
pub const REACH: f64 = 8.0;
/// How near the pointer must be to a drawn line (screen pixels).
pub const LINE_REACH: f64 = 6.0;

/// A seam of a piece.
#[derive(Clone, Debug)]
pub struct AtSeam {
    pub found: Found,
    /// Its number in [`seams`].
    pub index: usize,
    /// The segment of the outline under the pointer.
    pub seg: usize,
    /// The pointer is nearer to its end than to its start.
    pub at_end: bool,
    /// How far the pointer's place on the seam is from that end, along the seam (cm).
    pub from_end: f64,
}

/// The pieces that `p` is on or near.
pub fn pieces_at(cx: &ToolContext, p: Point) -> impl Iterator<Item = Found> {
    let reach = cx.tol(REACH);
    let near = move |id: &NodeId| {
        let bounds = cx.doc.node(*id).and_then(|n| n.path_data()).and_then(|d| d.control_bounds());
        bounds.is_some_and(|b| b.inflate(reach, reach).contains(p))
    };
    bridge::outlines(cx.doc, cx.isolation).into_iter().filter(near).filter_map(|id| bridge::piece_of(cx.doc, id))
}

/// The drawn lines under the pointer, open paths in one part, the nearest first.
pub fn lines_at(cx: &ToolContext, p: Point) -> Vec<(NodeId, Line)> {
    lines_near(cx.doc, cx.isolation, p, cx.tol(LINE_REACH))
}

/// The drawn lines within `reach` of `p` (pt) that can be edited, the nearest first.
pub fn lines_near(doc: &Document, isolation: Option<NodeId>, p: Point, reach: f64) -> Vec<(NodeId, Line)> {
    let at = to_cm(p);
    let mut open: Vec<(f64, NodeId, Line)> = vec![];
    let editable = doc.editable();
    let root = crate::ordinary_isolation(doc, isolation);
    doc.walk(|n| {
        let NodeKind::Path { path, guide: false, clipping: false, .. } = &n.kind else { return };
        let [only] = path.subpaths.as_slice() else { return };
        if only.closed || !path.control_bounds().is_some_and(|b| b.inflate(reach, reach).contains(p)) {
            return;
        }
        let line = bridge::line_in(n, only);
        if let Some(d) = line.nearest(at).map(|q| q.distance).filter(|d| *d * PT_PER_CM <= reach)
            && editable(n.id)
            && crate::in_isolation(doc, root, n.id)
        {
            open.push((d, n.id, line));
        }
    });
    open.sort_by(|a, b| a.0.total_cmp(&b.0));
    open.into_iter().map(|(_, id, line)| (id, line)).collect()
}

/// The seam under the pointer, the nearest of all pieces.
pub fn seam_at(cx: &ToolContext, p: Point) -> Option<AtSeam> {
    let at = to_cm(p);
    let near = |f: Found| f.piece.outline.nearest(at).map(|n| (n, f));
    let (place, found) = pieces_at(cx, p).filter_map(near).min_by(|a, b| a.0.distance.total_cmp(&b.0.distance))?;
    if place.distance * PT_PER_CM > cx.tol(REACH) {
        return None;
    }
    let outline = &found.piece.outline;
    let all = seams(outline);
    let index = all.iter().position(|s| holds(outline, s, place.seg))?;
    let seam = all.get(index)?;
    let n = outline.nodes.len();
    let before: f64 = (0..(place.seg + n - seam.from) % n).map(|k| segment_length(outline, (seam.from + k) % n)).sum();
    let into = outline.into_segment(&place);
    let at_end = 2.0 * (before + into) >= seam.length;
    let from_end = if at_end { (seam.length - before - into).max(0.0) } else { before + into };
    Some(AtSeam { found, index, seg: place.seg, at_end, from_end })
}

/// The path along `seam` on the page (pt).
pub fn path_of(outline: &Line, seam: &Seam) -> BezPath {
    let mut path = BezPath::new();
    let n = outline.nodes.len().max(1);
    let count = if seam.to > seam.from { seam.to - seam.from } else { seam.to + n - seam.from };
    for (k, s) in (0..count).filter_map(|k| outline.segment((seam.from + k) % n)).enumerate() {
        if k == 0 {
            path.move_to(s.p0);
        }
        path.curve_to(s.p1, s.p2, s.p3);
    }
    Affine::scale(PT_PER_CM) * path
}

/// The middle of the seam on the page, where its label stands (pt).
pub fn middle_of(outline: &Line, seam: &Seam) -> Point {
    place_on(outline, seam, 0.5 * seam.length)
}

/// The place on the page that is `cm` along the seam from its start (pt).
pub fn place_on(outline: &Line, seam: &Seam, cm: f64) -> Point {
    use craft_geom::kurbo::PathSeg;
    let path = path_of(outline, seam);
    let mut left = cm.max(0.0) * PT_PER_CM;
    for s in path.segments() {
        let l = s.arclen(1e-5);
        if left <= l {
            return match s {
                PathSeg::Line(l2) => l2.eval(left / l.max(1e-9)),
                s => s.eval(s.inv_arclen(left, 1e-5)),
            };
        }
        left -= l;
    }
    super::bridge::to_pt(seam.end)
}
