//! The points of the lines on the page: which line and which point are under the pointer, and changing
//! a point that divides its line into one that only shapes the curve, or back.

use craft_geom::Point;
use schnitt_kern::Line;
use schnitt_kern::measure::is_corner;
use schnitt_kern::points::toggled;
use schnitt_kern::shape::Place;
use serde_json::json;
use vectorcraft_doc::{Document, Node, NodeId, NodeKind};

use super::bridge::{self, PT_PER_CM, to_cm, to_pt};
use super::pick::REACH;
use crate::{Action, Overlay, ToolContext};

/// Changes a point between the two kinds.
pub const KIND_COMMAND: &str = "schnitt.pointKind";

pub(super) const POINT: [u8; 3] = [0, 120, 215];

/// A line of the page: a path and which of its parts it is.
#[derive(Clone, Debug)]
pub struct OnPage {
    pub id: NodeId,
    pub part: usize,
    pub line: Line,
}

/// The parts of path `n` in centimetres, when its points may be changed by hand: a cutting line, a mark
/// and a guide follow from something else.
pub fn lines_of(n: &Node) -> Option<Vec<Line>> {
    match &n.kind {
        NodeKind::Path { path, guide: false, clipping: false, .. } if !bridge::is_cutting_line(n) && !bridge::is_mark(n) => {
            Some(path.subpaths.iter().map(|sp| bridge::line_in(n, sp)).collect())
        }
        _ => None,
    }
}

/// Every line that can be edited and lies within `reach` of `p`, the upper ones first. Without `p` all of them.
fn lines(cx: &ToolContext, near: Option<(Point, f64)>) -> Vec<OnPage> {
    let doc: &Document = cx.doc;
    let editable = doc.editable();
    let root = crate::ordinary_isolation(doc, cx.isolation);
    let mut out = vec![];
    doc.walk(|n| {
        let there = |(p, reach): (Point, f64)| n.path_data().and_then(|d| d.control_bounds()).is_some_and(|b| b.inflate(reach, reach).contains(p));
        if !matches!(n.kind, NodeKind::Path { .. }) || !near.is_none_or(there) || !editable(n.id) || !crate::in_isolation(doc, root, n.id) {
            return;
        }
        let all = lines_of(n).into_iter().flatten().enumerate();
        out.extend(all.map(|(part, line)| OnPage { id: n.id, part, line }));
    });
    out.reverse();
    out
}

/// Every line of the page that can be edited.
pub fn all_lines(cx: &ToolContext) -> Vec<OnPage> {
    lines(cx, None)
}

/// The lines that can be edited and may come within `reach` (pt) of `p`.
pub(super) fn lines_near(cx: &ToolContext, p: Point, reach: f64) -> Vec<OnPage> {
    lines(cx, Some((p, reach)))
}

/// The line under `p`, and the place on it.
pub fn line_at(cx: &ToolContext, p: Point) -> Option<(OnPage, Place)> {
    let reach = cx.tol(REACH);
    let mut best: Option<(OnPage, Place)> = None;
    for l in lines(cx, Some((p, reach))) {
        let Some(at) = l.line.nearest(to_cm(p)).filter(|at| at.distance * PT_PER_CM <= reach) else { continue };
        if best.as_ref().is_none_or(|(_, b)| at.distance < b.distance - 1e-9) {
            best = Some((l, at));
        }
    }
    best
}

/// The points under `p`, the nearest first: a line of the page and which of its points it is.
pub fn points_at(cx: &ToolContext, p: Point) -> Vec<(OnPage, usize)> {
    let reach = cx.tol(REACH);
    let mut out: Vec<(f64, OnPage, usize)> = vec![];
    for l in lines(cx, Some((p, reach))) {
        let far = l.line.nodes.iter().enumerate().map(|(i, n)| (to_pt(n.p).distance(p), i));
        if let Some((d, i)) = far.min_by(|a, b| a.0.total_cmp(&b.0)).filter(|f| f.0 <= reach) {
            out.push((d, l, i));
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.into_iter().map(|(_, l, i)| (l, i)).collect()
}

/// The secondary button on a point: it changes its kind. None where there is no point.
pub fn change_kind(cx: &ToolContext, p: Point) -> Option<Vec<Action>> {
    let all = points_at(cx, p);
    // Where lines meet, the one that can run through.
    let can = all.iter().find(|(l, i)| toggled(&l.line, *i).is_ok());
    let (l, i) = can.or_else(|| all.first())?;
    let at = to_pt(l.line.nodes.get(*i)?.p);
    Some(match toggled(&l.line, *i) {
        Ok(_) => vec![Action::Exec(KIND_COMMAND.into(), json!({ "id": l.id.0, "at": [at.x, at.y] })), Action::Status(String::new())],
        Err(e) => vec![Action::Status(e.to_string())],
    })
}

/// The points of `line`: a square for each that divides it, a circle for each that shapes it.
pub(super) fn marks(line: &Line) -> impl Iterator<Item = Overlay> + '_ {
    line.nodes.iter().enumerate().map(|(i, n)| {
        let p = to_pt(n.p);
        if is_corner(line, i) {
            Overlay::Anchor { p, color: POINT, filled: true, size: 6.0 }
        } else {
            Overlay::CurvePoint { p, color: POINT, filled: false, size: 7.0 }
        }
    })
}
