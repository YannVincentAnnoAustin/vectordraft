//! Building blocks: the welt pocket.

use craft_geom::PathData;
use craft_geom::kurbo::Shape;
use schnitt_kern::Line;
use schnitt_kern::pocket::{Measures, upright, welt_pocket};
use serde_json::{Value, json};
use std::sync::Arc;
use vectorcraft_color::Paint;
use vectorcraft_doc::{Appearance, Document, Node, NodeId};
use vectorcraft_tools::schnitt::bridge::{self, subpath_of, to_cm};

use super::super::{CommandSpec, bad, cmd, has_doc, number_or, switch_or};
use super::room::{Room, skin};
use super::{HAIR, add_node, black, piece, point};
use crate::{Result, Session};

const COMMAND: &str = "schnitt.pocket";
/// The space between the piece and what is drawn beside it (cm).
const GAP: f64 = 3.0;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "schnitt.pocket",
        "Welt Pocket",
        [],
        None,
        "{id: the outline of a pattern piece, start: [x, y] pt, where the opening begins, along: [x, y] (which way it runs), length?: cm=14, welt?: cm=0.5 (how wide each welt shows), depth?: cm=16 (of the bag), beyond?: cm=2 (how far bag and strip reach past the opening), strip?: cm=5 (the width a welt is cut), flip?: bool (the bag on the other side), pieces?: bool=true (the bag and the strip beside the piece, to be cut)} draws a welt pocket on the piece → {ids: [the welts with the opening, the bag, and the pieces beside]}",
        has_doc,
        run
    )]
}

/// A path through `lines` in the document's own black, `width` pt wide.
pub(super) fn drawn(d: &mut Document, lines: &[Line], name: &str, width: f64) -> Node {
    let id = d.alloc_id();
    let path = PathData::new(lines.iter().map(subpath_of).collect());
    let mut n = Node::path(id, path, Appearance::basic(Paint::None, black(), width));
    n.name = Some(name.into());
    n
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let found = piece(s, p, COMMAND)?;
    if !s.doc()?.doc.is_editable(found.outline) {
        return Err(bad(COMMAND, "the piece is locked or hidden"));
    }
    let start = to_cm(point(p, "start", COMMAND)?);
    let along = point(p, "along", COMMAND)?.to_vec2();
    let usual = Measures::default();
    let cm = |key: &str, default: f64| number_or(p, key, default, COMMAND);
    let m = Measures {
        length: cm("length", usual.length)?,
        welt: cm("welt", usual.welt)?,
        depth: cm("depth", usual.depth)?,
        beyond: cm("beyond", usual.beyond)?,
        strip: cm("strip", usual.strip)?,
    };
    let made = welt_pocket(start, along, switch_or(p, "flip", false, COMMAND)?, &m).map_err(|e| bad(COMMAND, e.to_string()))?;
    let beside = switch_or(p, "pieces", true, COMMAND)?;
    let bounds = found.piece.outline.to_path().bounding_box();
    let parent = s.doc()?.target_parent()?;
    let ids = s.edit("Welt Pocket", |d, sel| {
        let mut bag = drawn(d, std::slice::from_ref(&made.bag), "Taschenbeutel", HAIR);
        bridge::set_data(&mut bag, bridge::INNER, Some("1".into()));
        let mut lines = vec![made.welts.clone()];
        lines.extend(made.opening.iter().cloned());
        let welts = drawn(d, &lines, "Paspeltasche", HAIR);
        let mut ids: Vec<NodeId> = vec![add_node(d, found.outline, welts)?, add_node(d, found.outline, bag)?];
        if beside {
            let mut room = Room::beside(d, found.outline, &found.piece.outline);
            room.add(&skin(&found.piece.outline, found.given.as_deref()));
            let mut around = bounds;
            for (line, name) in [(upright(&made.bag, along), "Taschenbeutel"), (made.strip.clone(), "Paspelstreifen")] {
                let mut sides = Room::sides(&line, around, GAP);
                // The strip goes below the bag, if there is room.
                if ids.len() > 2 {
                    sides.swap(0, 1);
                }
                let own = line.turned(craft_geom::Affine::translate(room.place(&line, &sides)));
                around = own.to_path().bounding_box();
                let line = own;
                room.add(&line);
                room.grow(d, &line);
                let outline = drawn(d, &[line], "Umriss", 1.0);
                let id = d.alloc_id();
                let mut group = Node::group(id, vec![Arc::new(outline)]);
                group.name = Some(name.into());
                ids.push(d.insert(parent, usize::MAX, group)?);
            }
        }
        sel.clear();
        Ok(ids)
    })?;
    debug_assert!(s.doc().is_ok_and(|st| bridge::piece_of(&st.doc, found.outline).is_some()));
    Ok(json!({ "ids": ids.iter().map(|i| i.0).collect::<Vec<_>>() }))
}
