//! What a change to the pattern leaves behind. The piece that changed goes on in a new step, right of
//! everything, and a copy of what it was takes its old place. All of it belongs to the undo step of the change.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use craft_geom::{Affine, Point, Rect, Vec2};
use schnitt_kern::book::{Entry, Group};
use schnitt_kern::{Line, change};
use serde_json::Value;
use vectorcraft_color::{Color, Paint};
use vectorcraft_doc::{Appearance, BoardRole, Document, FORMER_SHAPE, Node, NodeId, NodeKind, Scaling, Step};
use vectorcraft_tools::schnitt::book::read;
use vectorcraft_tools::schnitt::bridge::{self, Found, PT_PER_CM};
use vectorcraft_tools::schnitt::steps::{self, REPLACED, STEP};

use super::super::{HAIR, cloth, layout, take};
use crate::Result;

/// Between two steps, and between what is added to a step and what is in it (cm).
pub(super) const BETWEEN: f64 = 12.0;
const BESIDE: f64 = 4.0;
/// Around the pieces of a step (cm).
const AROUND: f64 = 2.0;
/// Of so many pieces the text of a step says what became of them.
const TOLD: usize = 3;
/// What the former shape of a piece is called.
const FORMER: &str = "Vorher";

/// How the interface speaks: its translation, and how it writes a number of centimetres.
#[derive(Clone, Copy, Debug)]
pub struct Words {
    pub say: fn(&str) -> String,
    pub number: fn(f64) -> String,
}

impl Default for Words {
    fn default() -> Self {
        Self { say: str::to_owned, number: |v| format!("{}", (v * 10.0).round() / 10.0) }
    }
}

/// The edit that a step comes from.
pub(crate) struct Edit {
    /// It was made by hand, not by a function: only a piece that is part of the pattern counts.
    pub by_hand: bool,
    /// A change makes a new step. Without it, only what is new is put into the steps there are.
    pub anew: bool,
    /// Is a pattern kept in steps at all, also when a change goes into the piece itself?
    pub kept: bool,
    /// What was done, for the name of the step; none when the command named it.
    pub text: Option<String>,
    pub words: Words,
    /// What is new came from another document: its notes are about that one.
    pub foreign: bool,
    /// What is gone was cut, and may come back.
    pub cut: bool,
}

/// A step that an edit made or went into.
#[derive(Clone, Debug, PartialEq)]
pub struct NewStep {
    /// The index of its artboard, and that one's id.
    pub index: usize,
    pub board: u32,
    /// How far the pieces that changed moved from where they were (pt). Nothing when only new ones came.
    pub by: Option<Vec2>,
    /// The outlines of the pieces that changed and moved so far, and how much farther each went to stay clear of the
    /// others (pt). One that went no farther comes first.
    pub moved: Vec<(NodeId, Vec2)>,
    /// The box around the pieces that changed and the new ones (pt).
    pub bounds: Rect,
}

/// What [`follow`] did to the document.
pub(crate) enum Followed {
    /// Nothing: the edit has nothing to do with a pattern.
    Not,
    /// The pieces stay in the steps they are in.
    Kept,
    Step(NewStep),
}

/// Whether the command `id` changes pieces by hand rather than as a function does. None for one that leaves the steps
/// to themselves, or takes the document back or forth.
pub(crate) fn how(id: &str, params: &Value) -> Option<bool> {
    const BY_HAND: [&str; 3] = ["schnitt.point", "schnitt.curve", "schnitt.pointKind"];
    // These make steps themselves, or only write on a piece.
    const ASIDE: [&str; 11] = [
        "schnitt.step",
        "schnitt.toStep",
        "schnitt.stepSet",
        "schnitt.stepRemove",
        "schnitt.stepMerge",
        "schnitt.stepMove",
        "schnitt.autoStep",
        "schnitt.layout",
        "schnitt.partsList",
        "edit.undo",
        "edit.redo",
    ];
    // Each edit of a group was looked at when it was made.
    if ASIDE.contains(&id) || id.starts_with("edit.undoGroup") || (id.starts_with("file.") && id != "file.place") {
        return None;
    }
    if id == "command.batch" {
        let steps = params["commands"].as_array().into_iter().flatten().filter_map(|s| s["command"].as_str());
        // One that leaves the steps to themselves takes nothing from what the others do.
        let all: Vec<bool> = steps.filter_map(|id| how(id, &Value::Null)).collect();
        return (!all.is_empty()).then(|| all.into_iter().all(|by_hand| by_hand));
    }
    Some(!id.starts_with("schnitt.") || BY_HAND.contains(&id))
}

