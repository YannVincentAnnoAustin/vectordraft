//! Whole pieces from half ones.

use std::collections::BTreeMap;

use craft_geom::{Affine, PathData};
use schnitt_kern::allowance::keep;
use schnitt_kern::unfold::{Unfolded, unfold};
use schnitt_kern::{InnerPart, Line, measure};
use serde_json::{Value, json};
use vectorcraft_doc::{Document, NodeId};
use vectorcraft_tools::schnitt::bridge::{self, Found, PT_PER_CM, subpath_of};

use super::super::draw2::set_geometry;
use super::super::{CommandSpec, bad, cmd, has_doc};
use super::{add_line, allowance, piece, room, write_lines};
use crate::{EngineError, Result, Session};

const UNFOLD: &str = "schnitt.unfold";
/// A line this near to the fold lies on it (cm).
const ON_FOLD: f64 = 0.01;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "schnitt.unfold",
        "Unfold Piece",
        [],
        None,
        "{id: the outline of a pattern piece, seam: the number of a straight seam in schnitt.measure's `seams`, from 0} mirrors the half piece at this seam, which lies on the fold, and makes one whole piece of both halves. The fold stays as a line down the middle; lines that end on it go on beyond, other lines and notches come twice. The piece moves off others it would lie on, and the artboard grows with it → {id, area: cm²}",
        has_doc,
        run
    )]
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let found = piece(s, p, UNFOLD)?;
    if !s.doc()?.doc.is_editable(found.outline) {
        return Err(bad(UNFOLD, "the piece is locked or hidden"));
    }
    let seam = p.get("seam").and_then(Value::as_u64).and_then(|i| usize::try_from(i).ok());
    let seam = seam.filter(|i| *i < measure::seams(&found.piece.outline).len());
    let seam = seam.ok_or_else(|| bad(UNFOLD, "`seam` is not the number of a seam of this piece"))?;
    let made = unfold(&found.piece, seam).map_err(|e| bad(UNFOLD, e.to_string()))?;
    let area = measure::area(&made.piece.outline);
    s.edit("Unfold Piece", |d, sel| {
        let before = room::skin(&found.piece.outline, found.given.as_deref());
        for id in write(d, &found, &made)? {
            if sel.contains(id) {
                sel.select_path_whole(id);
            }
        }
        centre_line(d, &found, &made)?;
        room::settle(d, found.outline, &before)?;
        Ok(())
    })?;
    let mut out = json!({ "id": found.outline.0, "area": area });
    allowance::warn(s, found.outline, &mut out);
    Ok(out)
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
fn write(d: &mut Document, found: &Found, made: &Unfolded) -> Result<Vec<NodeId>> {
    let mut ids = vec![found.outline];
    set_geometry(d, found.outline, PathData::single(subpath_of(&made.piece.outline)))?;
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
