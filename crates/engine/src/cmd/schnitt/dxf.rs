//! The finished pieces as a DXF file for programs that sew them together in 3D
//! ([`schnitt_kern::dxf`]). A piece cut on the fold is unfolded in a copy of the document.

use schnitt_kern::dxf::{Part, fold_of, write};
use schnitt_kern::unfold::unfold as unfolded;
use serde_json::{Value, json};
use vectorcraft_doc::{Document, NodeId};
use vectorcraft_tools::schnitt::bridge::{self, Found, to_cm};
use vectorcraft_tools::schnitt::label::Label;

use super::super::fileio::file_stem;
use super::super::{CommandSpec, bad, cmd, has_doc, str_param, switch_or};
use super::{export, finished, layout, marks, unfold};
use crate::{Result, Session};

const COMMAND: &str = "schnitt.dxf";

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        query "schnitt.dxf",
        "Export Pattern Pieces as DXF…",
        [],
        None,
        "{path?: the .dxf file, all?: false (every piece of the active artboard, also when some are selected), allowance?: false (true: the cutting line is the edge of each piece, and the seam line lies inside it), unfold?: true (a piece cut on the fold is written whole), step?: the index of a step's artboard (only its pieces, also when some are selected)} writes the selected pieces, or all of the active artboard (in a pattern kept in steps: the newest state of every piece), as a DXF of the clothing trade (AAMA / ASTM D6673, release 12, ASCII) for programs that sew in 3D: a block for each piece in true size, 1 unit = 1 mm, on layer 1 its edge (2 and 3: which of its points are corners and which lie on curves), 4 notches, 7 the grain line, 8 the lines on it, 13 drill holes (circles up to 1 cm), 14 the seam line inside an allowance; name, size, quantity, material and notes from its label, with umlauts written out. Curves become straight lines at most 0.04 mm off. A piece is on the fold when its label says so, or when it has no label and one straight seam has an allowance of 0; the fold is that seam, or the only one along the grain line. Never writes over the document's own file → {path, bytes, pieces: [{id, name, unfolded, width, length: cm, seam: cm around the seam line, area: cm² inside it}], warnings}; without path {data: the file's text, pieces, warnings}",
        has_doc,
        run
    )]
}

/// What is said of the pieces besides, each with their names.
#[derive(Default)]
struct Said {
    plain: Vec<String>,
    halves: Vec<String>,
    crossed: Vec<String>,
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let on = |key, usual| switch_or(p, key, usual, COMMAND);
    let (all, with_allowance, whole) = (on("all", false)?, on("allowance", false)?, on("unfold", true)?);
    let step = finished::chosen_step(&s.doc()?.doc, p, COMMAND)?;
    let (chosen, elsewhere) = layout::to_export(s, all, step)?;
    let st = s.doc()?;
    let mut said = Said::default();
    let mut parts = vec![];
    let mut pieces = vec![];
    // The unfolded pieces are drawn in it, never in the document.
    let mut copy: Option<Document> = None;
    for id in chosen {
        let Some(mut found) = bridge::piece_of(&st.doc, id) else { continue };
        let label = bridge::label_of(&st.doc, &found).and_then(|l| st.doc.node(l)).map(Label::of);
        let name = layout::name_of_piece(&st.doc, id, &found).unwrap_or_else(|| layout::UNNAMED.into());
        let mut opened = false;
        if whole && on_fold(&found, label.as_ref()) {
            let d = copy.get_or_insert_with(|| Document::clone(&st.doc));
            if let Some(open) = opened_up(d, &found)? {
                found = open;
                opened = true;
            } else {
                said.halves.push(name.clone());
            }
        }
        let d = copy.as_ref().filter(|_| opened).unwrap_or(&st.doc);
        let part = part(d, &found, name.clone(), label, with_allowance);
        if with_allowance && part.sewing.is_none() {
            said.plain.push(name.clone());
        }
        let outline = &found.piece.outline;
        if schnitt_kern::overlap::overlaps_itself(outline) || schnitt_kern::allowance::crosses_itself(outline) {
            said.crossed.push(name.clone());
        }
        let around = craft_geom::kurbo::Shape::bounding_box(&part.edge.to_path());
        let (length, area) = (schnitt_kern::measure::length(outline), schnitt_kern::measure::area(outline));
        pieces.push(
            json!({ "id": id.0, "name": name, "unfolded": opened, "width": around.width(), "length": around.height(), "seam": length, "area": area }),
        );
        parts.push(part);
    }
    if parts.is_empty() {
        return Err(bad(COMMAND, "there is no pattern piece to export"));
    }
    let title = st.path.as_deref().unwrap_or(&st.doc.title);
    let text = write(&file_stem(title), &parts);
    let mut warnings = vec![];
    let mut tell = |names: &[String], before: &str, after: &str| {
        if !names.is_empty() {
            warnings.push(format!("{before}{}{after}", names.join(", ")));
        }
    };
    tell(&said.crossed, "The outline crosses itself, correct it before you sew: ", "");
    tell(&said.halves, "Exported as a half, as the fold is not clear: ", ". Unfold the piece first, or give the fold an allowance of 0");
    tell(&said.plain, "These pieces have no seam allowance: ", "");
    tell(&elsewhere, "Not exported, as they are on another artboard: ", "");
    let mut out = json!({ "pieces": pieces, "warnings": warnings });
    match str_param(p, "path") {
        Some(path) => {
            export::save(s, path, text.as_bytes(), COMMAND)?;
            out["path"] = json!(path);
            out["bytes"] = json!(text.len());
        }
        None => out["data"] = json!(text),
    }
    Ok(out)
}