/// What the step is called that the command `id` makes, whose undo step is called `label`.
pub(crate) fn text_of(id: &str, params: &Value, label: &str, by_hand: bool, words: Words) -> Option<String> {
    if by_hand {
        return Some((words.say)("Changed by hand"));
    }
    // What came is the draft, which has a step of its own, and its pieces.
    if matches!(id, "schnitt.insertBlock" | "schnitt.macro") {
        return Some((words.say)("Pieces of the Basic Block"));
    }
    let own = (words.say)(label);
    if id != "schnitt.book" {
        return Some(own);
    }
    let group = params["group"].as_str().and_then(Group::of)?;
    let kind = params["kind"].as_str().and_then(|k| group.kind(k))?;
    // What was chosen, and the measures that are not as usual.
    let values = params["values"].as_object().into_iter().flatten().filter_map(|(key, v)| {
        let field = kind.field(key)?;
        let n = read(field, v).ok()?;
        match field.entry {
            Entry::Choice(all) => all.iter().find(|(k, _)| Some(*k) == v.as_str()).map(|(_, name)| (words.say)(name)),
            Entry::Number { .. } if (n - field.start()).abs() > 1e-6 => Some(format!("{} {}", (words.say)(field.label), (words.number)(n))),
            Entry::Number { .. } | Entry::Tick(_) => None,
        }
    });
    let values: Vec<String> = values.take(TOLD).collect();
    Some(if values.is_empty() { own } else { format!("{own} ({})", values.join(", ")) })
}

/// The objects on `d`'s layers that are not the same ones on `other`'s.
fn touched<'a>(d: &'a Document, other: &Document) -> Vec<&'a Node> {
    let same: HashSet<*const Node> = steps::objects(other).into_iter().map(std::ptr::from_ref).collect();
    steps::objects(d).into_iter().filter(|n| !same.contains(&std::ptr::from_ref(*n))).collect()
}

/// The pieces in `objects`.
fn pieces(d: &Document, objects: &[&Node]) -> Vec<Found> {
    let mut ids = vec![];
    for n in objects {
        n.walk(&mut |n: &Node| {
            if n.path_data().is_some_and(|p| matches!(p.subpaths.as_slice(), [only] if only.closed)) {
                ids.push(n.id);
            }
        });
    }
    let found = ids.into_iter().filter(|id| bridge::outline_of(d, *id) == Some(*id) && !steps::is_aside(d, *id));
    found.filter_map(|id| bridge::piece_of(d, id)).collect()
}

/// Has the document anything that the pattern-cutting commands made?
fn is_pattern(d: &Document) -> bool {
    let mut any = false;
    d.walk(|n| any |= n.extras().attrs.as_ref().is_some_and(|a| a.data.iter().any(|(k, _)| k.starts_with("schnitt-"))));
    any
}

/// Is there a step yet?
fn has_steps(d: &Document) -> bool {
    steps::steps(d).next().is_some()
}

/// The next step's look.
fn look(d: &Document, by_hand: bool) -> Step {
    let last = steps::steps(d).next_back().map(|(_, s)| s.color);
    let count = u8::try_from(steps::COLORS.len()).unwrap_or(1);
    Step { color: last.map_or(0, |c| (c + 1) % count), by_hand, hidden: false }
}

/// Make the artboard `index` a step, unless it is one.
pub(super) fn make_step(d: &mut Document, index: usize, by_hand: bool) {
    let step = look(d, by_hand);
    if let Some(board) = d.artboards.get_mut(index).filter(|a| a.role.step().is_none()) {
        board.role = BoardRole::Step(step);
    }
}

/// Put the pattern `d`, that comes from before there were steps, into steps. Nothing moves.
pub(crate) fn open(d: &mut Document) {
    if is_pattern(d) && !has_steps(d) {
        let all: Vec<NodeId> = steps::objects(d).iter().map(|n| n.id).collect();
        forget(d, &all, true);
        let old = d.clone();
        adopt(d, &old);
        link(d);
        settle(d);
    }
}

/// Take the notes out of the objects `ids` and all in them that say which state is newer, and with `all` those about
/// the step, too. Were there any?
fn forget(d: &mut Document, ids: &[NodeId], all: bool) -> bool {
    let mut noted = vec![];
    for n in ids.iter().filter_map(|id| d.node(*id)) {
        let keys = [REPLACED, STEP];
        n.walk(&mut |n: &Node| {
            if keys.into_iter().take(if all { 2 } else { 1 }).any(|k| bridge::data(n, k).is_some()) {
                noted.push(n.id);
            }
        });
    }
    let any = !noted.is_empty();
    for id in noted {
        if let Some(n) = d.node_mut(id) {
            bridge::set_data(n, REPLACED, None);
            if all {
                steps::note(n, None);
            }
        }
    }
    any
}

