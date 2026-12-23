//! Laying pieces out: copies of the pieces, close together on artboards of the paper's size, ready
//! to be printed or plotted at full size. The pieces themselves stay where they are.

use std::collections::HashMap;

use craft_geom::{Affine, Rect};
use schnitt_kern::Line;
use schnitt_kern::lay::{Layout, Sheet, Turns, lay_out};
use serde_json::{Value, json};
use vectorcraft_doc::{Artboard, Document, NodeId, NodeKind, Scaling};
use vectorcraft_tools::schnitt::bridge::{self, PT_PER_CM};

use super::super::edit::copy_above;
use super::super::panelcmds::beside_artboards;
use super::super::{CommandSpec, bad, cmd, has_doc, number_or, str_param};
use super::parts::active_artboard;
use crate::{EngineError, Result, Session};

const COMMAND: &str = "schnitt.layout";
/// How the names of the artboards made here begin.
const NAME: &str = "Auslegen";
/// The space between two artboards (pt).
const BESIDE: f64 = 20.0;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "schnitt.layout",
        "Lay Out Pieces",
        [],
        None,
        "{sheet?: \"A0\" (default)|\"A1\"|\"A2\"|\"A3\", or width: cm with length?: cm (without it the sheet is as long as the pieces need, as on a roll), margin?: cm=1, gap?: cm=0.5, turns?: \"quarter\" (default, on paper)|\"half\"|\"never\" (for cloth: each piece is turned so that its grain line runs along the length)} copies the selected pieces, or every piece of the active artboard, onto new artboards of that size right of all others, close together and never on each other. A piece takes up its cutting line, or its outline when it has none. The pieces themselves stay where they are → {artboards: [{index, name, width, length: cm}], pieces: how many were laid out, tooLarge: [the outlines of those that fit on no sheet]}",
        has_doc,
        layout
    )]
}

fn sheet(p: &Value) -> Result<(Sheet, &'static str)> {
    let cm = |key: &str, default: f64| number_or(p, key, default, COMMAND);
    let (margin, gap) = (cm("margin", 1.0)?, cm("gap", 0.5)?);
    if p.get("width").is_some_and(|v| !v.is_null()) {
        let length = if p.get("length").is_some_and(|v| !v.is_null()) { Some(cm("length", 0.0)?) } else { None };
        return Ok((Sheet { width: cm("width", 0.0)?, length, margin, gap }, ""));
    }
    let (width, length, name) = match str_param(p, "sheet").unwrap_or("A0") {
        "A0" => (84.1, 118.9, "A0"),
        "A1" => (59.4, 84.1, "A1"),
        "A2" => (42.0, 59.4, "A2"),
        "A3" => (29.7, 42.0, "A3"),
        _ => return Err(bad(COMMAND, "`sheet` must be \"A0\", \"A1\", \"A2\" or \"A3\"")),
    };
    Ok((Sheet { width, length: Some(length), margin, gap }, name))
}

/// Add an artboard and return its index.
pub(super) fn add_artboard(d: &mut Document, name: String, rect: Rect) -> usize {
    let id = d.next_artboard_id();
    d.artboards.push(Artboard {
        id,
        name,
        rect,
        locked: false,
        show_center_mark: false,
        show_cross_hairs: false,
        show_video_safe_areas: false,
        video_ruler_pixel_aspect_ratio: 1.0,
        color: None,
        guide_label: None,
    });
    d.artboards.len() - 1
}

/// A piece to lay out.
struct Piece {
    /// The group it is; or every path and object of it, when it is alone or shares its group.
    roots: Vec<NodeId>,
    outline: NodeId,
    /// What it takes up (cm), turned upright.
    edge: Line,
    /// The turn that lays its grain line along the sheet's length.
    upright: Affine,
}

/// The turn that brings the grain line of a piece upright, the shorter way round.
fn upright(d: &Document, found: &bridge::Found) -> Affine {
    let grain = found.others.iter().filter_map(|(id, _)| d.node(*id)).find(|n| bridge::is_grain(n));
    // Its two tips are the second and the fifth of its points.
    let tips = grain.and_then(|n| n.path_data()).and_then(|p| p.subpaths.first()).and_then(|sp| Some((sp.anchors.get(1)?.p, sp.anchors.get(4)?.p)));
    let Some(along) = tips.map(|(a, b)| b - a).filter(|v| v.hypot() > 1e-6) else { return Affine::IDENTITY };
    let turn = std::f64::consts::FRAC_PI_2 - along.atan2();
    Affine::rotate(turn - (turn / std::f64::consts::PI).round() * std::f64::consts::PI)
}

