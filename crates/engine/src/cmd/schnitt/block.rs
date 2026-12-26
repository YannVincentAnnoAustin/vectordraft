//! Basic blocks from pattern files: the draft blocks of an `.sm2d` file that were made independent
//! there, each inserted on an artboard of its own.

use std::sync::Arc;

use craft_geom::{Affine, Point, Rect};
use schnitt_kern::Line;
use schnitt_kern::block::{self, Block};
use serde_json::{Value, json};
use vectorcraft_doc::{Appearance, Node, NodeId, NodeKind, Scaling, TextObject};
use vectorcraft_tools::schnitt::bridge::{self, PT_PER_CM, to_pt};
use vectorcraft_tools::schnitt::draft::{Construction, DraftPiece};

use super::super::create::new_type_style;
use super::super::fileio::read_file_head;
use super::super::panelcmds::beside_artboards;
use super::super::{CommandSpec, always, bad, cmd, str_param, switch_or};
use super::{HAIR, MARGIN, SHEET, layout, parts, take};
use crate::{Result, Session};

const LIST: &str = "schnitt.blocks";
const INSERT: &str = "schnitt.insertBlock";
/// The largest pattern file that is read.
const MOST_BYTES: usize = 32 << 20;
/// The size of the names of points (pt).
const NAMES: f64 = 9.0;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            query "schnitt.blocks",
            "Basic Blocks in File",
            [],
            None,
            "{path: a pattern file (.sm2d), or data: its text} → {blocks: [{index, name, lines, pieces, points, free: whether it can be inserted (nothing in it hangs on a formula or on another object), width, height: cm}]}",
            always,
            list
        ),
        cmd!(
            "schnitt.insertBlock",
            "Insert Basic Block",
            [],
            None,
            "{path: a pattern file (.sm2d), or data: its text, block?: index=0, names?: whether the names of its points are written (true), pieces?: whether the pieces the file takes from the block are drawn, too (true)} draws the lines of an independent draft block at their true size, in a group on an artboard of its own; an empty active artboard that is large enough is taken. Without an open document it makes one in centimetres first. Lines that lie twice on each other are drawn once, and ends that miss a line by less than 1 mm are moved onto it. The pieces go onto a second artboard beside the draft, each a closed outline in a group with its darts, notches and the construction lines on it, ready to be changed → {id: the draft's group, index: the artboard to show (the pieces', if there are any), draft: the draft's artboard, pieces: [{id: the group, outline, name}], doubles, moved: how many ends were moved, farthest: cm, warning?}",
            always,
            insert
        ),
    ]
}

/// The blocks of the file `p` names.
fn blocks(p: &Value, c: &str) -> Result<Vec<Block>> {
    let text = match (str_param(p, "path"), str_param(p, "data")) {
        (Some(path), _) => {
            let bytes = read_file_head(path, MOST_BYTES + 1)?;
            if bytes.len() > MOST_BYTES {
                return Err(bad(c, "the pattern file is too large"));
            }
            String::from_utf8(bytes).map_err(|_| bad(c, "This is not a pattern file"))?
        }
        (None, Some(data)) => data.to_owned(),
        _ => return Err(bad(c, "`path` must be a pattern file")),
    };
    block::read(text.trim_start_matches('\u{feff}')).map_err(|e| bad(c, e.to_string()))
}

fn list(_: &mut Session, p: &Value) -> Result<Value> {
    let blocks = blocks(p, LIST)?;
    let of = |(index, b): (usize, &Block)| {
        let size = b.bounds().map(|r| r.size()).unwrap_or_default();
        json!({ "index": index, "name": b.name, "lines": b.lines.len(), "pieces": b.pieces.len(), "points": b.labels.len(), "free": b.dependent == 0 && !b.lines.is_empty(), "width": size.width, "height": size.height })
    };
    Ok(json!({ "blocks": blocks.iter().enumerate().map(of).collect::<Vec<_>>() }))
}

fn insert(s: &mut Session, p: &Value) -> Result<Value> {
    let index = match p.get("block") {
        None | Some(Value::Null) => 0,
        Some(v) => v.as_u64().and_then(|i| usize::try_from(i).ok()).ok_or_else(|| bad(INSERT, "`block` must be the number of a draft block"))?,
    };
    let names = switch_or(p, "names", true, INSERT)?;
    let with_pieces = switch_or(p, "pieces", true, INSERT)?;
    let mut all = blocks(p, INSERT)?;
    if index >= all.len() {
        return Err(bad(INSERT, "the file has no such draft block"));
    }
    let block = all.swap_remove(index);
    if block.dependent > 0 {
        return Err(bad(INSERT, "This draft block is not independent yet. Insert it with Macro… and a file of measures"));
    }
    place(s, block, names, with_pieces, INSERT)
}