/// Pages were copies of the one before: a piece counts as the older state of the next one with its name, or, without a
/// name, of the one that lies at the same place of the next page in the same shape.
fn link(d: &mut Document) {
    struct Old {
        outline: NodeId,
        name: Option<String>,
        /// On its page (cm).
        line: Line,
    }
    let name = |id| bridge::name_of(d, id).filter(|n| !n.is_empty() && *n != take::UNNAMED).map(str::to_owned);
    let page = |(i, _): (usize, Step)| {
        let from = d.artboards.get(i).map(|a| -a.rect.origin().to_vec2() / PT_PER_CM).unwrap_or_default();
        let one = |f: Found| Old { outline: f.outline, name: name(f.outline), line: f.piece.outline.turned(Affine::translate(from)) };
        pieces(d, &steps::members(d, i)).into_iter().map(one).collect::<Vec<_>>()
    };
    let pages: Vec<Vec<Old>> = steps::steps(d).map(page).collect();
    let only = |page: &[Old], name: &str| {
        let mut same = page.iter().filter(|o| o.name.as_deref() == Some(name));
        same.next().filter(|_| same.next().is_none()).map(|o| o.outline)
    };
    let mut links = vec![];
    for (i, page) in pages.iter().enumerate() {
        for old in page {
            let next = match &old.name {
                Some(name) => only(page, name).and_then(|_| pages.iter().skip(i + 1).find_map(|p| only(p, name))),
                None => pages.get(i + 1).and_then(|p| {
                    let there = |o: &&Old| {
                        o.name.is_none() && change::same_lines(std::slice::from_ref(&old.line), std::slice::from_ref(&o.line), Affine::IDENTITY)
                    };
                    p.iter().find(there).map(|o| o.outline)
                }),
            };
            links.extend(next.map(|next| (old.outline, next)));
        }
    }
    for (old, next) in links {
        set(d, old, Some(next));
    }
}

/// Make every page of `d` with something on it in `old` a step, in their order. Nothing moves.
pub(super) fn adopt(d: &mut Document, old: &Document) {
    let lists = d.artboards.iter().enumerate().filter(|(_, a)| a.name.starts_with(cloth::NAME)).map(|(i, _)| i);
    let lists: Vec<usize> = lists.filter(|i| steps::members(d, *i).into_iter().all(|n| steps::pieces_in(d, n).is_empty())).collect();
    let sheets = layout::sheet_boards(d);
    for i in sheets.into_iter().chain(lists) {
        if let Some(board) = d.artboards.get_mut(i) {
            board.role = BoardRole::Sheet;
        }
    }
    let used: HashSet<u32> = steps::objects(old)
        .into_iter()
        .filter_map(|n| n.geometric_bounds())
        .filter_map(|b| old.artboards.iter().rfind(|a| a.rect.contains(b.center())))
        .map(|a| a.id)
        .collect();
    for i in 0..d.artboards.len() {
        if d.artboards.get(i).is_some_and(|a| used.contains(&a.id) && a.role == BoardRole::Page) {
            make_step(d, i, false);
        }
    }
}

fn bounds_of(d: &Document, id: NodeId) -> Option<Rect> {
    let found = bridge::piece_of(d, id)?;
    let own = d.node(id)?.geometric_bounds()?;
    let cut = found.cutting.and_then(|c| d.node(c)).and_then(Node::geometric_bounds);
    Some(cut.map_or(own, |c| c.union(own)))
}

fn around(d: &Document, ids: &[NodeId]) -> Option<Rect> {
    ids.iter().filter_map(|id| bounds_of(d, *id)).reduce(|a, b| a.union(b))
}

/// Where everything ends on the right (pt), without the pieces `but`.
fn right_edge(d: &Document, but: &[NodeId]) -> f64 {
    let mut all: Vec<Rect> = d.artboards.iter().map(|a| a.rect).collect();
    for n in steps::objects(d) {
        let mut own = false;
        n.walk(&mut |n: &Node| own |= but.contains(&n.id));
        all.extend(n.geometric_bounds().filter(|_| !own));
    }
    all.into_iter().map(|r| r.x1).fold(f64::NEG_INFINITY, f64::max)
}

/// How much farther each of the pieces goes that move, so that none lies on another because it grew: they keep the
/// distance they had. Each piece with the box around it `before` the change, none for a new one, and `now`.
fn apart(pieces: &[(NodeId, Option<Rect>, Rect)]) -> HashMap<NodeId, Vec2> {
    let mut by: HashMap<NodeId, Vec2> = HashMap::new();
    let span = |r: Rect, down: bool| if down { (r.y0, r.y1) } else { (r.x0, r.x1) };
    for down in [false, true] {
        let mut row: Vec<_> = pieces.iter().collect();
        row.sort_by(|a, b| span(a.1.unwrap_or(a.2), down).0.total_cmp(&span(b.1.unwrap_or(b.2), down).0));
        for (i, (id, was, now)) in row.iter().enumerate() {
            let far = row.iter().take(i).filter_map(|(other, other_was, other_now)| {
                // A new one was put beside the others as they are now.
                let (a, b) = other_was.zip(*was).unwrap_or((*other_now, *now));
                let gap = span(b, down).0 - span(a, down).1;
                let at = |id: &NodeId, r: Rect| r + by.get(id).copied().unwrap_or_default();
                let (a, b) = (at(other, *other_now), at(id, *now));
                let (across, over) = (span(a, !down), span(b, !down));
                let more = span(a, down).1 + gap - span(b, down).0;
                (gap >= 0.0 && across.0 < over.1 && over.0 < across.1 && more > 1e-6).then_some(more)
            });
            if let Some(far) = far.reduce(f64::max) {
                *by.entry(*id).or_default() += if down { Vec2::new(0.0, far) } else { Vec2::new(far, 0.0) };
            }
        }
    }
    by
}

