//! Whole pieces from half ones, and the text on a piece.

use std::collections::BTreeMap;

use craft_geom::{Affine, PathData, Point};
use schnitt_kern::allowance::keep;
use schnitt_kern::unfold::{Unfolded, unfold};
use schnitt_kern::{InnerPart, measure};
use serde_json::{Value, json};
use vectorcraft_doc::{Appearance, Document, Node, NodeId, NodeKind, Scaling, TextObject};
use vectorcraft_tools::schnitt::bridge::{self, Found, PT_PER_CM, subpath_of};

use super::super::create::new_type_style;
use super::super::draw2::set_geometry;
use super::super::{CommandSpec, bad, cmd, has_doc, number_or, str_param};
use super::{allowance, piece, point, write_lines};
use crate::{EngineError, Result, Session};

const UNFOLD: &str = "schnitt.unfold";
const LABEL: &str = "schnitt.label";
/// The size of the text on a piece (pt).
const SIZE: f64 = 24.0;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "schnitt.unfold",
            "Unfold Piece",
            [],
            None,
            "{id: the outline of a pattern piece, seam: the number of a straight seam in schnitt.measure's `seams`, from 0} mirrors the half piece at this seam, which lies on the fold, and makes one whole piece of both halves. Lines that end on the fold go on beyond it, other lines and notches come twice → {id, area: cm²}",
            has_doc,
            run
        ),
        cmd!(
            "schnitt.label",
            "Label Piece",
            [],
            None,
            "{id: the outline of a pattern piece, at: [x, y] pt, where the text's middle goes, text: its lines (the first one names the piece too), size?: pt=24} writes on the piece, in place of the label it had. The label goes along with the piece → {id: the text}",
            has_doc,
            label
        ),
    ]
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
        for id in write(d, &found, &made)? {
            if sel.contains(id) {
                sel.select_path_whole(id);
            }
        }
        Ok(())
    })?;
    let mut out = json!({ "id": found.outline.0, "area": area });
    allowance::warn(s, found.outline, &mut out);
    Ok(out)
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

fn label(s: &mut Session, p: &Value) -> Result<Value> {
    let found = piece(s, p, LABEL)?;
    let st = s.doc()?;
    if !st.doc.is_editable(found.outline) {
        return Err(bad(LABEL, "the piece is locked or hidden"));
    }
    let text = str_param(p, "text").map(str::trim).filter(|t| !t.is_empty()).ok_or_else(|| bad(LABEL, "`text` must be the text to write"))?;
    let at = point(p, "at", LABEL)?;
    let size = number_or(p, "size", SIZE, LABEL)?;
    let mut object = TextObject::point(Point::ZERO, text, new_type_style(s, &json!({ "size": size }), LABEL)?);
    object.system_layout = st.doc.setup.system_layout;
    super::super::typecmd::refresh_bounds(&mut object);
    let old: Vec<NodeId> = found.others.iter().map(|(id, _)| *id).filter(|id| st.doc.node(*id).is_some_and(bridge::is_label)).collect();
    let name = text.lines().next().unwrap_or(text).to_owned();
    let id = s.edit("Label Piece", |d, sel| {
        for old in old {
            d.remove(old)?;
        }
        let id = d.alloc_id();
        let mut n = Node::new(id, NodeKind::Text(Box::new(object)));
        n.appearance = Appearance::default().into();
        let middle = n.geometric_bounds().map_or(Point::ZERO, |b| b.center());
        n.transform(Affine::translate(at - middle), Scaling::default());
        bridge::set_data(&mut n, bridge::MARK, Some(bridge::LABEL.into()));
        super::add_node(d, found.outline, n)?;
        if let Some(group) = d.parent_of(found.outline)
            && let Some(n) = d.node_mut(group)
        {
            n.name = Some(name);
        }
        sel.prune(d);
        Ok(id)
    })?;
    Ok(json!({ "id": id.0 }))
}
