//! All steps of a draft in one file: one SVG with the steps side by side, and one `.ai` file with an
//! artboard for each step, which the booklet is made from. Both are written by the program's own
//! exports, from a copy of the document that holds the steps and nothing else.

use std::collections::HashSet;
use std::sync::Arc;

use craft_geom::{Affine, Rect};
use serde_json::{Value, json};
use vectorcraft_doc::{Document, LayerColor, Node, NodeId, NodeKind, Scaling, Selection};
use vectorcraft_tools::schnitt::bridge::{self, PT_PER_CM};
use vectorcraft_tools::schnitt::steps as pattern;

use super::super::fileio::{check_linked_images, check_linked_scripts, encode_with_warnings, same_file, with_single_artboard, write_file};
use super::super::layer::remove_artboards;
use super::super::{CommandSpec, bad, cmd, has_doc, str_param};
use super::{finished, layout, mappe};
use crate::{Result, Session};

const COLLECTION: &str = "schnitt.collection";
const FOLDER: &str = "schnitt.folder";
/// The space between two steps side by side in the collection (pt).
const BETWEEN: f64 = 2.0 * PT_PER_CM;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            query "schnitt.collection",
            "Export as SVG Collection…",
            [],
            None,
            "{path?: the .svg file, artboards?: [index…] (which artboards; all but the sheets laid out by default, and in a pattern kept in steps the steps that are not hidden)} one SVG in true size (width and height in mm) with all steps side by side in the order of their artboards, never on each other, each a group named after its artboard. A step holds what belongs to it, wherever that lies, without former shapes. Artboards without art are left out. Never writes over the document's own file → {path, bytes, steps: [names], empty: [names left out], warnings}; without path {data: the SVG's text, steps, empty, warnings}",
            has_doc,
            collection
        ),
        cmd!(
            query "schnitt.folder",
            "Export for the Booklet…",
            [],
            None,
            "{path?: the .ai file, artboards?: [index…] (which artboards; all but the sheets laid out by default, and of a pattern in steps all steps that are not hidden)} one PDF-compatible .ai file with a page for each step in true size, the artboards keeping their names in the file's editing data. A step of schnitt.steps gets an artboard just as large as what is on it: the new state is black, the former shape dashed grey, what changed yellow, a cutting line dashed red, and pieces far apart come close together. The document stays as it is. Artboards without art are left out. Never writes over the document's own file → {path, bytes, steps: [names], empty: [names left out], warnings}; without path {dataBase64, steps, empty, warnings}",
            has_doc,
            folder
        ),
    ]
}

/// The steps of a document, and a copy of it that holds them and nothing else.
pub(super) struct Steps {
    pub(super) doc: Document,
    /// The objects on each artboard of `doc`, in the artboards' order.
    pub(super) art: Vec<Vec<NodeId>>,
    pub(super) names: Vec<String>,
    pub(super) empty: Vec<String>,
}

/// The artboards `p` names, else all that hold no sheet laid out.
pub(super) fn boards(d: &Document, p: &Value, c: &str) -> Result<Vec<usize>> {
    if let Some(given) = p.get("artboards").filter(|v| !v.is_null()) {
        let all = given.as_array().and_then(|a| a.iter().map(|v| v.as_u64().and_then(|i| usize::try_from(i).ok())).collect::<Option<Vec<_>>>());
        let mut all = all
            .filter(|a| a.iter().all(|i| *i < d.artboards.len()))
            .ok_or_else(|| bad(c, "`artboards` must be a list of artboard numbers, from 0"))?;
        all.sort_unstable();
        all.dedup();
        return Ok(all);
    }
    let sheets = layout::sheet_boards(d);
    Ok((0..d.artboards.len()).filter(|i| !sheets.contains(i)).collect())
}

/// Is `id` shown: it and all above it visible, and on no template layer?
pub(super) fn shown(d: &Document, id: NodeId) -> bool {
    let visible = |n: &Node| n.visible && !matches!(n.kind, NodeKind::Layer { template: true, .. });
    d.ancestry(id).is_some_and(|all| all.iter().all(|i| d.node(*i).is_some_and(visible)))
}

