//! The steps of a pattern: each change to a piece is one, and the state before stays beside it. A step is
//! an artboard that is never drawn; every piece has noted which one it belongs to, wherever it lies.

use craft_geom::{Point, Rect};
use vectorcraft_doc::{BoardRole, Document, Node, NodeId, NodeKind, Step};

use super::bridge;

/// The object data in which an object of a layer has the id of its step's artboard.
pub const STEP: &str = "schnitt-schritt";
/// The object data in which the outline of an old state has the id of the outline that took its place.
pub const REPLACED: &str = "schnitt-abgeloest";

/// The colours of the steps, over and over again.
pub const COLORS: [[u8; 3]; 8] =
    [[46, 125, 200], [214, 108, 28], [56, 142, 80], [190, 62, 120], [120, 92, 200], [160, 128, 20], [20, 140, 150], [176, 68, 52]];

pub fn color_of(step: Step) -> [u8; 3] {
    COLORS[usize::from(step.color) % COLORS.len()]
}

/// The steps in their order, each with the index of its artboard.
pub fn steps(doc: &Document) -> impl DoubleEndedIterator<Item = (usize, Step)> + '_ {
    doc.artboards.iter().enumerate().filter_map(|(i, a)| a.role.step().map(|s| (i, s)))
}

/// Which step, from 1, the artboard `index` is.
pub fn number(doc: &Document, index: usize) -> Option<usize> {
    steps(doc).position(|(i, _)| i == index).map(|n| n + 1)
}

/// Every object that lies right on a layer.
pub fn objects(doc: &Document) -> Vec<&Node> {
    fn of<'a>(n: &'a Node, out: &mut Vec<&'a Node>) {
        if matches!(n.kind, NodeKind::Layer { .. }) {
            n.children().into_iter().flatten().for_each(|c| of(c, out));
        } else {
            out.push(n);
        }
    }
    let mut out = vec![];
    doc.layers.iter().for_each(|l| of(l, &mut out));
    out
}

/// The object right on a layer that `id` is or lies in.
pub fn object_of(doc: &Document, id: NodeId) -> Option<&Node> {
    doc.layer_object(id)
}

/// The index of the artboard whose step `n`, an object of a layer, has noted.
pub fn noted(doc: &Document, n: &Node) -> Option<usize> {
    let id: u32 = bridge::data(n, STEP)?.parse().ok()?;
    doc.artboards.iter().position(|a| a.id == id && matches!(a.role, BoardRole::Step(_)))
}

pub fn note(n: &mut Node, board: Option<u32>) {
    bridge::set_data(n, STEP, board.map(|id| id.to_string()));
}

/// The index of the artboard that `n`, an object of a layer, belongs to: the one it has noted, or else the
/// one it lies on.
pub fn board_of(doc: &Document, n: &Node) -> Option<usize> {
    noted(doc, n).or_else(|| {
        let at = n.geometric_bounds()?.center();
        doc.artboards.iter().rposition(|a| a.rect.contains(at))
    })
}

/// The index of the artboard that the piece or line `id` belongs to.
pub fn board_of_part(doc: &Document, id: NodeId) -> Option<usize> {
    let noted = object_of(doc, id).and_then(|n| noted(doc, n));
    noted.or_else(|| {
        let at = doc.node(id)?.geometric_bounds()?.center();
        doc.artboards.iter().rposition(|a| a.rect.contains(at))
    })
}

/// The objects of the step with the artboard `index`.
pub fn members(doc: &Document, index: usize) -> Vec<&Node> {
    objects(doc).into_iter().filter(|n| board_of(doc, n) == Some(index)).collect()
}

/// The outlines of the pieces in `n`, an object of a layer, without what is no piece to work on ([`is_aside`]).
pub fn pieces_in(doc: &Document, n: &Node) -> Vec<NodeId> {
    let mut ids = vec![];
    n.walk(&mut |n: &Node| {
        if n.path_data().is_some_and(|p| matches!(p.subpaths.as_slice(), [only] if only.closed)) {
            ids.push(n.id);
        }
    });
    ids.retain(|id| bridge::outline_of(doc, *id) == Some(*id) && !is_aside(doc, *id));
    ids
}

/// The index of the artboard at `p`. Where those of several steps lie on each other, it is the one of the
/// nearest object there.
pub fn board_at(doc: &Document, p: Point) -> Option<usize> {
    let on: Vec<usize> = doc.artboards.iter().enumerate().filter(|(_, a)| a.rect.contains(p)).map(|(i, _)| i).collect();
    if on.len() < 2 || on.iter().all(|i| doc.artboards.get(*i).is_none_or(|a| a.role.step().is_none())) {
        return on.last().copied();
    }
    let far = |b: Rect| {
        let near = Point::new(p.x.clamp(b.x0, b.x1), p.y.clamp(b.y0, b.y1));
        (near.distance(p), b.area())
    };
    let near = objects(doc).into_iter().filter_map(|n| Some((noted(doc, n).filter(|i| on.contains(i))?, far(n.geometric_bounds()?))));
    let nearest = near.min_by(|a, b| a.1.0.total_cmp(&b.1.0).then(a.1.1.total_cmp(&b.1.1)));
    nearest.map(|(i, _)| i).or_else(|| on.last().copied())
}

/// Is the path `id` part of something that is no piece to work on: what was laid out on a sheet, a piece kept in a
/// draft, or a former shape?
pub fn is_aside(doc: &Document, id: NodeId) -> bool {
    let aside = |n: &Node| bridge::data(n, bridge::WHOLE).is_some() || bridge::data(n, bridge::LAID).is_some() || n.is_former_shape();
    doc.ancestry(id).into_iter().flatten().chain([id]).any(|i| doc.node(i).is_some_and(aside))
}

/// The outline that took the place of the old state `outline`, while there is one.
pub fn replaced_by(doc: &Document, outline: NodeId) -> Option<NodeId> {
    let id = NodeId(bridge::data(doc.node(outline)?, REPLACED)?.parse().ok()?);
    doc.node(id).map(|_| id)
}

/// The former shape in the group of the piece with this outline.
pub fn former_shape(doc: &Document, outline: NodeId) -> Option<&Node> {
    let group = doc.node(doc.parent_of(outline)?)?;
    group.children()?.first().map(|n| &**n).filter(|n| n.is_former_shape())
}

/// The newest state of every piece that can be edited, without what was laid out.
pub fn newest(doc: &Document, isolation: Option<NodeId>) -> Vec<NodeId> {
    let mut all = bridge::outlines(doc, isolation);
    all.retain(|id| !is_aside(doc, *id) && replaced_by(doc, *id).is_none());
    all
}
