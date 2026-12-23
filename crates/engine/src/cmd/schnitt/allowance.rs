//! Seam allowances in the document. What each seam is given is noted on the piece's outline; the
//! cutting line is a path of its own above it, drawn anew whenever the piece or a width changes.

use craft_geom::PathData;
use schnitt_kern::allowance::keep::{self, Given};
use schnitt_kern::allowance::{NoteKind, allowance};
use schnitt_kern::{Line, measure};
use serde_json::{Value, json};
use vectorcraft_doc::{Document, NodeId};
use vectorcraft_tools::schnitt::bridge::{self, CUTTING, GIVEN, subpath_of, to_pt};

use super::super::{CommandSpec, bad, cmd, has_doc};
use super::{add_line, piece};
use crate::{Result, Session};

const COMMAND: &str = "schnitt.allowance";
/// The name of the cutting line in the Layers panel.
const NAME: &str = "Schnittlinie";

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "schnitt.allowance",
        "Seam Allowance",
        [],
        None,
        "{id: the outline of a pattern piece, all?: cm (every seam but the legs of darts), seams?: [{seam: its number in schnitt.measure's `seams`, from 0, width: cm, hem?: bool (its allowance is folded over: both ends mirror the piece)}], remove?: bool} draws the piece's cutting line with these allowances; seams not named keep theirs, or start with 1 cm. The cutting line follows when a pattern-cutting command changes the piece, and is drawn anew by this command after other changes → {id: the cutting line, seams: [{length, width, hem}], notes: [{text, at: [x, y] pt}]}",
        has_doc,
        set
    )]
}

/// Note in `out` that the piece with outline `id` has allowances but no room for them, so that its
/// cutting line is gone.
pub(super) fn warn(s: &Session, id: NodeId, out: &mut Value) {
    let found = s.doc().ok().and_then(|st| bridge::piece_of(&st.doc, id));
    let Some(found) = found.filter(|f| f.cutting.is_none()) else { return };
    if let Some(given) = &found.given {
        let why = allowance(&found.piece.outline, &keep::plan(given)).err().map(|e| e.to_string());
        out["warning"] = json!(why.unwrap_or_else(|| "The piece has no cutting line now".into()));
    }
}

/// Draw the cutting line of the piece with outline `id` for `given`, in place of `old`, and note what
/// was given on the outline. A piece without room for its allowances keeps the note and has no
/// cutting line. Returns the line and what is worth knowing about it.
pub(super) fn renew(
    d: &mut Document,
    id: NodeId,
    old: Option<NodeId>,
    outline: &Line,
    given: &[Given],
) -> Result<Option<(NodeId, Vec<schnitt_kern::allowance::Note>)>> {
    if let Some(n) = d.node_mut(id) {
        bridge::set_data(n, GIVEN, Some(bridge::given_text(given)));
    }
    let Ok(made) = allowance(outline, &keep::plan(given)) else {
        if let Some(old) = old {
            d.remove(old)?;
        }
        super::marks::renew(d, id, outline, None)?;
        return Ok(None);
    };
    let line = match old {
        Some(old) => {
            super::set_geometry(d, old, PathData::single(subpath_of(&made.cut_line)))?;
            old
        }
        None => {
            let line = add_line(d, id, &made.cut_line, NAME)?;
            if let Some(n) = d.node_mut(line) {
                bridge::set_data(n, GIVEN, None);
                bridge::set_data(n, CUTTING, Some("1".into()));
            }
            line
        }
    };
    super::marks::renew(d, id, outline, Some(&made.cut_line))?;
    Ok(Some((line, made.notes)))
}

fn set(s: &mut Session, p: &Value) -> Result<Value> {
    let found = piece(s, p, COMMAND)?;
    if !s.doc()?.doc.is_editable(found.outline) {
        return Err(bad(COMMAND, "the piece is locked or hidden"));
    }
    let outline = &found.piece.outline;
    if p.get("remove").and_then(Value::as_bool) == Some(true) {
        s.edit("Remove Seam Allowance", |d, sel| {
            if let Some(line) = found.cutting {
                d.remove(line)?;
            }
            if let Some(n) = d.node_mut(found.outline) {
                bridge::set_data(n, GIVEN, None);
            }
            super::marks::renew(d, found.outline, outline, None)?;
            sel.prune(d);
            Ok(())
        })?;
        return Ok(json!({ "id": null, "seams": [], "notes": [] }));
    }
    let mut given = found.given.as_deref().map_or_else(|| keep::first(outline), |g| keep::carried(g, outline));
    let width = |v: &Value| v.as_f64().filter(|w| (0.0..=100.0).contains(w)).ok_or_else(|| bad(COMMAND, "a width must be from 0 to 100 cm"));
    if let Some(all) = p.get("all").filter(|v| !v.is_null()) {
        let all = width(all)?;
        given.iter_mut().zip(keep::first(outline)).filter(|(_, first)| first.width > 0.0).for_each(|(g, _)| g.width = all);
    }
    for one in p.get("seams").and_then(Value::as_array).into_iter().flatten() {
        let i = one["seam"].as_u64().and_then(|i| usize::try_from(i).ok());
        let g = i.and_then(|i| given.get_mut(i)).ok_or_else(|| bad(COMMAND, "`seam` is not the number of a seam of this piece"))?;
        g.width = width(&one["width"])?;
        if let Some(hem) = one.get("hem").and_then(Value::as_bool) {
            g.hem = hem;
        }
    }
    if let Err(e) = allowance(outline, &keep::plan(&given)) {
        return Err(bad(COMMAND, e.to_string()));
    }
    let made = s.edit("Seam Allowance", |d, _| renew(d, found.outline, found.cutting, outline, &given))?;
    let (id, notes) = made.map_or((None, vec![]), |(id, notes)| (Some(id.0), notes));
    // That a dart has a roof is as it should be.
    let notes: Vec<Value> = notes
        .iter()
        .filter(|n| !matches!(n.kind, NoteKind::DartRoof { .. }))
        .map(|n| json!({ "text": n.to_string(), "at": [to_pt(n.at).x, to_pt(n.at).y] }))
        .collect();
    let seams: Vec<Value> =
        measure::seams(outline).iter().zip(&given).map(|(s, g)| json!({ "length": s.length, "width": g.width, "hem": g.hem })).collect();
    Ok(json!({ "id": id, "seams": seams, "notes": notes }))
}
