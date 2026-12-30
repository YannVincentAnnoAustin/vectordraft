//! Facings and the button stand.

use craft_geom::kurbo::Shape;
use craft_geom::{Affine, PathData};
use schnitt_kern::allowance::keep;
use schnitt_kern::facing::{Facing, facing};
use schnitt_kern::placket::{Measures, placket};
use schnitt_kern::{Line, measure};
use serde_json::{Value, json};
use std::sync::Arc;
use vectorcraft_doc::{Document, Node, NodeId, Scaling};
use vectorcraft_tools::schnitt::bridge::{self, Found, PT_PER_CM, subpath_of};

use super::super::{CommandSpec, bad, cmd, has_doc, number_or, switch_or};
use super::pocket::drawn;
use super::room::{Room, settle, show, skin};
use super::{HAIR, add_node, allowance, marks, piece, set_geometry};
use crate::{Result, Session};

const PLACKET: &str = "schnitt.placket";
const FACING: &str = "schnitt.facing";
/// How a facing is called in the document.
const NAME: &str = "Beleg";

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "schnitt.placket",
            "Button Stand",
            [],
            None,
            "{id: the outline of a pattern piece, seam: the number of its centre front (a straight seam) in schnitt.measure's `seams` (from 0), overlap?: cm=1.5 (how far the piece goes on past it), facing?: cm=7 (the facing's width from the centre front; 0 for none), shoulder?: cm=2 (how much of the shoulder it takes; 0 for none), attached?: bool=true (the facing is cut in one with the piece, mirrored at the fold; else it is a piece of its own beside), buttons?: number=5, first?: cm=1.5 (from the upper end to the first button), spacing?: cm=8, hole?: cm=2 (a buttonhole's length; 0 for none)} gives the piece a button stand → {id, buttons: how many have room, facing?: the outline of the facing beside, bounds?: [x0, y0, x1, y1] pt around both when there is a facing or the piece had to move}",
            has_doc,
            stand
        ),
        cmd!(
            "schnitt.facing",
            "Facing",
            [],
            None,
            "{id: the outline of a pattern piece, seam: the number of a seam in schnitt.measure's `seams` (from 0), width: cm} copies the strip along this seam, as wide everywhere, as a piece of its own beside the draft; a dart it runs over counts as closed. The piece stays as it is → {id: the group, outline, bounds?: [x0, y0, x1, y1] pt around both pieces}",
            has_doc,
            strip
        ),
    ]
}

fn seam_of(p: &Value, found: &Found, c: &str) -> Result<usize> {
    let seam = p.get("seam").and_then(Value::as_u64).and_then(|i| usize::try_from(i).ok());
    let seam = seam.filter(|i| *i < measure::seams(&found.piece.outline).len());
    seam.ok_or_else(|| bad(c, "`seam` is not the number of a seam of this piece"))
}

/// What the seams of `found` were given, for those of `new`, whose segments come from these.
pub(super) fn given_for(found: &Found, new: &Line, segments: &[Option<usize>]) -> Option<Vec<keep::Given>> {
    let from: Vec<usize> = segments.iter().map(|s| s.unwrap_or(usize::MAX)).collect();
    found.given.as_ref().map(|given| keep::by_segment((&found.piece.outline, given), new, &from))
}

/// Put the facing `made` of the piece `found` beside the draft. Returns the group and the outline.
fn beside(d: &mut Document, found: &Found, made: &Facing, parent: Option<NodeId>) -> Result<(NodeId, NodeId)> {
    let given = given_for(found, &made.piece.outline, &made.segments);
    let names = made.from.iter().map(|from| {
        let name = found.lines.get(*from).and_then(|(id, _)| d.node(*id)).and_then(|n| n.name.as_deref().map(str::to_owned));
        name.unwrap_or_else(|| "Hilfslinie".into())
    });
    let names: Vec<String> = names.collect();
    let lines: Vec<(&Line, &str)> = made.piece.inner.iter().zip(names.iter().map(String::as_str)).collect();
    part_beside(d, found, New { outline: &made.piece.outline, lines: &lines, given, name: NAME }, parent, |_, _| Ok(()))
}

/// A part to be put beside the one it belongs to.
pub(super) struct New<'a> {
    pub outline: &'a Line,
    pub lines: &'a [(&'a Line, &'a str)],
    pub given: Option<Vec<keep::Given>>,
    pub name: &'a str,
}

/// Between a piece and the parts beside it (cm).
const GAP: f64 = 3.0;