/// All paths and objects of a piece that shares its group with others.
fn parts(found: &Found) -> Vec<NodeId> {
    let mut all: Vec<NodeId> = found.lines.iter().map(|(id, _)| *id).chain(found.others.iter().map(|(id, _)| *id)).chain(found.cutting).collect();
    all.push(found.outline);
    all.sort_unstable();
    all.dedup();
    all
}

/// The objects that are the piece: its group, or its paths and objects in their order.
pub(super) fn roots(d: &Document, found: &Found) -> Vec<NodeId> {
    if let Some(group) = bridge::group_of(d, found.outline).filter(|g| d.node(*g).is_some_and(|n| !n.is_layer())) {
        return vec![group];
    }
    let mut all: Vec<(usize, NodeId)> = parts(found).into_iter().filter_map(|id| Some((d.position(id)?.1, id))).collect();
    all.sort_unstable();
    all.into_iter().map(|(_, id)| id).collect()
}

/// Take a piece out of the document as a group of its own. Says where it was, too.
pub(super) fn take_out(d: &mut Document, found: &Found) -> Result<Option<(Node, Option<NodeId>, usize)>> {
    let ids = roots(d, found);
    let Some((parent, at, _)) = ids.first().and_then(|id| d.position(*id)) else { return Ok(None) };
    let name = bridge::name_of(d, found.outline).unwrap_or(take::UNNAMED).to_owned();
    let mut nodes = vec![];
    for id in &ids {
        nodes.push(d.remove(*id)?);
    }
    let whole = nodes.len() == 1 && nodes.first().is_some_and(|n| n.id != found.outline);
    let node = match nodes.pop() {
        Some(n) if whole => Arc::unwrap_or_clone(n),
        last => {
            nodes.extend(last);
            let id = d.alloc_id();
            Node { name: Some(name), ..Node::group(id, nodes) }
        }
    };
    Ok(Some((node, parent, at)))
}

/// The id that `id` in `n` has in the copy `copy` of it.
pub(super) fn in_copy(n: &Node, copy: &Node, id: NodeId) -> Option<NodeId> {
    if n.id == id {
        return Some(copy.id);
    }
    n.children()?.iter().zip(copy.children()?).find_map(|(a, b)| in_copy(a, b, id))
}

/// Put a copy of the piece `was` of `before` back where it was: at `at` in `parent`. It is the old state
/// of the piece `now` from here on.
fn put_back(d: &mut Document, before: &Document, was: &Found, (parent, at): (Option<NodeId>, usize), now: NodeId) -> Result<()> {
    let parent = parent.filter(|p| d.node(*p).is_some()).or_else(|| d.default_layer());
    let step = steps::object_of(before, was.outline).and_then(|n| steps::board_of(before, n)).and_then(|i| before.artboards.get(i)).map(|a| a.id);
    let on_layer = parent.and_then(|p| d.node(p)).is_none_or(Node::is_layer);
    for (k, id) in roots(before, was).into_iter().enumerate() {
        let Some(n) = before.node(id) else { continue };
        let mut copy = d.reid(n);
        let outline = in_copy(n, &copy, was.outline);
        if on_layer && bridge::data(&copy, bridge::LAID).is_none() {
            steps::note(&mut copy, step);
        }
        d.insert(parent, at.saturating_add(k), copy)?;
        if let Some(outline) = outline {
            // What it took the place of is an older state of this one now.
            let older = replaced(d);
            for (old, _) in older.into_iter().filter(|(_, by)| *by == now) {
                set(d, old, Some(outline));
            }
            // An old state that was changed keeps the newer one it had, which `now` takes the place of ([`takes_over`]).
            let newer = steps::replaced_by(before, was.outline).filter(|id| *id != now && d.node(*id).is_some());
            set(d, outline, Some(newer.unwrap_or(now)));
        }
    }
    Ok(())
}

