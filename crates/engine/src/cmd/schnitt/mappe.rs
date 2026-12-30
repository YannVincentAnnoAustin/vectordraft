//! The booklet's file from the steps of a pattern: an artboard for each step, just as large as what is on it. The
//! new state is black, the former shape dashed grey and what changed yellow. It is made in a copy of the document,
//! which stays as it is.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use craft_geom::{Affine, FillRule, Rect, Vec2};
use schnitt_kern::{booklet, change};
use serde_json::{Value, json};
use vectorcraft_color::{Color, Paint};
use vectorcraft_doc::{Appearance, BoardRole, Dash, Document, FORMER_SHAPE, LayerColor, Node, NodeId, NodeKind, Scaling, Selection};
use vectorcraft_tools::schnitt::bridge::{self, PT_PER_CM};
use vectorcraft_tools::schnitt::profile::{self, Role};
use vectorcraft_tools::schnitt::steps;

use super::super::layer::remove_artboards;
use super::super::{CommandSpec, bad, cmd, has_doc};
use super::export::{Steps, boards, shown};
use super::{black, steps as step_cmds};
use crate::{Result, Session};

const FIT: &str = "schnitt.stepFit";
/// Around what is on a page (cm), so that no line is cut off.
const AROUND: f64 = 0.2;
/// Pieces of a step farther apart than this come as near (cm).
const NEAR: f64 = 4.0;
/// Between two pages in the file (cm).
const BETWEEN: f64 = 5.0;
/// The widths of the lines (pt), a quarter of it on a page at 1:4: the new outline and the cut, and the former shape.
const STRONG: f64 = 1.4;
const FINE: f64 = 1.0;
/// The dashes of the former shape and of the cut (pt).
const FORMER_DASHES: [f64; 2] = [4.0, 3.0];
const CUT_DASHES: [f64; 2] = [6.0, 3.0];
/// What the area that changed is called.
const CHANGED: &str = "Geändert";

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        query "schnitt.stepFit",
        "Size of Steps in the Booklet",
        [],
        None,
        "{artboards?: [index…] (the artboards of the steps to look at; all that are not hidden by default)} how large each step is as schnitt.folder writes it, and at which scale it fits into the picture frame of the booklet → {steps: [{index: its artboard's, number: from 1, name, width, height: cm, scale: 2|3|4|5 for the largest of 1:2 to 1:5 that fits (null when none does)}], scale: the largest at which all of them fit (null when there is none), usual: 4, frame: [width, height] mm}",
        has_doc,
        fit
    )]
}

/// Does `schnitt.folder` with the params `p` write the document's steps? Pages that are no steps go into the file
/// as they are.
pub(super) fn wanted(d: &Document, p: &Value, c: &str) -> Result<bool> {
    if steps::steps(d).next().is_none() {
        return Ok(false);
    }
    let given = p.get("artboards").is_some_and(|v| !v.is_null());
    Ok(!given || boards(d, p, c)?.into_iter().all(|i| steps::number(d, i).is_some()))
}

/// A step as it goes into the file.
struct Page {
    index: usize,
    /// What is drawn, from the bottom up.
    art: Vec<Node>,
    /// The box around it with the margin (pt).
    around: Rect,
}

/// The document with the pages of the steps in it, their names and the names of those left out.
pub(super) fn pages(s: &Session, p: &Value, c: &str) -> Result<Steps> {
    let source = &s.doc()?.doc;
    let mut doc = Document::clone(source);
    let (pages, empty) = drawn(source, &mut doc, p, c)?;
    if pages.is_empty() {
        return Err(bad(c, "there is no step to export"));
    }
    let gone: Vec<usize> = (0..doc.artboards.len()).filter(|i| pages.iter().all(|page| page.index != *i)).collect();
    let names: Vec<String> = pages.iter().map(|page| name_of(source, page.index)).collect();
    remove_artboards(&mut doc, &mut Selection::default(), &gone)?;
    let sizes: Vec<_> = pages.iter().map(|page| page.around.size()).collect();
    let mut layers = vec![];
    for (n, ((page, at), name)) in pages.into_iter().zip(booklet::pages(&sizes, BETWEEN * PT_PER_CM)).zip(&names).enumerate() {
        let by = at - page.around.origin();
        let mut layer = Node::layer(doc.alloc_id(), name, LayerColor::Preset(0));
        if let NodeKind::Layer { children, .. } = &mut layer.kind {
            *children = page.art.into_iter().map(|n| Arc::new(moved(n, by))).collect();
        }
        layers.push(Arc::new(layer));
        if let Some(board) = doc.artboards.get_mut(n) {
            board.name.clone_from(name);
            board.rect = page.around + by;
            board.role = BoardRole::Page;
            board.color = None;
        }
    }
    doc.layers = layers;
    doc.opened_artboard = doc.artboards.first().map(|a| a.id);
    Ok(Steps { doc, art: vec![], names, empty })
}