/// Put `new`, which lies on the piece `found`, beside that piece on its artboard, once `marked` drew its marks. Returns the
/// group and the outline.
pub(super) fn part_beside(
    d: &mut Document,
    found: &Found,
    new: New<'_>,
    parent: Option<NodeId>,
    marked: impl FnOnce(&mut Document, NodeId) -> Result<()>,
) -> Result<(NodeId, NodeId)> {
    // The piece as it is now, perhaps moved.
    let now = bridge::piece_of(d, found.outline);
    let own = now.map_or_else(|| found.piece.outline.clone(), |f| skin(&f.piece.outline, f.given.as_deref()));
    let mut room = Room::beside(d, found.outline, &own);
    room.add(&own);
    let outer = skin(new.outline, new.given.as_deref());
    let by = room.place(&outer, &Room::sides(&outer, own.to_path().bounding_box(), GAP));
    let outline = drawn(d, std::slice::from_ref(new.outline), "Umriss", 1.0);
    let at = outline.id;
    let mut children = vec![Arc::new(outline)];
    for (line, name) in new.lines {
        children.push(Arc::new(drawn(d, std::slice::from_ref(*line), name, HAIR)));
    }
    let id = d.alloc_id();
    let mut group = Node::group(id, children);
    group.name = Some(new.name.into());
    d.insert(parent, usize::MAX, group)?;
    if let Some(given) = &new.given {
        allowance::renew(d, at, None, new.outline, given)?;
    }
    marked(d, at)?;
    if let Some(group) = d.node_mut(id) {
        group.transform(Affine::translate(by * PT_PER_CM), Scaling::default());
    }
    room.grow(d, &outer.turned(Affine::translate(by)));
    Ok((id, at))
}

fn stand(s: &mut Session, p: &Value) -> Result<Value> {
    let found = piece(s, p, PLACKET)?;
    if !s.doc()?.doc.is_editable(found.outline) {
        return Err(bad(PLACKET, "the piece is locked or hidden"));
    }
    let seam = seam_of(p, &found, PLACKET)?;
    let usual = Measures::default();
    let cm = |key: &str, default: f64| {
        let v = number_or(p, key, default, PLACKET)?;
        if (0.0..=200.0).contains(&v) { Ok(v) } else { Err(bad(PLACKET, format!("`{key}` must be from 0 to 200 cm"))) }
    };
    let buttons = p.get("buttons").filter(|v| !v.is_null()).map_or(Some(usual.buttons), |v| v.as_u64().and_then(|n| usize::try_from(n).ok()));
    let m = Measures {
        overlap: cm("overlap", usual.overlap)?,
        facing: cm("facing", usual.facing)?,
        shoulder: cm("shoulder", usual.shoulder)?,
        attached: switch_or(p, "attached", usual.attached, PLACKET)?,
        buttons: buttons.filter(|n| *n <= 100).ok_or_else(|| bad(PLACKET, "`buttons` must be a number from 0 to 100"))?,
        first: cm("first", usual.first)?,
        spacing: cm("spacing", usual.spacing)?,
        hole: cm("hole", usual.hole)?,
    };
    let made = placket(&found.piece, seam, &m).map_err(|e| bad(PLACKET, e.to_string()))?;
    let parent = s.doc()?.target_parent()?;
    let stays = s.makes_steps();
    let (moved, facing) = s.edit("Button Stand", |d, sel| {
        set_geometry(d, found.outline, PathData::single(subpath_of(&made.outline)))?;
        let mut lines = vec![(vec![made.centre.clone()], "Vordere Mitte")];
        lines.extend(made.fold.clone().map(|fold| (vec![fold], "Umbruch")));
        for (all, name) in [(&made.crosses, "Knöpfe"), (&made.holes, "Knopflöcher")] {
            if !all.is_empty() {
                lines.push((all.clone(), name));
            }
        }
        for (all, name) in lines.iter().rev() {
            let n = drawn(d, all, name, HAIR);
            add_node(d, found.outline, n)?;
        }
        if let Some(given) = given_for(&found, &made.outline, &made.segments) {
            allowance::renew(d, found.outline, found.cutting, &made.outline, &given)?;
        } else {
            marks::renew(d, found.outline, &made.outline, None)?;
        }
        if sel.contains(found.outline) {
            sel.select_path_whole(found.outline);
        }
        let moved = settle(d, found.outline, &skin(&found.piece.outline, found.given.as_deref()), stays)?;
        Ok((moved, made.facing.as_ref().map(|f| beside(d, &found, f, parent)).transpose()?))
    })?;
    let mut out = json!({ "id": found.outline.0, "buttons": made.crosses.len() / 2 });
    if let Some((_, outline)) = facing {
        out["facing"] = json!(outline.0);
    }
    if moved || facing.is_some() {
        show(&s.doc()?.doc, facing.map(|f| f.1).into_iter().chain([found.outline]), &mut out);
    }
    allowance::warn(s, found.outline, &mut out);
    if made.crosses.len() / 2 < m.buttons && out.get("warning").is_none() {
        out["warning"] = json!("Not all buttons have room");
    }
    Ok(out)
}

fn strip(s: &mut Session, p: &Value) -> Result<Value> {
    let found = piece(s, p, FACING)?;
    let seam = seam_of(p, &found, FACING)?;
    let width = number_or(p, "width", f64::NAN, FACING)?;
    let made = facing(&found.piece, seam, width).map_err(|e| bad(FACING, e.to_string()))?;
    let parent = s.doc()?.target_parent()?;
    let (id, outline) = s.edit("Facing", |d, sel| {
        let made = beside(d, &found, &made, parent)?;
        sel.set([made.0]);
        Ok(made)
    })?;
    let mut out = json!({ "id": id.0, "outline": outline.0 });
    show(&s.doc()?.doc, [found.outline, outline], &mut out);
    Ok(out)
}