pub(super) fn set(d: &mut Document, outline: NodeId, by: Option<NodeId>) {
    if d.node(outline).is_some_and(|n| by.is_some() || bridge::data(n, REPLACED).is_some())
        && let Some(n) = d.node_mut(outline)
    {
        bridge::set_data(n, REPLACED, by.map(|id| id.0.to_string()));
    }
}

/// The old states, each with the outline that took its place.
fn replaced(d: &Document) -> Vec<(NodeId, NodeId)> {
    let mut all = vec![];
    d.walk(|n| all.extend(bridge::data(n, REPLACED).and_then(|v| v.parse().ok()).map(|by| (n.id, NodeId(by)))));
    all
}

/// Old states whose newer one is gone: the one that took that one's place counts, or else they are the newest.
/// One whose newer state was cut before keeps the note, for that one to be pasted ([`rejoin`]).
pub(super) fn mend(d: &mut Document, before: &Document, cut: bool) {
    let was: HashMap<NodeId, NodeId> = replaced(before).into_iter().collect();
    for (old, by) in replaced(d) {
        if d.node(by).is_none() && (cut || before.node(by).is_none()) {
            continue;
        }
        let mut next = Some(by);
        // No old state is its own newer one, so this ends after as many steps as there are.
        for _ in 0..=was.len() {
            next = next.filter(|id| d.node(*id).is_none()).map_or(next, |id| was.get(&id).copied());
            if next.is_none_or(|id| d.node(id).is_some()) {
                break;
            }
        }
        let next = next.filter(|id| *id != old && d.node(*id).is_some());
        if next != Some(by) {
            set(d, old, next);
        }
    }
}

/// The pasted pieces `fresh` whose former shape is that of an old state without its newer one: they are that one, cut before.
fn rejoin(d: &mut Document, fresh: &[NodeId]) {
    let alone: Vec<(NodeId, Line)> = replaced(d)
        .into_iter()
        .filter(|(_, by)| d.node(*by).is_none())
        .filter_map(|(old, _)| Some((old, bridge::first_line(d.node(old)?)?)))
        .collect();
    for id in fresh {
        let Some(shape) = steps::former_shape(d, *id).and_then(bridge::first_line) else { continue };
        let same = alone
            .iter()
            .filter(|(old, line)| d.node(*old).is_some_and(|n| steps::replaced_by(d, n.id).is_none()) && change::motion(line, &shape).is_some());
        let same: Vec<NodeId> = same.filter(|(old, _)| bridge::name_of(d, *old) == bridge::name_of(d, *id)).map(|(old, _)| *old).collect();
        if let Some(old) = same.last() {
            set(d, *old, Some(*id));
        }
    }
}

/// `now` was made from an old state: it counts from here on, and the state that was the newest of that piece is an
/// older one. Deleting the step of `now` brings that one back ([`mend`]).
pub(super) fn takes_over(d: &mut Document, now: NodeId) {
    let mut seen = HashSet::new();
    let mut newest = None;
    let mut next = steps::replaced_by(d, now);
    while let Some(id) = next.filter(|id| *id != now && seen.insert(*id)) {
        newest = Some(id);
        next = steps::replaced_by(d, id);
    }
    set(d, now, None);
    if let Some(newest) = newest {
        set(d, newest, Some(now));
    }
}

/// The dashed line that shows what a piece was like.
fn former(d: &mut Document, was: &Node, by: Vec2) -> Node {
    let grey = Paint::solid(Color::rgb(0.55, 0.55, 0.55));
    let mut look = Appearance::basic(Paint::None, grey, HAIR);
    take::dash(&mut look);
    let mut n = Node::path(d.alloc_id(), was.path_data().cloned().unwrap_or_default(), look);
    n.transform(Affine::translate(by), Scaling::default());
    n.name = Some(FORMER.into());
    n.visible = false;
    bridge::set_data(&mut n, FORMER_SHAPE, Some("1".into()));
    n
}

/// Give the piece that the object `id` is the shape `was`, the former one of another state, as its former one.
pub(super) fn set_former_of(d: &mut Document, id: NodeId, was: Option<&Node>) -> Result<()> {
    let Some((parent, at, _)) = d.position(id) else { return Ok(()) };
    let mut n = Arc::unwrap_or_clone(d.remove(id)?);
    set_former(d, &mut n, was, Vec2::ZERO);
    d.insert(parent, at, n)?;
    Ok(())
}

/// Give the group `n` the shape `was` as its former one.
fn set_former(d: &mut Document, n: &mut Node, was: Option<&Node>, by: Vec2) {
    let shape = was.map(|w| former(d, w, by));
    if let NodeKind::Group { children, .. } = &mut n.kind {
        children.retain(|c| !c.is_former_shape());
        if let Some(shape) = shape {
            children.insert(0, Arc::new(shape));
        }
    }
}