/// Every object of the layers and sublayers that is not in `keep`, without the clipping paths of
/// layers, which the art that stays may need.
fn others(n: &Node, keep: &HashSet<NodeId>, out: &mut Vec<NodeId>) {
    let clips = matches!(n.kind, NodeKind::Layer { clip: true, .. });
    for (i, c) in n.children().into_iter().flatten().enumerate() {
        if c.is_layer() {
            others(c, keep, out);
        } else if !(keep.contains(&c.id) || (clips && i == 0) || matches!(c.kind, NodeKind::RulerGuide { .. })) {
            out.push(c.id);
        }
    }
}

fn steps(s: &Session, p: &Value, c: &str) -> Result<Steps> {
    let source = &s.doc()?.doc;
    let mut taken = HashSet::new();
    let (mut kept, mut art, mut names, mut empty) = (vec![], vec![], vec![], vec![]);
    for index in boards(source, p, c)? {
        let Some(board) = source.artboards.get(index) else { continue };
        // An object on two artboards goes with the first.
        let on: Vec<NodeId> = source.art_with_artboard(index, true).into_iter().filter(|id| shown(source, *id) && taken.insert(*id)).collect();
        if on.is_empty() {
            empty.push(board.name.clone());
        } else {
            kept.push(index);
            names.push(board.name.clone());
            art.push(on);
        }
    }
    if kept.is_empty() {
        return Err(bad(c, "there is no step to export"));
    }
    let mut doc = Document::clone(source);
    let gone: Vec<usize> = (0..doc.artboards.len()).filter(|i| !kept.contains(i)).collect();
    remove_artboards(&mut doc, &mut Selection::default(), &gone)?;
    let mut rest = vec![];
    for layer in &doc.layers {
        others(layer, &taken, &mut rest);
    }
    doc.remove_many(&rest)?;
    doc.opened_artboard = doc.artboards.first().map(|a| a.id);
    Ok(Steps { doc, art, names, empty })
}

/// What the collection shows: in a pattern kept in steps a picture for each step, of what belongs to it wherever
/// it lies. Former shapes are never in it.
fn pictures(s: &Session, p: &Value) -> Result<Steps> {
    let source = &s.doc()?.doc;
    let mut found = if finished::in_steps(source) { by_step(source, p)? } else { steps(s, p, COLLECTION)? };
    for layer in &mut found.doc.layers {
        finished::drop_former_shapes(Arc::make_mut(layer));
    }
    Ok(found)
}

fn by_step(source: &Document, p: &Value) -> Result<Steps> {
    let chosen = if p.get("artboards").is_some_and(|v| !v.is_null()) {
        boards(source, p, COLLECTION)?
    } else {
        pattern::steps(source).filter(|(_, step)| !step.hidden).map(|(i, _)| i).collect()
    };
    let (mut art, mut names, mut empty) = (vec![], vec![], vec![]);
    for index in chosen {
        let Some(board) = source.artboards.get(index) else { continue };
        let number = pattern::number(source, index);
        let all: Vec<NodeId> = match number {
            Some(_) => pattern::members(source, index).iter().map(|n| n.id).collect(),
            None => source.art_with_artboard(index, true),
        };
        let fits = |id: &NodeId| {
            let no_art = |n: &Node| bridge::data(n, bridge::LAID).is_some() || matches!(n.kind, NodeKind::RulerGuide { .. });
            shown(source, *id) && !source.node(*id).is_some_and(no_art)
        };
        let on: Vec<NodeId> = all.into_iter().filter(fits).collect();
        let name = match number {
            Some(n) if board.name.trim().is_empty() => format!("Schritt {n}"),
            _ => board.name.clone(),
        };
        if on.is_empty() {
            empty.push(name);
        } else {
            names.push(name);
            art.push(on);
        }
    }
    if art.is_empty() {
        return Err(bad(COLLECTION, "there is no step to export"));
    }
    Ok(Steps { doc: source.clone(), art, names, empty })
}

