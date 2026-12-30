//! Whole pieces from half ones.

use std::collections::BTreeMap;

use craft_geom::{Affine, PathData, Rect};
use schnitt_kern::allowance::keep;
use schnitt_kern::overlap::overlaps_itself;
use schnitt_kern::unfold::{Unfolded, stretch_at, unfold, unfold_at};
use schnitt_kern::{InnerPart, Line, measure};
use serde_json::{Value, json};
use vectorcraft_doc::{Document, NodeId};
use vectorcraft_tools::schnitt::bridge::{self, Found, PT_PER_CM, subpath_of, to_cm};

use super::super::{CommandSpec, bad, cmd, has_doc};
use super::{add_line, allowance, piece, point, room, set_geometry, write_lines};
use crate::{EngineError, Result, Session};

const UNFOLD: &str = "schnitt.unfold";
/// A line this near to the fold lies on it (cm).
const ON_FOLD: f64 = 0.01;
/// How far beside the edge a place that names a stretch of it may be (cm).
const NEAR: f64 = 0.5;
/// What is said when the halves lie on each other: it is allowed, and corrected by hand.
const DOUBLED: &str =
    "The two halves lie on each other where the edge is marked red. Correct the outline there. Only then can a seam allowance be drawn";

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "schnitt.unfold",
        "Unfold Piece",
        [],
        None,
        "{id: the outline of a pattern piece, seam?: the number of a straight seam in schnitt.measure's `seams` (from 0), at?: [x, y] pt on an edge that bends (`seam` may be left out then: the straight stretch there, up to where the edge bends, is the fold, and the rest of the edge stays an edge of both halves)} mirrors the half piece at this seam, which lies on the fold, and makes one whole piece of both halves. The fold stays as a line down the middle; lines that end on it go on beyond, other lines and notches come twice. The piece moves off others it would lie on, and the artboard grows with it. Where the piece lies beyond the fold the halves lie on each other, to be corrected by hand; that place is marked until then → {id, area: cm², fold: [[x, y], [x, y]] pt as it was clicked, overlap: [x0, y0, x1, y1] pt around where the halves lie on each other, or null, bounds?: [x0, y0, x1, y1] pt around the piece when it had to move, warning?}",
        has_doc,
        run
    )]
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let found = piece(s, p, UNFOLD)?;
    if !s.doc()?.doc.is_editable(found.outline) {
        return Err(bad(UNFOLD, "the piece is locked or hidden"));
    }
    let made = match p.get("at").filter(|v| !v.is_null()) {
        Some(_) => {
            let outline = &found.piece.outline;
            let place = outline.nearest(to_cm(point(p, "at", UNFOLD)?)).filter(|n| n.distance < NEAR);
            let seg = place.ok_or_else(|| bad(UNFOLD, "`at` is not on the edge of this piece"))?.seg;
            stretch_at(outline, seg).and_then(|fold| unfold_at(&found.piece, &fold))
        }
        None => unfold(&found.piece, seam_of(&found, p)?),
    };
    let made = made.map_err(|e| bad(UNFOLD, e.to_string()))?;
    let area = measure::area(&made.piece.outline);
    let stays = s.makes_steps();
    let moved = s.edit("Unfold Piece", |d, sel| {
        let before = room::skin(&found.piece.outline, found.given.as_deref());
        for id in write(d, &found, &made)? {
            if sel.contains(id) {
                sel.select_path_whole(id);
            }
        }
        centre_line(d, &found, &made)?;
        room::settle(d, found.outline, &before, stays)
    })?;
    let fold = [made.fold.0, made.fold.1].map(|p| [p.x * PT_PER_CM, p.y * PT_PER_CM]);
    let mut out = json!({ "id": found.outline.0, "area": area, "fold": fold, "overlap": null });
    if moved {
        room::show(&s.doc()?.doc, [found.outline], &mut out);
    }
    allowance::warn(s, found.outline, &mut out);
    let rows = s.doc()?.doc.node(found.outline).map(bridge::doubled).unwrap_or_default();
    if let Some(around) = rows.iter().flatten().map(|p| Rect::from_points(*p, *p)).reduce(|a, b| a.union(b)) {
        out["overlap"] = json!([around.x0, around.y0, around.x1, around.y1]);
        out["warning"] = json!(DOUBLED);
    }
    Ok(out)
}

/// The number of the seam that `p` names.
fn seam_of(found: &Found, p: &Value) -> Result<usize> {
    let seam = p.get("seam").and_then(Value::as_u64).and_then(|i| usize::try_from(i).ok());
    let seam = seam.filter(|i| *i < measure::seams(&found.piece.outline).len());
    seam.ok_or_else(|| bad(UNFOLD, "`seam` is not the number of a seam of this piece"))
}

/// The fold stays as a line down the middle of the whole piece, unless one was drawn there.
fn centre_line(d: &mut Document, found: &Found, made: &Unfolded) -> Result<()> {
    let line = Line::polyline([made.fold.0, made.fold.1]);
    let on = |n: &schnitt_kern::Node| line.nearest(n.p).is_some_and(|q| q.distance < ON_FOLD);
    let long = measure::length(&line) - ON_FOLD;
    if made.piece.inner.iter().any(|l| l.nodes.iter().all(on) && measure::length(l) > long) {
        return Ok(());
    }
    let id = add_line(d, found.outline, &line, "Mitte")?;
    if let Some(n) = d.node_mut(id) {
        bridge::set_data(n, bridge::GIVEN, None);
    }
    Ok(())
}

/// Put `made` in place of the piece `found`. Returns the paths that changed.
pub(super) fn write(d: &mut Document, found: &Found, made: &Unfolded) -> Result<Vec<NodeId>> {
    let mut ids = vec![found.outline];
    set_geometry(d, found.outline, PathData::single(subpath_of(&made.piece.outline)))?;
    // Noted before the allowance is drawn, which leaves such a piece without a cutting line.
    let doubled = overlaps_itself(&made.piece.outline);
    if let Some(n) = d.node_mut(found.outline) {
        bridge::set_data(n, bridge::DOUBLED, doubled.then(|| "1".into()));
    }
    let mut by_path: BTreeMap<NodeId, Vec<InnerPart>> = BTreeMap::new();
    for (line, from) in made.piece.inner.iter().zip(&made.from) {
        if let Some((id, _)) = found.lines.get(*from) {
            // One that comes twice becomes two paths.
            let divided = made.from.iter().filter(|f| *f == from).count() > 1;
            by_path.entry(*id).or_default().push(InnerPart { line: line.clone(), from: Some(*from), divided, moved: true });
        }
    }
    for (id, parts) in by_path {
        ids.extend(write_lines(d, id, parts)?);
    }
    let by = Affine::scale(PT_PER_CM) * made.by * Affine::scale(1.0 / PT_PER_CM);
    for (id, _) in &found.others {
        let Some(old) = d.node(*id).filter(|n| bridge::is_notch(n)).cloned() else { continue };
        let Some(path) = old.path_data() else { continue };
        let mut path = path.clone();
        path.transform(by);
        let mirrored = super::sibling_with(d, *id, path)?;
        let (parent, at, _) = d.position(*id).ok_or(EngineError::NoNode(*id))?;
        ids.push(d.insert(parent, at + 1, mirrored)?);
    }
    if let Some(given) = &found.given {
        let given = keep::by_segment((&found.piece.outline, given), &made.piece.outline, &made.segments);
        allowance::renew(d, found.outline, found.cutting, &made.piece.outline, &given)?;
    } else {
        super::marks::renew(d, found.outline, &made.piece.outline, None)?;
    }
    Ok(ids)
}