/// Make every page a step that something lies on: a draft, say, that came with its pieces.
fn cover(d: &mut Document) {
    let on = |n: &&Node| n.geometric_bounds().and_then(|b| d.artboards.iter().rposition(|a| a.rect.contains(b.center())));
    let mut used: Vec<usize> =
        steps::objects(d).iter().filter(|n| steps::noted(d, n).is_none() && bridge::data(n, bridge::LAID).is_none()).filter_map(on).collect();
    used.retain(|i| d.artboards.get(*i).is_some_and(|a| a.role == BoardRole::Page));
    used.sort_unstable();
    used.dedup();
    used.into_iter().for_each(|i| make_step(d, i, false));
}

/// Let the artboard of every step go around what belongs to it, and give what belongs to none yet to the one it
/// lies on, or else to the nearest.
pub(super) fn settle(d: &mut Document) {
    if !has_steps(d) {
        return;
    }
    cover(d);
    let mut own: HashMap<usize, Rect> = HashMap::new();
    let mut notes = vec![];
    for n in steps::objects(d) {
        let Some(b) = n.geometric_bounds() else { continue };
        let index = steps::noted(d, n).or_else(|| {
            let on = steps::board_of(d, n);
            if bridge::data(n, bridge::LAID).is_some() || on.is_some_and(|i| d.artboards.get(i).is_some_and(|a| a.role.step().is_none())) {
                return None;
            }
            let far = |r: Rect| Point::new(b.center().x.clamp(r.x0, r.x1), b.center().y.clamp(r.y0, r.y1)).distance(b.center());
            let near = || steps::steps(d).filter_map(|(i, _)| Some((i, far(d.artboards.get(i)?.rect)))).min_by(|a, b| a.1.total_cmp(&b.1));
            let index = on.or_else(|| near().map(|(i, _)| i))?;
            notes.push((n.id, d.artboards.get(index)?.id));
            Some(index)
        });
        if let Some(i) = index {
            own.entry(i).and_modify(|r| *r = r.union(b)).or_insert(b);
        }
    }
    for (id, board) in notes {
        if let Some(n) = d.node_mut(id) {
            steps::note(n, Some(board));
        }
    }
    for (i, r) in own {
        let r = r.inflate(AROUND * PT_PER_CM, AROUND * PT_PER_CM);
        if let Some(board) = d.artboards.get_mut(i).filter(|a| a.rect != r) {
            board.rect = r;
        }
    }
}

/// `text` with what became of the pieces: each its former and its present outline.
fn told(text: &str, changed: &[(String, Line, Line)], words: Words) -> String {
    let say = |key: &str, v: f64| (words.say)(key).replace("{cm}", &(words.number)(v.abs()));
    let one = |(name, was, now): &(String, Line, Line)| {
        let (long, wide) = change::grown(was, now);
        let long = long.map(|v| say(if v > 0.0 { "{cm} cm longer" } else { "{cm} cm shorter" }, v));
        let wide = wide.map(|v| say(if v > 0.0 { "{cm} cm wider" } else { "{cm} cm narrower" }, v));
        let all: Vec<String> = long.into_iter().chain(wide).collect();
        if all.is_empty() { None } else { Some(format!("{name} {}", all.join(" · "))) }
    };
    let mut parts: Vec<String> = changed.iter().filter_map(one).collect();
    if parts.len() > TOLD {
        parts.truncate(TOLD);
        parts.push("…".into());
    }
    if parts.is_empty() { text.to_owned() } else { format!("{text}: {}", parts.join(", ")) }
}

/// Does an artboard have a name that nobody gave it?
pub(super) fn unnamed(name: &str) -> bool {
    let rest = ["Schritt", "Artboard", "Zeichenfläche"].into_iter().find_map(|w| name.strip_prefix(w));
    name.is_empty() || rest.is_some_and(|r| r.trim().chars().all(|c| c.is_ascii_digit()))
}

/// The pieces of the step `index` that have a former shape, each with that one, for its text.
fn compared(d: &Document, index: usize) -> Vec<(String, Line, Line)> {
    let all = pieces(d, &steps::members(d, index)).into_iter().filter_map(|f| {
        let was = bridge::first_line(steps::former_shape(d, f.outline)?)?;
        Some((bridge::name_of(d, f.outline).unwrap_or(take::UNNAMED).to_owned(), was, f.piece.outline))
    });
    all.collect()
}

/// A change by hand to a piece that stays in its step went through its former shape as well: that one is as it was.
fn kept_shapes(before: &Document, d: &mut Document, changed: &[(Found, Found)]) -> Result<()> {
    for (_, f) in changed {
        let Some(group) = bridge::group_of(d, f.outline).filter(|_| steps::former_shape(d, f.outline).is_some()) else { continue };
        if let Some(was) = steps::former_shape(before, f.outline) {
            set_former_of(d, group, Some(was))?;
        }
    }
    Ok(())
}

