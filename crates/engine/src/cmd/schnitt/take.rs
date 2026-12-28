//! Pieces taken from a loose draft: copies of all its pieces on the next step's artboard, so that
//! they can be changed while the draft stays as it is.

use std::sync::Arc;

use craft_geom::{Affine, Rect, Vec2};
use schnitt_kern::Line;
use schnitt_kern::draft::{lines_on, off};
use serde_json::{Value, json};
use vectorcraft_color::Paint;
use vectorcraft_doc::{Appearance, Dash, Document, Node, NodeId};
use vectorcraft_tools::schnitt::bridge::{self, PT_PER_CM, to_cm};
use vectorcraft_tools::schnitt::copy::NO_AREA;
use vectorcraft_tools::schnitt::draft::{Construction, Draft, DraftPiece, Drawn, Stroked, draft_without};
use vectorcraft_tools::schnitt::profile;

use super::super::panelcmds::beside_artboards;
use super::super::{CommandSpec, bad, cmd, has_doc, id_param, switch_or};
use super::{HAIR, MARGIN, black, layout, line_path, marks, parts, point};
use crate::{Result, Session};

const COMMAND: &str = "schnitt.take";
/// The dashes of construction lines (pt).
pub(super) const DASHES: [f64; 2] = [6.0, 4.0];
/// What the outline of a piece is called.
const OUTLINE: &str = "Umriss";
/// What a piece is called whose name is not known.
pub(super) const UNNAMED: &str = "Schnittteil";
pub(super) const STRIPS: &str = "Narrow strips along the edge were left out. Check the outline of the pieces";

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "schnitt.take",
        "Take Pieces from Draft",
        [],
        None,
        "{at: [x, y] pt, anywhere on the artboard of a loose draft, lines?: bool=true (the draft's construction lines on the pieces come along), cut?: the id of a line of the draft that a piece is to be cut along, so that it bounds no piece} copies all pieces of the draft onto a new artboard for the next step, in the same arrangement, and makes it the active artboard. A basic block from a file knows its pieces exactly; otherwise they are what the solid lines enclose. The draft stays as it is → {index: the new artboard's, by: [x, y] pt (how far the copies are from the draft), pieces: [{id: the group, outline, name}], warning?}",
        has_doc,
        take
    )]
}

fn take(s: &mut Session, p: &Value) -> Result<Value> {
    let at = point(p, "at", COMMAND)?;
    let with_lines = switch_or(p, "lines", true, COMMAND)?;
    let st = s.doc()?;
    let draft = draft_without(&st.doc, st.isolation, at, id_param(p, "cut"));
    if draft.pieces.is_empty() {
        return Err(bad(COMMAND, NO_AREA));
    }
    onto_step(s, "Take Pieces from Draft", &draft, &draft.pieces, with_lines)
}

/// Copy `pieces` of `draft` onto a new artboard for the next step, at the places they have on the
/// draft's own, and make it the active one.
pub(super) fn onto_step(s: &mut Session, label: &str, draft: &Draft, pieces: &[DraftPiece], with_lines: bool) -> Result<Value> {
    let from = sheet_of(&s.doc()?.doc, draft);
    let parent = s.doc()?.target_parent()?;
    let lines: &[Construction] = if with_lines { &draft.lines } else { &[] };
    let (made, by, index) = s.edit(label, |d, sel| {
        let (index, by) = next_step(d, from);
        let made = write(d, parent, pieces, lines, by)?;
        sel.clear();
        Ok((made, by, index))
    })?;
    activate(s, index)?;
    let mut out = json!({ "index": index, "by": [by.x, by.y], "pieces": told(&made) });
    if draft.strips > 0 {
        out["warning"] = json!(STRIPS);
    }
    Ok(out)
}

/// The artboard of the draft, or room around its lines when it is on none.
pub(super) fn sheet_of(d: &Document, draft: &Draft) -> Rect {
    use craft_geom::kurbo::Shape;
    let board = draft.board.and_then(|i| d.artboards.get(i)).map(|a| a.rect);
    board.unwrap_or_else(|| {
        let boxes = draft.lines.iter().map(|l| (Affine::scale(PT_PER_CM) * l.line.to_path()).bounding_box());
        boxes.reduce(|a, b| a.union(b)).unwrap_or_default().inflate(MARGIN * PT_PER_CM, MARGIN * PT_PER_CM)
    })
}

/// Add an artboard as large as `from` for the next step: its number, and how far it is from `from`.
pub(super) fn next_step(d: &mut Document, from: Rect) -> (usize, Vec2) {
    let by = beside_artboards(d, from);
    let index = layout::add_artboard(d, String::new(), from + by);
    let name = parts::step_name(d);
    if let Some(board) = d.artboards.get_mut(index) {
        board.name = name;
    }
    (index, by)
}

