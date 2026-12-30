//! Which pieces count as finished ones in a pattern that is kept in steps: the newest state of each, wherever it
//! lies, or those of a step that was chosen. Hidden steps do not count.

use std::collections::HashSet;
use std::sync::Arc;

use serde_json::Value;
use vectorcraft_doc::{Document, Node, NodeId, NodeKind};
use vectorcraft_tools::schnitt::{bridge, steps};

use super::super::bad;
use crate::Result;

/// Is the pattern of `d` kept in steps?
pub(super) fn in_steps(d: &Document) -> bool {
    steps::steps(d).next().is_some()
}

/// The index of the artboard of the step that `step` in `p` names; none when it names none.
pub(super) fn chosen_step(d: &Document, p: &Value, command: &str) -> Result<Option<usize>> {
    let Some(given) = p.get("step").filter(|v| !v.is_null()) else { return Ok(None) };
    let index = given.as_u64().and_then(|i| usize::try_from(i).ok()).filter(|i| steps::number(d, *i).is_some());
    index.map(Some).ok_or_else(|| bad(command, "`step` must be the index of a step's artboard"))
}

/// Does the piece with this outline belong to a hidden step?
fn hidden(d: &Document, outline: NodeId) -> bool {
    steps::board_of_part(d, outline).and_then(|i| d.artboards.get(i)?.role.step()).is_some_and(|s| s.hidden)
}

/// Has a newer state that counts taken the place of the piece with this outline?
fn superseded(d: &Document, outline: NodeId) -> bool {
    let mut seen = HashSet::new();
    let mut next = steps::replaced_by(d, outline);
    while let Some(id) = next.filter(|id| seen.insert(*id)) {
        if !hidden(d, id) {
            return true;
        }
        next = steps::replaced_by(d, id);
    }
    false
}

/// The newest state of every piece: [`steps::newest`], but a state in a hidden step takes no one's place.
pub(super) fn newest(d: &Document, isolation: Option<NodeId>) -> Vec<NodeId> {
    let mut all = bridge::outlines(d, isolation);
    all.retain(|id| !steps::is_aside(d, *id) && !hidden(d, *id) && !superseded(d, *id));
    all
}

/// As [`newest`], with those that are locked or hidden by themselves: they are not laid out, but missed.
pub(super) fn every_newest(d: &Document) -> Vec<NodeId> {
    let all = steps::objects(d).into_iter().flat_map(|n| steps::pieces_in(d, n));
    all.filter(|id| !hidden(d, *id) && !superseded(d, *id)).collect()
}

/// The pieces of the step with the artboard `index`, old states among them.
pub(super) fn of_step(d: &Document, isolation: Option<NodeId>, index: usize) -> Vec<NodeId> {
    let mut all = bridge::outlines(d, isolation);
    all.retain(|id| !steps::is_aside(d, *id) && !hidden(d, *id) && steps::board_of_part(d, *id) == Some(index));
    all
}

/// Take the former shapes out of `n`: they are for the screen only.
pub(super) fn drop_former_shapes(n: &mut Node) {
    fn any(n: &Node) -> bool {
        n.is_former_shape() || n.children().into_iter().flatten().any(|c| any(c))
    }
    if !any(n) {
        return;
    }
    if let NodeKind::Layer { children, .. } | NodeKind::Group { children, .. } = &mut n.kind {
        children.retain(|c| !c.is_former_shape());
        children.iter_mut().for_each(|c| drop_former_shapes(Arc::make_mut(c)));
    }
}
