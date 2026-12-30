//! The text on a piece: its name, how it is cut, its size and model.

use craft_geom::{Affine, Point};
use serde_json::{Value, json};
use vectorcraft_doc::{Appearance, Document, Node, NodeId, NodeKind, Scaling, TextObject, TextRun};
use vectorcraft_tools::schnitt::bridge;
use vectorcraft_tools::schnitt::label::{COMMAND, Label};

use super::super::create::new_type_style;
use super::super::typecmd::refresh_bounds;
use super::super::{CommandSpec, bad, cmd, has_doc, number_or, str_param, switch_or};
use super::{piece, point};
use crate::{EngineError, Result, Session};

/// The size of a text that is given as it is (pt).
const SIZE: f64 = 24.0;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "schnitt.label",
        "Label Piece",
        [],
        None,
        "{id: the outline of a pattern piece, at?: [x, y] pt (where the text's middle goes; default: where the label is; a piece without one needs it), name?, count?: how often it is cut (0: not said), cut?: \"plain\"|\"fold\"|\"mirrored\", material?, garmentSize?, model?, note?: more lines, height?: cm of the capital letters=0.8 (values not given stay as the label has them), text?: its lines as they are instead (the first one names the piece too), size?: pt=24 (with text), remove?: true} writes on the piece. The label is plain text, one to a piece, keeps its look when it is changed, and goes along with the piece; its name becomes the name of the piece's group → {id: the text, or null}",
        has_doc,
        label
    )]
}

/// What the label is to say, how large its type is (pt) and what it was made of.
struct Wanted {
    text: String,
    size: f64,
    name: String,
    of: Option<Label>,
}

fn wanted(d: &Document, p: &Value, old: Option<NodeId>) -> Result<Option<Wanted>> {
    let given = p.as_object().into_iter().flatten().filter(|(k, v)| Label::has(k) && !v.is_null());
    let mut label = old.and_then(|id| d.node(id)).map(Label::of).unwrap_or_default();
    let mut any = false;
    for (key, value) in given {
        Label::check(key, value).map_err(|e| bad(COMMAND, e))?;
        any |= label.set(key, value);
    }
    if any {
        let text = label.text();
        return if text.is_empty() {
            Err(bad(COMMAND, "a label must say something"))
        } else {
            Ok(Some(Wanted { text, size: label.type_size(), name: label.name.trim().to_owned(), of: Some(label) }))
        };
    }
    let text = str_param(p, "text").map(str::trim).filter(|t| !t.is_empty());
    let Some(text) = text else {
        // Only moved.
        return if old.is_some() { Ok(None) } else { Err(bad(COMMAND, "`text` must be the text to write")) };
    };
    let name = text.lines().next().unwrap_or(text).to_owned();
    Ok(Some(Wanted { text: text.to_owned(), size: number_or(p, "size", SIZE, COMMAND)?, name, of: None }))
}

/// `old` with another text, in its place, its colour and its font.
fn rewritten(old: &TextObject, text: &str, size: f64) -> TextObject {
    let mut t = old.clone();
    let mut style = old.first_style();
    let new = size / old.style_scale().map_or(1.0, |s| s.points);
    style.leading = style.leading.map(|l| l * new / style.size);
    style.size = new;
    t.runs = vec![TextRun::new(text, style)];
    t
}

fn label(s: &mut Session, p: &Value) -> Result<Value> {
    let found = piece(s, p, COMMAND)?;
    let st = s.doc()?;
    if !st.doc.is_editable(found.outline) {
        return Err(bad(COMMAND, "the piece is locked or hidden"));
    }
    let olds: Vec<NodeId> = found.others.iter().map(|(id, _)| *id).filter(|id| st.doc.node(*id).is_some_and(bridge::is_label)).collect();
    if switch_or(p, "remove", false, COMMAND)? {
        s.edit("Remove Label", |d, sel| {
            for old in olds {
                d.remove(old)?;
            }
            sel.prune(d);
            Ok(())
        })?;
        return Ok(json!({ "id": null }));
    }
    let old = olds.first().and_then(|id| st.doc.node(*id));
    let wanted = wanted(&st.doc, p, old.map(|n| n.id))?;
    let centre = |n: &Node| n.geometric_bounds().map_or(Point::ZERO, |b| b.center());
    let at = match old {
        Some(n) if p.get("at").is_none_or(Value::is_null) => centre(n),
        _ => point(p, "at", COMMAND)?,
    };
    let mut node = match (old, &wanted) {
        (Some(n), None) => n.clone(),
        (Some(n), Some(w)) => {
            let mut n = n.clone();
            if let NodeKind::Text(t) = &mut n.kind {
                **t = rewritten(t, &w.text, w.size);
            }
            n
        }
        (None, w) => {
            let (text, size) = w.as_ref().map_or(("", SIZE), |w| (w.text.as_str(), w.size));
            let mut object = TextObject::point(Point::ZERO, text, new_type_style(s, &json!({ "size": size }), COMMAND)?);
            object.system_layout = st.doc.setup.system_layout;
            // Its number is the document's to give.
            let mut n = Node::new(NodeId(0), NodeKind::Text(Box::new(object)));
            n.appearance = Appearance::default().into();
            n
        }
    };
    if let NodeKind::Text(t) = &mut node.kind {
        refresh_bounds(t);
    }
    let middle = centre(&node);
    node.transform(Affine::translate(at - middle), Scaling::default());
    bridge::set_data(&mut node, bridge::MARK, Some(bridge::LABEL.into()));
    if let Some(w) = &wanted {
        match &w.of {
            Some(label) => label.note_on(&mut node),
            None => bridge::set_data(&mut node, bridge::WRITTEN, None),
        }
    }
    let name = wanted.map(|w| w.name).filter(|n| !n.is_empty());
    let id = s.edit("Label Piece", |d, sel| {
        let id = match olds.split_first() {
            Some((id, more)) => {
                *d.node_mut(*id).ok_or(EngineError::NoNode(*id))? = node;
                for old in more {
                    d.remove(*old)?;
                }
                *id
            }
            None => {
                node.id = d.alloc_id();
                super::add_node(d, found.outline, node)?
            }
        };
        if let Some(name) = name {
            // A piece that shares its group is named itself.
            let named = bridge::group_of(d, found.outline).unwrap_or(found.outline);
            if let Some(n) = d.node_mut(named) {
                n.name = Some(name);
            }
        }
        sel.prune(d);
        Ok(id)
    })?;
    Ok(json!({ "id": id.0 }))
}