/// What the artboard of the step `index` is called: the step's text, or its number when it has none.
fn name_of(d: &Document, index: usize) -> String {
    let name = d.artboards.get(index).map(|a| a.name.trim()).unwrap_or_default();
    if name.is_empty() { format!("Schritt {}", steps::number(d, index).unwrap_or(1)) } else { name.to_owned() }
}

fn moved(mut n: Node, by: Vec2) -> Node {
    if by != Vec2::ZERO {
        n.transform(Affine::translate(by), Scaling::default());
    }
    n
}

/// The steps that `p` names, else all that are not hidden, drawn as they go into the file, and the names of those
/// without anything to see. `doc` is a copy of `source` to draw in.
fn drawn(source: &Document, doc: &mut Document, p: &Value, c: &str) -> Result<(Vec<Page>, Vec<String>)> {
    let given = p.get("artboards").is_some_and(|v| !v.is_null());
    let chosen: Vec<usize> = if given { boards(source, p, c)? } else { steps::steps(source).filter(|(_, s)| !s.hidden).map(|(i, _)| i).collect() };
    if chosen.iter().any(|i| steps::number(source, *i).is_none()) {
        return Err(bad(c, "`artboards` must be the artboards of steps"));
    }
    // Every object with the step it belongs to, found once for all steps.
    let mut members: HashMap<usize, Vec<NodeId>> = HashMap::new();
    for n in steps::objects(source) {
        if let Some(i) = steps::board_of(source, n).filter(|i| chosen.contains(i))
            && bridge::data(n, bridge::LAID).is_none()
            && shown(source, n.id)
        {
            members.entry(i).or_default().push(n.id);
        }
    }
    let (mut pages, mut empty) = (vec![], vec![]);
    for index in chosen {
        let art = members.remove(&index).unwrap_or_default();
        match page(source, doc, index, &art) {
            Some(page) => pages.push(page),
            None => empty.push(name_of(source, index)),
        }
    }
    Ok((pages, empty))
}