/// Draw a block whose places are all known on the page, for the command `c`: the draft on an
/// artboard, its pieces on a second one beside it, as one undo step.
pub(super) fn place(s: &mut Session, mut block: Block, names: bool, with_pieces: bool, c: &str) -> Result<Value> {
    let done = block.tidy();
    let bounds = block.bounds().ok_or_else(|| bad(c, "This draft block has no lines"))?;
    let name = if block.name.is_empty() { "Grundschnitt".to_owned() } else { block.name.clone() };
    let need = bounds.size() * PT_PER_CM + craft_geom::Size::new(2.0 * MARGIN * PT_PER_CM, 2.0 * MARGIN * PT_PER_CM);
    if !(need.width < 16_000.0 && need.height < 16_000.0) {
        return Err(bad(c, "This draft block is too large for an artboard"));
    }
    let size = craft_geom::Size::new(need.width.max(SHEET.0).ceil(), need.height.max(SHEET.1).ceil());

    let fresh = s.active().is_none();
    if fresh {
        s.execute("file.new", &json!({ "name": name, "width": size.width, "height": size.height, "units": "Centimeters" }))?;
    }
    let active = parts::active_artboard(s.doc()?);
    let doc = &s.doc()?.doc;
    let empty = doc.artboards.get(active).filter(|a| a.rect.width() >= need.width && a.rect.height() >= need.height && !parts::has_art(doc, a.rect));
    let taken = empty.map(|a| a.rect);
    let sheet = taken.unwrap_or_else(|| {
        let from = doc.artboards.get(active).or_else(|| doc.artboards.first()).map_or(Point::ZERO, |a| a.rect.origin());
        Rect::from_origin_size(from + beside_artboards(doc, Rect::from_origin_size(from, size)), size)
    });
    let corner = sheet.origin().to_vec2() / PT_PER_CM + craft_geom::Vec2::new(MARGIN, MARGIN);
    let block = block.turned(Affine::translate(corner - bounds.origin().to_vec2()));

    let of = |c: &block::Cutout| DraftPiece {
        name: Some(c.name.clone()),
        known_as: Some(c.name.clone()),
        outline: c.outline.clone(),
        edge: None,
        inner: c.inner.iter().map(|i| (i.line.clone(), i.dashed.into())).collect(),
        notches: c.notches.clone(),
        finished: false,
    };
    let untold = block.untold;
    let pieces: Vec<DraftPiece> = block.pieces.iter().map(of).collect();

    // A line that may lie on all pieces needs no note.
    let of = |l: &block::Drawn| {
        let names = l.of.iter().filter_map(|i| block.pieces.get(*i)).map(|p| p.name.clone());
        if l.of.len() < block.pieces.len() { names.collect() } else { vec![] }
    };
    let construction: Vec<Construction> =
        block.lines.iter().map(|l| Construction { line: l.line.clone(), dashed: l.dashed, from: None, of: of(l) }).collect();

    let texts = if names { label_texts(s, &block, c)? } else { vec![] };
    let parent = s.doc()?.target_parent()?;
    let (id, draft, index, made) = s.edit("Insert Basic Block", |d, sel| {
        let draft = if taken.is_some() {
            if let Some(board) = d.artboards.get_mut(active) {
                board.name.clone_from(&name);
            }
            active
        } else {
            layout::add_artboard(d, name.clone(), sheet)
        };
        let mut children = vec![];
        for l in &construction {
            let mut n = take::drawn(d, &l.line, HAIR, l.dashed);
            if !l.of.is_empty() {
                bridge::set_data(&mut n, bridge::OF, Some(l.of.join("\n")));
            }
            children.push(Arc::new(n));
        }
        for (text, at) in texts {
            let mut n = Node::new(d.alloc_id(), NodeKind::Text(Box::new(text)));
            n.appearance = Appearance::default().into();
            n.transform(Affine::translate(at.to_vec2()), Scaling::default());
            children.push(Arc::new(n));
        }
        let id: NodeId = d.alloc_id();
        let mut group = Node::group(id, children);
        group.name = Some(name);
        d.insert(parent, usize::MAX, group)?;
        let lines: Vec<Line> = block.lines.iter().map(|l| l.line.clone()).collect();
        take::keep(d, id, &pieces, &lines)?;
        sel.clear();
        if pieces.is_empty() || !with_pieces {
            return Ok((id, draft, draft, vec![]));
        }
        let (index, by) = take::next_step(d, sheet);
        let made = take::write(d, parent, &pieces, &construction, by)?;
        Ok((id, draft, index, made))
    })?;
    take::activate(s, index)?;
    let mut out = json!({ "id": id.0, "index": index, "draft": draft, "pieces": take::told(&made), "doubles": done.doubles, "moved": done.moved, "farthest": done.farthest });
    if untold > 0 {
        out["warning"] = json!("Some pieces of the file could not be read. The draft is complete");
    } else if done.moved > 0 && made.is_empty() {
        // The pieces are exact, however the draft's lines meet.
        out["warning"] = json!("Some lines did not quite meet and were joined");
    }
    Ok(out)
}

/// The names of the block's points as text, each with the place it goes to (pt).
fn label_texts(s: &Session, block: &Block, c: &str) -> Result<Vec<(TextObject, Point)>> {
    let style = new_type_style(s, &json!({ "size": NAMES }), c)?;
    let system = s.doc()?.doc.setup.system_layout;
    let text = |l: &block::Label| {
        let mut object = TextObject::point(Point::ZERO, &l.name, style.clone());
        object.system_layout = system;
        super::super::typecmd::refresh_bounds(&mut object);
        (object, to_pt(l.at))
    };
    Ok(block.labels.iter().map(text).collect())
}