/// The objects `ids` show again: a step with one of them is no hidden one any more.
pub(crate) fn shown_again(d: &mut Document, ids: &[NodeId]) {
    let steps: HashSet<usize> = ids.iter().filter_map(|id| steps::noted(d, steps::object_of(d, *id)?)).collect();
    for i in steps {
        if let Some(BoardRole::Step(step)) = d.artboards.get_mut(i).map(|a| &mut a.role) {
            step.hidden = false;
        }
    }
}

/// What a group held that is gone now belongs to the group's step.
fn handed_down(before: &Document, d: &mut Document, gone: &[&Node]) {
    let mut notes = vec![];
    for group in gone.iter().filter(|n| d.node(n.id).is_none()) {
        let Some(board) = steps::noted(before, group).and_then(|i| before.artboards.get(i)).map(|a| a.id) else { continue };
        for n in group.children().into_iter().flatten() {
            if d.parent_of(n.id).is_none_or(|p| d.node(p).is_some_and(Node::is_layer)) && d.node(n.id).is_some() {
                notes.push((n.id, board));
            }
        }
    }
    for (id, board) in notes {
        if let Some(n) = d.node_mut(id) {
            steps::note(n, Some(board));
        }
    }
}

/// Put what `edit` made of `before` into the steps of `d`.
pub(crate) fn follow(before: &Document, d: &mut Document, edit: &Edit) -> Result<Followed> {
    let (gone, new) = (touched(before, d), touched(d, before));
    if gone.is_empty() && new.is_empty() {
        return Ok(Followed::Not);
    }
    let added: Vec<NodeId> = new.iter().filter(|n| before.node(n.id).is_none()).map(|n| n.id).collect();
    let (gone, new): (Vec<Node>, Vec<NodeId>) = (gone.into_iter().cloned().collect(), new.iter().map(|n| n.id).collect());
    let not = if edit.foreign && forget(d, &added, true) { Followed::Kept } else { Followed::Not };
    let first = !has_steps(d);
    let new: Vec<&Node> = new.iter().filter_map(|id| d.node(*id)).collect();
    let gone: Vec<&Node> = gone.iter().collect();
    let (was, now) = (pieces(before, &gone), pieces(d, &new));
    if first && (!edit.kept || (was.is_empty() && now.is_empty()) || (edit.by_hand && !is_pattern(before))) {
        return Ok(not);
    }
    let shape = |w: &Found, f: &Found| match change::motion(&w.piece.outline, &f.piece.outline) {
        None => true,
        Some(by) => !edit.by_hand && !change::same_lines(&w.piece.inner, &f.piece.inner, by),
    };
    let former = |f: &Found| was.iter().find(|w| w.outline == f.outline);
    let mut changed: Vec<(Found, Found)> = now.iter().filter_map(|f| Some((former(f).filter(|w| shape(w, f))?.clone(), f.clone()))).collect();
    let mut fresh: Vec<NodeId> = now.iter().filter(|f| before.node(f.outline).is_none()).map(|f| f.outline).collect();
    let lost: Vec<Found> = was.iter().filter(|w| d.node(w.outline).is_none()).cloned().collect();
    if first {
        adopt(d, before);
    }
    if edit.by_hand {
        // A shape that was only drawn is no piece yet, and a copy of an old state is one of its own.
        let whole = |f: &Found| f.cutting.is_some() || f.given.is_some() || !f.lines.is_empty() || !f.others.is_empty();
        changed.retain(|(_, f)| bridge::group_of(d, f.outline).is_some() || whole(f));
        fresh.iter().for_each(|id| set(d, *id, None));
        rejoin(d, &fresh);
        fresh.clear();
        kept_shapes(before, d, &changed)?;
        handed_down(before, d, &gone);
    }
    if !edit.anew || (changed.is_empty() && fresh.is_empty()) {
        mend(d, before, edit.cut);
        settle(d);
        return Ok(Followed::Kept);
    }

    // The step they go into: one that the command made for them, a page nothing was on, the last step made by hand, or a new one.
    let on = |id: &NodeId| d.node(*id).and_then(Node::geometric_bounds).and_then(|b| d.artboards.iter().rposition(|a| a.rect.contains(b.center())));
    let boards: Vec<Option<usize>> = fresh.iter().map(on).collect();
    let added = |i: &usize| d.artboards.get(*i).is_some_and(|a| a.role != BoardRole::Sheet && before.artboards.iter().all(|b| b.id != a.id));
    let blank = |i: &usize| changed.is_empty() && d.artboards.get(*i).is_some_and(|a| a.role == BoardRole::Page);
    let own = boards.iter().flatten().copied().find(added).or_else(|| boards.iter().flatten().copied().find(blank));
    let by_hand = steps::steps(d).next_back().filter(|(_, s)| edit.by_hand && s.by_hand && !s.hidden).map(|(i, _)| i);
    let there = |i: usize, id: NodeId| steps::object_of(d, id).and_then(|n| steps::noted(d, n)) == Some(i);
    let stay: Vec<NodeId> = by_hand.map(|i| changed.iter().map(|(_, f)| f.outline).filter(|id| there(i, *id)).collect()).unwrap_or_default();
    changed.retain(|(_, f)| !stay.contains(&f.outline));
    let moving: Vec<NodeId> = changed.iter().map(|(_, f)| f.outline).chain(fresh.iter().copied().filter(|_| own.is_none())).collect();
    let all: Vec<NodeId> = changed.iter().map(|(_, f)| f.outline).chain(stay).chain(fresh.iter().copied()).collect();
    let by = around(d, &moving).map(|r| {
        let gap = if own.or(by_hand).is_some() { BESIDE } else { BETWEEN };
        // Pieces that are all new have no place of their own: they go into the row of the last step.
        let row = steps::steps(d).next_back().filter(|_| changed.is_empty()).and_then(|(i, _)| d.artboards.get(i));
        Vec2::new(right_edge(d, &moving) + gap * PT_PER_CM - r.x0, row.map_or(0.0, |a| a.rect.y0 + AROUND * PT_PER_CM - r.y0))
    });
    let boxes: Vec<(NodeId, Option<Rect>, Rect)> = moving.iter().filter_map(|id| Some((*id, bounds_of(before, *id), bounds_of(d, *id)?))).collect();
    let apart = apart(&boxes);
    let farther = |id: &NodeId| apart.get(id).copied().unwrap_or_default();
    cover(d);
    let index =
        own.or(by_hand).unwrap_or_else(|| layout::add_artboard(d, String::new(), around(d, &moving).unwrap_or_default() + by.unwrap_or_default()));
    make_step(d, index, edit.by_hand);
    let Some(board) = d.artboards.get(index).map(|a| a.id) else { return Ok(Followed::Kept) };

    let by = by.unwrap_or_default();
    let moved: Vec<(Option<&Found>, NodeId)> =
        changed.iter().map(|(w, f)| (Some(w), f.outline)).chain(moving.iter().filter(|id| fresh.contains(id)).map(|id| (None, *id))).collect();
    for (was, outline) in moved {
        let Some(found) = bridge::piece_of(d, outline) else { continue };
        let Some((mut n, parent, at)) = take_out(d, &found)? else { continue };
        let by = by + farther(&outline);
        n.transform(Affine::translate(by), Scaling::default());
        steps::note(&mut n, Some(board));
        let layer = parent.and_then(|p| d.layer_containing(p)).or_else(|| d.default_layer());
        if let Some(was) = was {
            set_former(d, &mut n, before.node(was.outline), by);
            put_back(d, before, was, (parent, at), outline)?;
        }
        d.insert(layer, usize::MAX, n)?;
        if was.is_some() {
            takes_over(d, outline);
        } else {
            set(d, outline, None);
        }
    }
    if !edit.by_hand
        && let Some(next) = all.first()
    {
        for w in &lost {
            let at = roots(before, w).first().and_then(|id| before.position(*id)).map_or((None, usize::MAX), |(parent, at, _)| (parent, at));
            put_back(d, before, w, at, *next)?;
        }
    }
    // A line that the function took up, to cut along it, say, stays with the state it was drawn on.
    if !edit.by_hand {
        for n in &gone {
            let piece = !steps::pieces_in(before, n).is_empty();
            if piece || d.node(n.id).is_some() || bridge::data(n, bridge::LAID).is_some() {
                continue;
            }
            let Some((parent, at, _)) = before.position(n.id) else { continue };
            let parent = parent.filter(|p| d.node(*p).is_some()).or_else(|| d.default_layer());
            let step = steps::board_of(before, n).and_then(|i| before.artboards.get(i)).map(|a| a.id);
            let mut copy = d.reid(n);
            steps::note(&mut copy, step);
            d.insert(parent, at, copy)?;
        }
    }
    mend(d, before, edit.cut);
    settle(d);

    let compared = compared(d, index);
    if let (Some(text), Some(board)) = (&edit.text, d.artboards.get_mut(index))
        && (unnamed(&board.name) || (by_hand.is_some() && board.name.starts_with(text.as_str())))
    {
        board.name = told(text, &compared, edit.words);
    }
    let bounds = around(d, &all).unwrap_or_default();
    let mut moved: Vec<(NodeId, Vec2)> = changed.iter().map(|(_, f)| (f.outline, farther(&f.outline))).collect();
    moved.sort_by_key(|(_, farther)| *farther != Vec2::ZERO);
    Ok(Followed::Step(NewStep { index, board, by: (!changed.is_empty()).then_some(by), moved, bounds }))
}