/// The widths of the seams of a piece that was given allowances.
fn widths(found: &Found) -> Option<Vec<f64>> {
    found.given.as_ref().map(|g| g.iter().map(|g| g.width).collect())
}

/// Is a piece cut on the fold? Its label says it; without a label, a single seam without allowance.
pub(super) fn on_fold(found: &Found, label: Option<&Label>) -> bool {
    match label {
        Some(l) => l.values()["cut"] == "fold",
        None => found.given.is_some() && fold_of(&found.piece, widths(found).as_deref(), None).is_some(),
    }
}

/// The piece `found` unfolded in `d`; `None` when it isn't clear which seam lies on the fold.
pub(super) fn opened_up(d: &mut Document, found: &Found) -> Result<Option<Found>> {
    let fold = fold_of(&found.piece, widths(found).as_deref(), grain(d, found));
    let Some(made) = fold.and_then(|i| unfolded(&found.piece, i).ok()) else { return Ok(None) };
    unfold::write(d, found, &made)?;
    Ok(bridge::piece_of(d, found.outline))
}

/// The two tips of the grain line (cm): the second and the fifth of its points.
fn grain(d: &Document, found: &Found) -> Option<[craft_geom::Point; 2]> {
    let line = found.others.iter().filter_map(|(id, _)| d.node(*id)).find(|n| bridge::is_grain(n))?;
    let anchors = &line.path_data()?.subpaths.first()?.anchors;
    Some([to_cm(anchors.get(1)?.p), to_cm(anchors.get(4)?.p)])
}

fn part(d: &Document, found: &Found, name: String, label: Option<Label>, with_allowance: bool) -> Part {
    let seam = &found.piece.outline;
    let cutting = found.cutting.filter(|_| with_allowance).and_then(|id| marks::line_of(d, id));
    let notch = |id: NodeId| {
        let line = marks::line_of(d, id).filter(|_| d.node(id).is_some_and(bridge::is_notch))?;
        // It begins on the seam line and ends on the cutting line.
        if cutting.is_some() { line.nodes.last().map(|n| n.p) } else { line.nodes.first().map(|n| n.p) }
    };
    let notches = found.others.iter().filter_map(|(id, _)| notch(*id)).collect();
    let shown = |id: &NodeId| d.node(*id).is_some_and(|n| n.visible);
    let inner = found.piece.inner.iter().zip(&found.lines).filter(|(_, (id, _))| shown(id)).map(|(line, _)| line.clone()).collect();
    let sewing = cutting.as_ref().map(|_| seam.clone());
    let count = label.as_ref().map_or(0, |l| l.count);
    let label = label.unwrap_or_default();
    // How it is cut is no word of the format: it goes with the notes.
    let cut = match label.values()["cut"].as_str() {
        Some("fold") => "im Stoffbruch",
        Some("mirrored") => "gegengleich",
        _ => "",
    };
    let note = [label.model.trim(), cut, label.note.trim()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", ");
    Part {
        name,
        size: label.size,
        count,
        material: label.material,
        note,
        edge: cutting.unwrap_or_else(|| seam.clone()),
        sewing,
        notches,
        grain: grain(d, found),
        inner,
    }
}