pub(super) fn activate(s: &mut Session, index: usize) -> Result<()> {
    let st = s.doc_mut()?;
    st.active_artboard = st.doc.artboards.get(index).map(|a| a.id);
    Ok(())
}

/// A piece written into the document.
pub(super) struct Made {
    pub group: NodeId,
    pub outline: NodeId,
    pub name: String,
}

pub(super) fn told(made: &[Made]) -> Vec<Value> {
    made.iter().map(|m| json!({ "id": m.group.0, "outline": m.outline.0, "name": m.name })).collect()
}

/// Draw `pieces` moved by `by` (pt), each as a group with its darts, the parts of `lines` on it and
/// its notches.
pub(super) fn write(d: &mut Document, parent: Option<NodeId>, pieces: &[DraftPiece], lines: &[Construction], by: Vec2) -> Result<Vec<Made>> {
    let to = Affine::translate(to_cm(by.to_point()).to_vec2());
    let mut out = vec![];
    for piece in pieces {
        let lines: Vec<&Construction> = lines.iter().filter(|l| l.goes_on(piece)).collect();
        let plain: Vec<Line> = lines.iter().map(|l| l.line.clone()).collect();
        let own: Vec<Line> = piece.inner.iter().map(|(l, _)| l.clone()).collect();
        let construction = lines_on(&piece.outline, &own, &plain)
            .into_iter()
            .map(|(l, i)| (l, lines.get(i).map_or_else(Drawn::default, |l| Drawn { dashed: l.dashed, from: l.from })));
        let inner: Vec<Stroked> = piece.inner.iter().cloned().chain(construction).map(|(l, drawn)| (l.turned(to), drawn)).collect();
        let name = piece.name.clone().filter(|n| !n.is_empty()).unwrap_or_else(|| UNNAMED.into());
        let (group, outline) = group_with(d, &name, (&piece.outline.turned(to), piece.edge), &inner);
        let id = group.id;
        d.insert(parent, usize::MAX, group)?;
        for at in &piece.notches {
            marks::add_notch(d, outline, &piece.outline.turned(to), None, to * *at)?;
        }
        out.push(Made { group: id, outline, name });
    }
    Ok(out)
}

/// A group called `name` with an outline, which looks like the path `look` if there is one, and the lines on it,
/// and the outline's id.
fn group_with(d: &mut Document, name: &str, (outline, look): (&Line, Option<NodeId>), inner: &[Stroked]) -> (Node, NodeId) {
    let mut edge = drawn(d, outline, 1.0, false);
    dress(d, &mut edge, look);
    let id = edge.id;
    let mut children = vec![Node { name: Some(OUTLINE.into()), ..edge }];
    for (line, how) in inner {
        let mut n = drawn(d, line, HAIR, how.dashed);
        dress(d, &mut n, how.from);
        if line.closed {
            bridge::set_data(&mut n, bridge::INNER, Some("1".into()));
        }
        children.push(n);
    }
    let mut group = Node::group(d.alloc_id(), children.into_iter().map(Arc::new).collect());
    group.name = Some(name.into());
    (group, id)
}

/// Give the line `n` the stroke and the line profile of path `from`.
fn dress(d: &Document, n: &mut Node, from: Option<NodeId>) {
    let Some(from) = from.and_then(|id| d.node(id)) else { return };
    if let (Some(to), Some(stroke)) = (n.appearance.stroke_mut(), from.appearance.stroke()) {
        to.clone_from(stroke);
    }
    n.appearance = (*n.appearance).clone().without_pressure().into();
    profile::note(n, profile::profile_of(from));
}

/// A black line `width` pt wide.
pub(super) fn drawn(d: &mut Document, line: &Line, width: f64, dashed: bool) -> Node {
    let mut look = Appearance::basic(Paint::None, black(), width);
    if dashed {
        dash(&mut look);
    }
    line_path(d.alloc_id(), line, look)
}

/// Make the stroke dashed as construction lines are.
pub(super) fn dash(look: &mut Appearance) {
    if let Some(stroke) = look.stroke_mut() {
        stroke.dash = Some(Dash { pattern: DASHES.to_vec(), ..Dash::default() });
    }
}

/// Keep `pieces` in the group of a draft, hidden, so that they can be taken from it exactly later.
/// `lines` are the draft's.
pub(super) fn keep(d: &mut Document, draft: NodeId, pieces: &[DraftPiece], lines: &[Line]) -> Result<()> {
    for (made, piece) in write(d, Some(draft), pieces, &[], Vec2::ZERO)?.iter().zip(pieces) {
        let off = off(&piece.outline, lines);
        if let Some(n) = d.node_mut(made.group) {
            bridge::set_data(n, bridge::WHOLE, Some(off.to_string()));
            n.visible = false;
        }
    }
    Ok(())
}