/// The selected pieces, or those of the active artboard.
fn pieces(s: &Session, along_grain: bool) -> Result<Vec<Piece>> {
    let st = s.doc()?;
    let d = &st.doc;
    let board = d.artboards.get(active_artboard(st)).map(|a| a.rect);
    let selected = |outline: NodeId, root: NodeId| [outline, root].iter().any(|id| st.selection.contains(*id));
    let all: Vec<(NodeId, NodeId)> = bridge::outlines(d, st.isolation).into_iter().map(|id| (id, root_of(d, id))).collect();
    let some = all.iter().any(|(outline, root)| selected(*outline, *root));
    let on_board = |outline: NodeId| {
        let centre = d.node(outline).and_then(|n| n.geometric_bounds()).map(|b| b.center());
        centre.zip(board).is_none_or(|(c, b)| b.contains(c))
    };
    let alone: Vec<NodeId> = all.iter().map(|(_, root)| *root).filter(|root| all.iter().filter(|(_, r)| r == root).count() == 1).collect();
    let taken = all.into_iter().filter(|(outline, root)| if some { selected(*outline, *root) } else { on_board(*outline) });
    let piece = |(outline, root): (NodeId, NodeId)| {
        let found = bridge::piece_of(d, outline)?;
        let cutting = found.cutting.and_then(|id| d.node(id)).and_then(|n| n.path_data()).and_then(|p| p.subpaths.first());
        let upright = if along_grain { upright(d, &found) } else { Affine::IDENTITY };
        let edge = cutting.map_or_else(|| found.piece.outline.clone(), bridge::line_of).turned(upright);
        let roots = if alone.contains(&root) {
            vec![root]
        } else {
            let mut all: Vec<NodeId> =
                found.lines.iter().map(|(id, _)| *id).chain(found.others.iter().map(|(id, _)| *id)).chain(found.cutting).collect();
            all.push(outline);
            all.sort_unstable();
            all.dedup();
            all
        };
        Some(Piece { roots, outline, edge, upright })
    };
    Ok(taken.filter_map(piece).collect())
}

/// The group that is the piece with outline `id`, or the path itself.
fn root_of(d: &Document, id: NodeId) -> NodeId {
    d.parent_of(id).filter(|p| d.node(*p).is_some_and(|n| matches!(n.kind, NodeKind::Group { clip: false, .. }))).unwrap_or(id)
}

fn layout(s: &mut Session, p: &Value) -> Result<Value> {
    let (sheet, size) = sheet(p)?;
    let turns = match str_param(p, "turns").unwrap_or("quarter") {
        "quarter" => Turns::Quarter,
        "half" => Turns::Half,
        "never" => Turns::Never,
        _ => return Err(bad(COMMAND, "`turns` must be \"quarter\", \"half\" or \"never\"")),
    };
    let pieces = pieces(s, turns != Turns::Quarter)?;
    if pieces.is_empty() {
        return Err(bad(COMMAND, "there is no pattern piece to lay out"));
    }
    let edges: Vec<(Line, Turns)> = pieces.iter().map(|p| (p.edge.clone(), turns)).collect();
    let laid = lay_out(&edges, &sheet).map_err(|e| bad(COMMAND, e.to_string()))?;
    let too_large: Vec<u64> = laid.too_large.iter().filter_map(|i| pieces.get(*i)).map(|p| p.outline.0).collect();
    if laid.placed.is_empty() {
        return Err(bad(COMMAND, "no piece fits on a sheet of this size"));
    }
    let boards = s.edit("Lay Out Pieces", |d, sel| {
        let boards = add_boards(d, &sheet, &laid, size);
        let mut by: HashMap<NodeId, Affine> = HashMap::new();
        for at in &laid.placed {
            if let (Some(piece), Some(board)) = (pieces.get(at.piece), boards.get(at.sheet).and_then(|i| d.artboards.get(*i))) {
                let on_sheet = Affine::scale(PT_PER_CM) * at.by * Affine::scale(1.0 / PT_PER_CM);
                let by_piece = Affine::translate(board.rect.origin().to_vec2()) * on_sheet * piece.upright;
                by.extend(piece.roots.iter().map(|id| (*id, by_piece)));
            }
        }
        let roots: Vec<NodeId> = laid.placed.iter().filter_map(|at| pieces.get(at.piece)).flat_map(|p| p.roots.iter().copied()).collect();
        copy_above(d, &roots, |_, n, copy| {
            if let Some(by) = by.get(&n.id) {
                copy.transform(*by, Scaling::default());
            }
        })?;
        sel.clear();
        Ok(boards)
    })?;
    let d = &s.doc()?.doc;
    let boards: Vec<Value> = boards
        .iter()
        .filter_map(|i| d.artboards.get(*i).map(|a| (i, a)))
        .map(|(i, a)| json!({ "index": i, "name": a.name, "width": a.rect.width() / PT_PER_CM, "length": a.rect.height() / PT_PER_CM }))
        .collect();
    if boards.is_empty() {
        return Err(EngineError::Other("no artboard was made".into()));
    }
    let mut out = json!({ "artboards": boards, "pieces": laid.placed.len(), "tooLarge": too_large });
    match too_large.len() {
        0 => {}
        1 => out["warning"] = json!("One piece is too large for the sheet and was left out"),
        n => out["warning"] = json!(format!("{n} pieces are too large for the sheet and were left out")),
    }
    Ok(out)
}

/// An artboard for each sheet, side by side right of all others.
fn add_boards(d: &mut Document, sheet: &Sheet, laid: &Layout, size: &str) -> Vec<usize> {
    let top = d.artboards.first().map_or(0.0, |a| a.rect.y0);
    let mut out = vec![];
    for length in &laid.lengths {
        let right = beside_artboards(d, Rect::ZERO).x + if out.is_empty() { BESIDE } else { 0.0 };
        let rect = Rect::from_origin_size((right, top), (sheet.width * PT_PER_CM, length * PT_PER_CM));
        let taken = |name: &str| d.artboards.iter().any(|a| a.name == name);
        let of = if size.is_empty() { String::new() } else { format!(" {size}") };
        let name = (1..).map(|n| format!("{NAME}{of} {n}")).find(|name| !taken(name)).unwrap_or_default();
        out.push(add_artboard(d, name, rect));
    }
    out
}
