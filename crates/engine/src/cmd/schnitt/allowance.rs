//! Seam allowances in the document. What each seam is given is noted on the piece's outline; the
//! cutting line is a path of its own above it, drawn anew whenever the piece or a width changes.

use craft_geom::PathData;
use schnitt_kern::allowance::keep::{self, Given};
use schnitt_kern::allowance::{Allowance, AllowanceError, Corner, Note, NoteKind, Plan, allowance, corners};
use schnitt_kern::{Line, measure};
use serde_json::{Value, json};
use vectorcraft_doc::{Document, Node, NodeId};
use vectorcraft_tools::schnitt::bridge::{self, CUTTING, FOLDED, GIVEN, subpath_of, to_pt};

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
        "{id: the outline of a pattern piece, all?: cm (every seam but the legs of darts), seams?: [{seam: its number in schnitt.measure's `seams`, from 0, width: cm, hem?: bool (its allowance is folded over: both ends mirror the piece)}], otherSide?: bool (closed darts are folded to the other side than usual; usual is towards the centre front or back where the outline tells it), corners?: [{corner: its number (corner n lies at the end of seam n, from 0), kind: \"extend\" (both edges run on until they meet) | \"squareFirst\" | \"squareSecond\" (squared, this seam sewn first; first is the seam before the corner) | \"mirrorFirst\" | \"mirrorSecond\" (this seam's allowance is folded over as a hem is) | \"mitre\" | \"blunt\" | \"auto\" (the usual one, which follows the hems)}], squareSharp?: bool (every outer corner under 89° is squared, the wider allowance sewn first, of equal ones the longer seam; hems, folds and darts stay), remove?: bool} draws the piece's cutting line with these allowances and corners; seams and corners not named keep theirs; seams without any yet start with 1 cm. The cutting line follows when a pattern-cutting command changes the piece, and is drawn anew by this command after other changes → {id: the cutting line, seams: [{length, width, hem}], corners: [{corner, at: [x, y] pt, angle: degrees of cloth, inner: bool (only one way), kind, chosen: bool}], warning?, notes: [{text, at: [x, y] pt}]}",
        has_doc,
        set
    )]
}

/// Note in `out` that the piece with outline `id` has allowances but no room for them, so that its
/// cutting line is gone, or no room for the roof over a dart.
pub(super) fn warn(s: &Session, id: NodeId, out: &mut Value) {
    let Some(found) = s.doc().ok().and_then(|st| bridge::piece_of(&st.doc, id)) else { return };
    let Some(given) = &found.given else { return };
    let outline = &found.piece.outline;
    match cut_line(s.doc().ok().and_then(|st| st.doc.node(id)), outline, &keep::plan_for(given, outline, found.other_side)) {
        Err(e) => out["warning"] = json!(e.to_string()),
        Ok(_) if found.cutting.is_none() => out["warning"] = json!("The piece has no cutting line now"),
        Ok(made) => warn_of(&made.notes, given, out),
    }
}

/// The allowance of the outline `n`. Halves of an unfolded piece that lie on each other get none, also
/// where the outline crosses itself right at a point, which the calculation takes for two darts.
fn cut_line(n: Option<&Node>, outline: &Line, plan: &Plan) -> std::result::Result<Allowance, AllowanceError> {
    if n.is_some_and(|n| !bridge::doubled(n).is_empty()) {
        return Err(AllowanceError::CrossesItself);
    }
    allowance(outline, plan)
}

/// Of what is worth knowing about a cutting line, a person must hear about the dart without a roof,
/// and about a corner that was chosen and cannot be made.
fn warn_of(notes: &[Note], given: &[Given], out: &mut Value) {
    let loud = |n: &&Note| match n.kind {
        NoteKind::NoRoof { .. } => true,
        NoteKind::CornerExtended { corner, .. } => given.get(corner).is_some_and(|g| g.corner.is_some()),
        _ => false,
    };
    if let Some(note) = notes.iter().find(loud) {
        out["warning"] = json!(note.to_string());
    }
}