/// The step `index` with the objects `ids`. None without anything to see.
fn page(source: &Document, doc: &mut Document, index: usize, ids: &[NodeId]) -> Option<Page> {
    let own: HashSet<NodeId> = ids.iter().copied().collect();
    let mut under: Vec<(NodeId, Node)> = vec![];
    for outline in step_cmds::pieces_of(source, index) {
        let Some(object) = steps::object_of(source, outline).map(|n| n.id).filter(|id| own.contains(id)) else { continue };
        if let Some(n) = doc.node_mut(outline) {
            n.appearance = Appearance::basic(Paint::None, black(), STRONG).into();
        }
        let Some(former) = steps::former_shape(source, outline) else { continue };
        under.extend(changed(source, doc, outline, former).map(|n| (object, n)));
        if let Some(n) = doc.node_mut(former.id) {
            n.visible = true;
            // Seen, it is a line drawn on the piece, not the piece.
            bridge::set_data(n, FORMER_SHAPE, None);
            bridge::set_data(n, bridge::INNER, Some("1".into()));
            dash(n, None, FINE, FORMER_DASHES);
        }
    }
    let mut cuts = vec![];
    for id in ids {
        source.node(*id)?.walk(&mut |n: &Node| {
            if bridge::is_cutting_line(n) || profile::profile_of(n).is_some_and(|(role, _)| role == Role::Cut) {
                cuts.push(n.id);
            }
        });
    }
    let red = Paint::solid(Color::rgb(0.91, 0.31, 0.22));
    for id in cuts {
        if let Some(n) = doc.node_mut(id) {
            dash(n, Some(&red), STRONG, CUT_DASHES);
        }
    }
    let symbols = doc.symbol_boxes();
    let art: Vec<(&Node, Rect)> = ids.iter().filter_map(|id| doc.node(*id)).filter_map(|n| Some((n, n.visual_bounds_with(&symbols)?))).collect();
    let boxes: Vec<Rect> = art.iter().map(|(_, r)| *r).collect();
    let by = booklet::closer(&boxes, NEAR * PT_PER_CM);
    let around = boxes.iter().zip(&by).map(|(r, by)| *r + *by).reduce(|a, b| a.union(b))?;
    let way: HashMap<NodeId, Vec2> = art.iter().zip(&by).map(|((n, _), by)| (n.id, *by)).collect();
    let under = under.into_iter().map(|(object, n)| moved(n, way.get(&object).copied().unwrap_or_default()));
    let above = art.iter().zip(&by).map(|((n, _), by)| {
        let mut n = moved((*n).clone(), *by);
        steps::note(&mut n, None);
        n
    });
    let art = under.chain(above).collect();
    Some(Page { index, art, around: around.inflate(AROUND * PT_PER_CM, AROUND * PT_PER_CM) })
}

/// The area between the former shape of a piece and its outline, in yellow. None when both are the same.
fn changed(source: &Document, doc: &mut Document, outline: NodeId, former: &Node) -> Option<Node> {
    let now = source.node(outline)?;
    let (a, b) = (bridge::first_line(former)?, bridge::first_line(now)?);
    if change::motion(&a, &b) == Some(Affine::IDENTITY) {
        return None;
    }
    let look = Appearance::basic(Paint::solid(Color::rgb(0.99, 0.87, 0.55)), Paint::None, FINE);
    let both = [former, now].into_iter().filter_map(Node::path_data).map(|path| {
        let mut n = Node::path(doc.alloc_id(), path.clone(), Appearance::default());
        // No piece of its own.
        bridge::set_data(&mut n, bridge::INNER, Some("1".into()));
        Arc::new(n)
    });
    let kind = NodeKind::Compound { children: both.collect(), rule: FillRule::EvenOdd };
    let mut n = Node::new(doc.alloc_id(), kind);
    n.appearance = look.into();
    n.name = Some(CHANGED.into());
    Some(n)
}

/// Draw the stroke of `n` dashed and `width` wide, in `paint` when there is one.
fn dash(n: &mut Node, paint: Option<&Paint>, width: f64, pattern: [f64; 2]) {
    let mut look = (*n.appearance).clone();
    if let Some(stroke) = look.stroke_mut() {
        stroke.width = width;
        stroke.dash = Some(Dash { pattern: pattern.to_vec(), ..Dash::default() });
        if let Some(paint) = paint {
            stroke.paint = paint.clone();
        }
    }
    n.appearance = look.into();
}

fn fit(s: &mut Session, p: &Value) -> Result<Value> {
    let source = &s.doc()?.doc;
    let (pages, _) = drawn(source, &mut Document::clone(source), p, FIT)?;
    let scales: Vec<Option<u32>> = pages.iter().map(|page| booklet::scale_for(page.around.size() / PT_PER_CM)).collect();
    let one = |(page, scale): (&Page, &Option<u32>)| {
        let size = page.around.size() / PT_PER_CM;
        json!({
            "index": page.index, "number": steps::number(source, page.index), "name": source.artboards.get(page.index).map(|a| a.name.as_str()),
            "width": size.width, "height": size.height, "scale": scale,
        })
    };
    let all: Vec<Value> = pages.iter().zip(&scales).map(one).collect();
    let together = if all.is_empty() { None } else { booklet::scale_for_all(scales) };
    let frame = booklet::FRAME * 10.0;
    Ok(json!({ "steps": all, "scale": together, "usual": booklet::USUAL, "frame": [frame.width, frame.height] }))
}
