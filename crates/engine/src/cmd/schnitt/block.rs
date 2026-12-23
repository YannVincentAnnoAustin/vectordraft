//! Basic blocks from pattern files: the draft blocks of an `.sm2d` file that were made independent
//! there, each inserted on an artboard of its own.

use std::sync::Arc;

use craft_geom::{Affine, PathData, Point, Rect};
use schnitt_kern::block::{self, Block};
use serde_json::{Value, json};
use vectorcraft_color::Paint;
use vectorcraft_doc::{Appearance, Dash, Node, NodeId, NodeKind, Scaling, TextObject};
use vectorcraft_tools::schnitt::bridge::{PT_PER_CM, subpath_of, to_pt};

use super::super::create::new_type_style;
use super::super::fileio::read_file_head;
use super::super::panelcmds::beside_artboards;
use super::super::{CommandSpec, always, bad, cmd, str_param, switch_or};
use super::{HAIR, MARGIN, SHEET, black, layout, parts};
use crate::{Result, Session};

const LIST: &str = "schnitt.blocks";
const INSERT: &str = "schnitt.insertBlock";
/// The largest pattern file that is read.
const MOST_BYTES: usize = 32 << 20;
/// The size of the names of points (pt).
const NAMES: f64 = 9.0;
/// The dashes of construction lines (pt).
const DASHES: [f64; 2] = [6.0, 4.0];

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            query "schnitt.blocks",
            "Basic Blocks in File",
            [],
            None,
            "{path: a pattern file (.sm2d), or data: its text} → {blocks: [{index, name, lines, points, free: whether it can be inserted (nothing in it hangs on a formula or on another object), width, height: cm}]}",
            always,
            list
        ),
        cmd!(
            "schnitt.insertBlock",
            "Insert Basic Block",
            [],
            None,
            "{path: a pattern file (.sm2d), or data: its text, block?: index=0, names?: whether the names of its points are written (true)} draws the lines of an independent draft block at their true size, in a group on an artboard of its own; an empty active artboard that is large enough is taken. Without an open document it makes one in centimetres first. Lines that lie twice on each other are drawn once, and ends that miss a line by less than 1 mm are moved onto it → {id: the group, index: the artboard's, doubles, moved: how many ends were moved, farthest: cm, warning?}",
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
        json!({ "index": index, "name": b.name, "lines": b.lines.len(), "points": b.labels.len(), "free": b.dependent == 0 && !b.lines.is_empty(), "width": size.width, "height": size.height })
    };
    Ok(json!({ "blocks": blocks.iter().enumerate().map(of).collect::<Vec<_>>() }))
}

fn insert(s: &mut Session, p: &Value) -> Result<Value> {
    let index = match p.get("block") {
        None | Some(Value::Null) => 0,
        Some(v) => v.as_u64().and_then(|i| usize::try_from(i).ok()).ok_or_else(|| bad(INSERT, "`block` must be the number of a draft block"))?,
    };
    let names = switch_or(p, "names", true, INSERT)?;
    let mut all = blocks(p, INSERT)?;
    if index >= all.len() {
        return Err(bad(INSERT, "the file has no such draft block"));
    }
    let mut block = all.swap_remove(index);
    if block.dependent > 0 {
        return Err(bad(INSERT, "This draft block is not independent yet. Make it independent in Seamly, save it and choose the file again"));
    }
    let done = block.tidy();
    let bounds = block.bounds().ok_or_else(|| bad(INSERT, "This draft block has no lines"))?;
    let name = if block.name.is_empty() { "Grundschnitt".to_owned() } else { block.name.clone() };
    let need = bounds.size() * PT_PER_CM + craft_geom::Size::new(2.0 * MARGIN * PT_PER_CM, 2.0 * MARGIN * PT_PER_CM);
    if !(need.width < 16_000.0 && need.height < 16_000.0) {
        return Err(bad(INSERT, "This draft block is too large for an artboard"));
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

    let texts = if names { label_texts(s, &block)? } else { vec![] };
    let parent = s.doc()?.target_parent()?;
    let (id, index) = s.edit("Insert Basic Block", |d, sel| {
        let index = if taken.is_some() {
            if let Some(board) = d.artboards.get_mut(active) {
                board.name.clone_from(&name);
            }
            active
        } else {
            layout::add_artboard(d, name.clone(), sheet)
        };
        let mut children = vec![];
        for drawn in &block.lines {
            let id = d.alloc_id();
            let mut look = Appearance::basic(Paint::None, black(), HAIR);
            if let Some(stroke) = look.stroke_mut().filter(|_| drawn.dashed) {
                stroke.dash = Some(Dash { pattern: DASHES.to_vec(), ..Dash::default() });
            }
            children.push(Arc::new(Node::path(id, PathData::single(subpath_of(&drawn.line)), look)));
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
        sel.clear();
        Ok((id, index))
    })?;
    let st = s.doc_mut()?;
    st.active_artboard = st.doc.artboards.get(index).map(|a| a.id);
    let mut out = json!({ "id": id.0, "index": index, "doubles": done.doubles, "moved": done.moved, "farthest": done.farthest });
    if done.moved > 0 {
        out["warning"] = json!("Some lines did not quite meet and were joined");
    }
    Ok(out)
}

/// The names of the block's points as text, each with the place it goes to (pt).
fn label_texts(s: &Session, block: &Block) -> Result<Vec<(TextObject, Point)>> {
    let style = new_type_style(s, &json!({ "size": NAMES }), INSERT)?;
    let system = s.doc()?.doc.setup.system_layout;
    let text = |l: &block::Label| {
        let mut object = TextObject::point(Point::ZERO, &l.name, style.clone());
        object.system_layout = system;
        super::super::typecmd::refresh_bounds(&mut object);
        (object, to_pt(l.at))
    };
    Ok(block.labels.iter().map(text).collect())
}