/// Draw the cutting line of the piece with outline `id` for `given`, in place of `old`, and note what
/// was given on the outline. A piece without room for its allowances keeps the note and has no
/// cutting line. Returns the line and what is worth knowing about it.
pub(super) fn renew(d: &mut Document, id: NodeId, old: Option<NodeId>, outline: &Line, given: &[Given]) -> Result<Option<(NodeId, Vec<Note>)>> {
    // The note is for the seams of the outline as it is read back, where points that lie on each other are one.
    let read = bridge::line_of(&subpath_of(outline));
    let given = if read.nodes.len() == outline.nodes.len() { given.to_vec() } else { keep::moved((outline, given), &read, keep::USUAL, |p| p) };
    if let Some(n) = d.node_mut(id) {
        bridge::set_data(n, GIVEN, Some(bridge::given_text(&given)));
    }
    let other = d.node(id).is_some_and(|n| bridge::data(n, FOLDED).is_some());
    let Ok(made) = cut_line(d.node(id), &read, &keep::plan_for(&given, &read, other)) else {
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
                bridge::set_data(n, FOLDED, None);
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
                bridge::set_data(n, FOLDED, None);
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
    for one in p.get("corners").and_then(Value::as_array).into_iter().flatten() {
        let i = one["corner"].as_u64().and_then(|i| usize::try_from(i).ok()).filter(|i| *i < given.len());
        let i = i.ok_or_else(|| bad(COMMAND, "`corner` is not the number of a corner of this piece"))?;
        let kind = match one["kind"].as_str() {
            Some("auto") => None,
            name => Some(name.and_then(Corner::named).ok_or_else(|| bad(COMMAND, "`kind` is not a shape of a corner"))?),
        };
        keep::choose(&mut given, i, kind);
    }
    let other = super::super::switch_or(p, "otherSide", found.other_side, COMMAND)?;
    if super::super::switch_or(p, "squareSharp", false, COMMAND)? {
        for (i, kind) in corners::sharp(outline, &given, other) {
            keep::choose(&mut given, i, Some(kind));
        }
    }
    if let Err(e) = cut_line(s.doc()?.doc.node(found.outline), outline, &keep::plan_for(&given, outline, other)) {
        return Err(bad(COMMAND, e.to_string()));
    }
    let made = s.edit("Seam Allowance", |d, _| {
        if let Some(n) = d.node_mut(found.outline) {
            bridge::set_data(n, FOLDED, other.then(|| "1".into()));
        }
        renew(d, found.outline, found.cutting, outline, &given)
    })?;
    let (id, notes) = made.map_or((None, vec![]), |(id, notes)| (Some(id.0), notes));
    let mut out = json!({ "id": id });
    warn_of(&notes, &given, &mut out);
    // That a dart has a roof is as it should be.
    let notes: Vec<Value> = notes
        .iter()
        .filter(|n| !matches!(n.kind, NoteKind::DartRoof { .. }))
        .map(|n| json!({ "text": n.to_string(), "at": [to_pt(n.at).x, to_pt(n.at).y] }))
        .collect();
    let seams: Vec<Value> =
        measure::seams(outline).iter().zip(&given).map(|(s, g)| json!({ "length": s.length, "width": g.width, "hem": g.hem })).collect();
    let plan = keep::plan(&given);
    let shaped: Vec<Value> = corners::corners(outline, &given)
        .iter()
        .map(|c| {
            let at = to_pt(c.at);
            let kind = plan.corners.get(c.corner).copied().unwrap_or_default().name();
            let chosen = given.get(c.corner).is_some_and(|g| g.corner.is_some());
            json!({ "corner": c.corner, "at": [at.x, at.y], "angle": c.angle, "inner": c.inner(), "kind": kind, "chosen": chosen })
        })
        .collect();
    (out["seams"], out["corners"], out["notes"]) = (json!(seams), json!(shaped), json!(notes));
    Ok(out)
}