/// Under automation read roots, a file must not name what lies outside them.
fn check(s: &Session, doc: &Document, format: &str, c: &str) -> Result<()> {
    let st = s.doc()?;
    check_linked_scripts(c, format, st, &json!({}))?;
    check_linked_images(c, format, st, doc, &json!({}))
}

/// Write `bytes` to `path`, but never over the file the document came from.
pub(super) fn save(s: &Session, path: &str, bytes: &[u8], c: &str) -> Result<()> {
    let st = s.doc()?;
    if [st.path.as_deref(), st.imported_from.as_deref()].into_iter().flatten().any(|own| same_file(own, path)) {
        return Err(bad(c, "this is the document's own file: choose another name"));
    }
    write_file(path, bytes)
}

fn told(steps: &Steps, warnings: Vec<String>) -> Value {
    json!({ "steps": steps.names, "empty": steps.empty, "warnings": warnings })
}

fn collection(s: &mut Session, p: &Value) -> Result<Value> {
    let steps = pictures(s, p)?;
    let doc = side_by_side(&steps)?;
    check(s, &doc, "svg", COLLECTION)?;
    let (bytes, warnings) = encode_with_warnings(&doc, "svg", &json!({ "units": "mm" }))?;
    let mut out = told(&steps, warnings);
    match str_param(p, "path") {
        Some(path) => {
            save(s, path, &bytes, COLLECTION)?;
            out["path"] = json!(path);
            out["bytes"] = json!(bytes.len());
        }
        None => out["data"] = json!(String::from_utf8_lossy(&bytes)),
    }
    Ok(out)
}

/// A document of one artboard with the steps beside each other, each on a layer of its own that is
/// named after its artboard; the export writes a layer as a group of that name.
fn side_by_side(steps: &Steps) -> Result<Document> {
    let mut doc = steps.doc.clone();
    let source = &steps.doc;
    let symbols = source.symbol_boxes();
    let (mut layers, mut x, mut height) = (vec![], 0.0_f64, 0.0_f64);
    for (ids, name) in steps.art.iter().zip(&steps.names) {
        let nodes: Vec<&Node> = ids.iter().filter_map(|id| source.node(*id)).collect();
        let Some(around) = nodes.iter().filter_map(|n| n.visual_bounds_with(&symbols)).reduce(|a, b| a.union(b)) else { continue };
        let by = Affine::translate((x - around.x0, -around.y0));

        let children = nodes.into_iter().map(|n| {
            let mut n = n.clone();
            n.transform(by, Scaling::default());
            Arc::new(n)
        });
        let children: Vec<Arc<Node>> = children.collect();
        let mut layer = Node::layer(doc.alloc_id(), name, LayerColor::Preset(0));
        if let NodeKind::Layer { children: inside, .. } = &mut layer.kind {
            *inside = children;
        }
        layers.push(Arc::new(layer));
        x += around.width() + BETWEEN;
        height = height.max(around.height());
    }
    if layers.is_empty() {
        return Err(bad(COLLECTION, "there is no step to export"));
    }
    doc.layers = layers;
    let name = doc.info_title().to_owned();
    Ok(with_single_artboard(doc, Rect::new(0.0, 0.0, x - BETWEEN, height), &name))
}

fn folder(s: &mut Session, p: &Value) -> Result<Value> {
    let steps = if mappe::wanted(&s.doc()?.doc, p, FOLDER)? { mappe::pages(s, p, FOLDER)? } else { steps(s, p, FOLDER)? };
    check(s, &steps.doc, "ai", FOLDER)?;
    let (bytes, warnings) = encode_with_warnings(&steps.doc, "ai", &json!({}))?;
    let mut out = told(&steps, warnings);
    match str_param(p, "path") {
        Some(path) => {
            save(s, path, &bytes, FOLDER)?;
            out["path"] = json!(path);
            out["bytes"] = json!(bytes.len());
        }
        None => out["dataBase64"] = json!(vectorcraft_format::base64_encode(&bytes)),
    }
    Ok(out)
}
