//! Opening a piece along lines that run over it from edge to edge.

use std::collections::BTreeMap;

use craft_geom::{Affine, PathData, Point};
use schnitt_kern::allowance::keep;
use schnitt_kern::spread::{self, Opening, Spread, SpreadLine};
use schnitt_kern::{InnerPart, measure};
use serde_json::{Value, json};
use vectorcraft_doc::{Document, NodeId, Scaling};
use vectorcraft_tools::schnitt::bridge::{Found, PT_PER_CM, subpath_of, to_cm};

use super::super::draw2::set_geometry;
use super::super::{CommandSpec, bad, cmd, finite_numbers, has_doc, number_or, switch_or};
use super::{allowance, piece, point, write_lines};
use crate::{Result, Session};

const COMMAND: &str = "schnitt.spread";

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "schnitt.spread",
        "Spread Piece",
        [],
        None,
        "{id: the outline of a pattern piece, lines: [{start: [x, y] pt, end: [x, y] pt (both on its edge), atStart?: cm=0, atEnd?: cm=0 (how far the parts come apart at each end, straight across; 0 is the point they turn around, less than 0 overlaps)}], hold?: [x, y] pt on the part that stays (the largest by default), round?: bool=true (the edge runs across the gaps as a curve), reach?: pt=1.5 (how far the ends may be off the edge)} opens the piece along all lines at once. No part changes its shape; lines and objects on the piece go with the part they lie on → {id, area: cm², was: cm²}",
        has_doc,
        run
    )]
}

fn openings(p: &Value) -> Result<Vec<Opening>> {
    let all = p.get("lines").and_then(Value::as_array).filter(|a| !a.is_empty()).ok_or_else(|| bad(COMMAND, "`lines` must be lines to open"))?;
    let one = |v: &Value| {
        let at = |key: &str| point(v, key, COMMAND).map(to_cm);
        Ok(Opening {
            start: at("start")?,
            end: at("end")?,
            at_start: number_or(v, "atStart", 0.0, COMMAND)?,
            at_end: number_or(v, "atEnd", 0.0, COMMAND)?,
        })
    };
    all.iter().map(one).collect()
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let found = piece(s, p, COMMAND)?;
    if !s.doc()?.doc.is_editable(found.outline) {
        return Err(bad(COMMAND, "the piece is locked or hidden"));
    }
    let openings = openings(p)?;
    let hold = p.get("hold").filter(|v| !v.is_null());
    let hold =
        hold.map(|v| finite_numbers::<2>(v).map(|[x, y]| to_cm(Point::new(x, y))).ok_or_else(|| bad(COMMAND, "`hold` must be a point [x, y]")));
    let reach = number_or(p, "reach", 1.5, COMMAND)?.clamp(0.0, 100.0) / PT_PER_CM;
    let round = switch_or(p, "round", true, COMMAND)?;
    let made = spread::spread(&found.piece, &openings, hold.transpose()?, round, reach).map_err(|e| bad(COMMAND, e.to_string()))?;
    let mut out = json!({ "id": found.outline.0, "area": measure::area(&made.outline), "was": measure::area(&found.piece.outline) });
    if openings.iter().all(|o| o.at_start == 0.0 && o.at_end == 0.0) {
        return Ok(out);
    }
    s.edit("Spread Piece", |d, sel| {
        for id in write(d, &found, &made)? {
            if sel.contains(id) {
                sel.select_path_whole(id);
            }
        }
        Ok(())
    })?;
    allowance::warn(s, found.outline, &mut out);
    Ok(out)
}

/// Put `made` in place of the piece `found`. Returns the paths that changed.
fn write(d: &mut Document, found: &Found, made: &Spread) -> Result<Vec<NodeId>> {
    set_geometry(d, found.outline, PathData::single(subpath_of(&made.outline)))?;
    let mut ids = vec![found.outline];
    let mut by_path: BTreeMap<NodeId, Vec<InnerPart>> = BTreeMap::new();
    for SpreadLine { line, from, divided, .. } in &made.inner {
        if let Some((id, _)) = found.lines.get(*from) {
            by_path.entry(*id).or_default().push(InnerPart { line: line.clone(), from: Some(*from), divided: *divided, moved: true });
        }
    }
    for (id, parts) in by_path {
        ids.extend(write_lines(d, id, parts)?);
    }
    for (id, centre) in &found.others {
        let by = made.part_at(*centre).and_then(|i| made.parts.get(i)).map(|(_, by)| *by);
        if let Some(by) = by
            && let Some(n) = d.node_mut(*id)
        {
            n.transform(Affine::scale(PT_PER_CM) * by * Affine::scale(1.0 / PT_PER_CM), Scaling::default());
            ids.push(*id);
        }
    }
    if let Some(given) = &found.given {
        let given = keep::by_segment((&found.piece.outline, given), &made.outline, &made.from);
        allowance::renew(d, found.outline, found.cutting, &made.outline, &given)?;
    } else {
        super::marks::renew(d, found.outline, &made.outline, None)?;
    }
    Ok(ids)
}
