//! The steps of a pattern as commands: what there are, which pieces belong to one, their names, colours and order.
//! [`follow`] makes them by itself when a piece changes.

use std::collections::HashSet;

use craft_geom::{Affine, Rect, Vec2};
use serde_json::{Value, json};
use vectorcraft_doc::{BoardRole, Document, Node, NodeId, Scaling};
use vectorcraft_tools::schnitt::bridge::{self, PT_PER_CM};
use vectorcraft_tools::schnitt::steps;

use super::super::{CommandSpec, bad, cmd, has_doc, ids_param, str_param, switch_or};
use super::{layout, parts, point, take};
use crate::{EngineError, Result, Session};

/// Between two steps, and between them and the sheets (cm).
pub(super) const BETWEEN: f64 = follow::BETWEEN;

pub(crate) mod follow;

const TO_STEP: &str = "schnitt.toStep";
const SET: &str = "schnitt.stepSet";
const REMOVE: &str = "schnitt.stepRemove";
const MERGE: &str = "schnitt.stepMerge";
const MOVE: &str = "schnitt.stepMove";
const AUTO: &str = "schnitt.autoStep";
/// Beside what is in a step (cm).
const BESIDE: f64 = 4.0;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            query "schnitt.steps",
            "Steps of the Pattern",
            [],
            None,
            "{} the steps of the pattern in their order → {auto: whether every change makes a new step, active: the index of the active artboard, steps: [{index: its artboard's, id: its artboard's for the Steps tool, number: from 1, name, color: [r, g, b], hidden, byHand, bounds: [x0, y0, x1, y1] pt, pieces: [{outline, name, replaced: whether a newer state took its place}]}]}",
            has_doc,
            list
        ),
        cmd!(
            "schnitt.toStep",
            "Put into Step",
            [],
            None,
            "{ids: [pieces by their outline or group, or other objects], step?: the index of a step's artboard (a new step by default), copy?: bool=false (copies go into the step, beside what is in it, and the pieces stay as they are; otherwise the pieces belong to it from now on and stay where they lie)} → {index, ids: [the objects]}",
            has_doc,
            to_step
        ),
        cmd!(
            "schnitt.stepSet",
            "Change Step",
            [],
            None,
            "{step: the index of its artboard, name?, color?: the number of a colour from 0 to 7, hidden?: bool, position?: which step it is from now on, from 1} → {index}",
            has_doc,
            change
        ),
        cmd!(
            "schnitt.stepRemove",
            "Delete Step",
            [],
            None,
            "{step: the index of its artboard} deletes the step with its pieces. The state before counts again → {removed: how many objects}",
            has_doc,
            remove
        ),
        cmd!(
            "schnitt.stepMerge",
            "Merge with Step Before",
            [],
            None,
            "{step: the index of its artboard} puts its pieces into the step before. Those that took the place of a piece in that step lie where it was, and that one goes → {index: of the step before}",
            has_doc,
            merge
        ),
        cmd!(
            "schnitt.stepMove",
            "Move Step",
            [],
            None,
            "{step: the index of its artboard, by: [x, y] pt} moves everything in the step → {index}",
            has_doc,
            shift
        ),
        cmd!(
            "schnitt.autoStep",
            "Every Change Makes a New Step",
            [],
            None,
            "{on?: bool (the other way round by default)} whether a change to a piece makes a new step and leaves the state before beside it, or changes the piece itself → {on}",
            super::always,
            auto
        ),
    ]
}

/// The step that `p` names, by the index of its artboard.
fn step_of(d: &Document, p: &Value, c: &str) -> Result<usize> {
    let index = p.get("step").and_then(Value::as_u64).and_then(|i| usize::try_from(i).ok());
    index.filter(|i| steps::number(d, *i).is_some()).ok_or_else(|| bad(c, "`step` must be the index of a step's artboard"))
}

fn list(s: &mut Session, _: &Value) -> Result<Value> {
    let auto = s.makes_steps();
    let st = s.doc()?;
    let d = &st.doc;
    let one = |(n, (index, step)): (usize, (usize, vectorcraft_doc::Step))| {
        let board = d.artboards.get(index)?;
        let r = board.rect;
        let pieces: Vec<Value> = pieces_of(d, index)
            .into_iter()
            .map(|id| json!({ "outline": id.0, "name": bridge::name_of(d, id).unwrap_or(take::UNNAMED), "replaced": steps::replaced_by(d, id).is_some() }))
            .collect();
        Some(json!({
            "index": index, "id": board.id, "number": n + 1, "name": board.name, "color": steps::color_of(step), "hidden": step.hidden,
            "byHand": step.by_hand, "bounds": [r.x0, r.y0, r.x1, r.y1], "pieces": pieces,
        }))
    };
    let all: Vec<Value> = steps::steps(d).enumerate().filter_map(one).collect();
    Ok(json!({ "auto": auto, "active": parts::active_artboard(st), "steps": all }))
}

/// The outlines of the pieces in the step `index`.
pub(super) fn pieces_of(d: &Document, index: usize) -> Vec<NodeId> {
    steps::members(d, index).into_iter().flat_map(|n| steps::pieces_in(d, n)).collect()
}

/// What `ids` mean, once each: a piece that shares its group with others by its own paths and objects, or its group in
/// that one; everything else by the object of a layer that it is or lies in.
fn units_of(d: &Document, ids: &[NodeId]) -> Vec<Vec<NodeId>> {
    let mut seen = HashSet::new();
    let unit = |id: &NodeId| {
        let object = steps::object_of(d, *id)?;
        let alone = object.id == *id || steps::pieces_in(d, object).len() < 2;
        let own = if alone { None } else { bridge::outline_of(d, *id).and_then(|o| bridge::piece_of(d, o)) };
        Some(own.map_or_else(|| vec![object.id], |found| follow::roots(d, &found)))
    };
    ids.iter().filter_map(unit).filter(|u| u.first().is_some_and(|id| seen.insert(*id))).collect()
}

/// Take the pieces of `units` that share a group out of it: the objects of the layers that `units` are then.
fn on_layers(d: &mut Document, units: &[Vec<NodeId>]) -> Result<Vec<NodeId>> {
    let mut out = vec![];
    for unit in units {
        let Some(first) = unit.first().copied() else { continue };
        if unit.len() == 1 && steps::object_of(d, first).is_some_and(|n| n.id == first) {
            out.push(first);
            continue;
        }
        let from = steps::object_of(d, first).and_then(|n| steps::board_of(d, n)).and_then(|i| d.artboards.get(i)).map(|a| a.id);
        let outline = unit.iter().flat_map(|id| d.node(*id)).flat_map(|n| steps::pieces_in(d, n)).next();
        let Some(found) = outline.and_then(|o| bridge::piece_of(d, o)) else { continue };
        let layer = d.layer_containing(first).or_else(|| d.default_layer());
        let Some((mut n, _, _)) = follow::take_out(d, &found)? else { continue };
        steps::note(&mut n, from);
        out.push(d.insert(layer, usize::MAX, n)?);
    }
    Ok(out)
}

/// Show or hide the objects `ids` as the step `index` they went into is.
fn shown_as(d: &mut Document, ids: &[NodeId], from_hidden: bool, index: usize) {
    let hidden = is_hidden(d, index);
    for id in ids {
        if let Some(n) = d.node_mut(*id).filter(|_| hidden || from_hidden) {
            n.visible = !hidden;
        }
    }
}

fn is_hidden(d: &Document, index: usize) -> bool {
    d.artboards.get(index).and_then(|a| a.role.step()).is_some_and(|s| s.hidden)
}

/// Is the object `id` in a hidden step?
fn in_hidden(d: &Document, id: NodeId) -> bool {
    steps::object_of(d, id).and_then(|n| steps::board_of(d, n)).is_some_and(|i| is_hidden(d, i))
}

fn box_of(d: &Document, ids: &[NodeId]) -> Option<Rect> {
    ids.iter().filter_map(|id| d.node(*id)?.geometric_bounds()).reduce(|a, b| a.union(b))
}

/// Add an empty step at the end: its index.
fn add(d: &mut Document, rect: Rect) -> usize {
    let name = parts::step_name(d);
    let index = layout::add_artboard(d, name, rect);
    follow::make_step(d, index, false);
    index
}

fn right_of_all(d: &Document) -> f64 {
    let boards = d.artboards.iter().map(|a| a.rect.x1);
    boards.chain(steps::objects(d).iter().filter_map(|n| n.geometric_bounds()).map(|b| b.x1)).fold(f64::NEG_INFINITY, f64::max)
}

/// Copy the objects `ids` into the step `index`, `by` away. A piece copied into a later step is the newest from then
/// on; in an earlier one it is an older state.
fn copy_into(d: &mut Document, units: &[Vec<NodeId>], index: usize, by: Vec2) -> Result<Vec<NodeId>> {
    let Some(board) = d.artboards.get(index).map(|a| a.id) else { return Ok(vec![]) };
    let mut out = vec![];
    for unit in units {
        let Some(first) = unit.first().copied() else { continue };
        let own: Vec<Node> = unit.iter().filter_map(|id| d.node(*id).cloned()).collect();
        let was_hidden = in_hidden(d, first);
        let from = steps::object_of(d, first).and_then(|n| steps::board_of(d, n));
        let layer = d.layer_containing(first);
        let n = match <[Node; 1]>::try_from(own) {
            Ok([only]) => only,
            Err(all) => {
                let id = d.alloc_id();
                Node::group(id, all.into_iter().map(std::sync::Arc::new).collect())
            }
        };
        let mut copy = d.reid(&n);
        copy.transform(Affine::translate(by), Scaling::default());
        steps::note(&mut copy, Some(board));
        let mut both = vec![];
        n.walk(&mut |o: &Node| both.extend(follow::in_copy(&n, &copy, o.id).map(|c| (o.id, c))));
        both.retain(|(o, _)| bridge::outline_of(d, *o) == Some(*o) && !steps::is_aside(d, *o));
        let copy = d.insert(layer, usize::MAX, copy)?;
        shown_as(d, &[copy], was_hidden, index);
        out.push(copy);
        for (old, new) in both {
            if from.is_none_or(|i| i <= index) {
                // It takes the place of the piece. Between two states it is an older one itself, after all it counts.
                let next = steps::replaced_by(d, old);
                follow::set(d, new, next);
                follow::set(d, old, Some(new));
                if next.and_then(|id| steps::board_of_part(d, id)).is_some_and(|i| i <= index) {
                    follow::takes_over(d, new);
                }
            } else {
                follow::set(d, new, Some(old));
            }
        }
    }
    Ok(out)
}

/// Make every page with something on it a step, and the page `index` in any case.
pub(super) fn adopt_page(d: &mut Document, index: usize) {
    let old = d.clone();
    follow::adopt(d, &old);
    follow::make_step(d, index, false);
    follow::settle(d);
}

/// Copy the step `index` with everything in it as the next one: its index and name.
pub(super) fn copy_step(d: &mut Document, index: usize) -> Result<Option<(usize, String, u32)>> {
    let ids: Vec<NodeId> = steps::members(d, index).iter().map(|n| n.id).collect();
    let Some(around) = box_of(d, &ids) else { return Ok(None) };
    let by = Vec2::new(right_of_all(d) + BETWEEN * PT_PER_CM - around.x0, 0.0);
    let new = add(d, around + by);
    let units: Vec<Vec<NodeId>> = ids.into_iter().map(|id| vec![id]).collect();
    copy_into(d, &units, new, by)?;
    follow::settle(d);
    Ok(d.artboards.get(new).map(|a| (new, a.name.clone(), a.id)))
}

fn to_step(s: &mut Session, p: &Value) -> Result<Value> {
    let ids = ids_param(p, "ids", TO_STEP)?.filter(|ids| !ids.is_empty()).ok_or_else(|| bad(TO_STEP, "`ids` must name pieces"))?;
    let copy = switch_or(p, "copy", false, TO_STEP)?;
    let d = &s.doc()?.doc;
    let step = if p.get("step").is_some_and(|v| !v.is_null()) { Some(step_of(d, p, TO_STEP)?) } else { None };
    let units = units_of(d, &ids);
    let objects: Vec<NodeId> = units.iter().flatten().copied().collect();
    if objects.is_empty() || objects.iter().any(|id| d.node(*id).is_none_or(|n| bridge::data(n, bridge::LAID).is_some())) {
        return Err(bad(TO_STEP, "`ids` must name pieces of the pattern"));
    }
    if !copy && objects.iter().any(|id| !d.is_editable(*id)) {
        return Err(bad(TO_STEP, "the piece is locked or hidden"));
    }
    let (index, made) = s.edit("Put into Step", |d, sel| {
        let old = d.clone();
        if steps::steps(d).next().is_none() {
            follow::adopt(d, &old);
            follow::settle(d);
        }
        let around = box_of(d, &objects).unwrap_or_default();
        let beside = |d: &Document, gap: f64| Vec2::new(right_of_all(d) + gap * PT_PER_CM - around.x0, 0.0);
        let (index, by) = match step {
            Some(i) => {
                let own: Vec<NodeId> = steps::members(d, i).iter().map(|n| n.id).collect();
                // Beside the pieces of the step, at their height, as long as nothing is there.
                let next = box_of(d, &own).map(|r| Vec2::new(r.x1 + BESIDE * PT_PER_CM - around.x0, r.y0 - around.y0));
                let free = |by: &Vec2| steps::objects(d).iter().filter_map(|n| n.geometric_bounds()).all(|b| b.intersect(around + *by).area() <= 0.0);
                (i, next.filter(free).unwrap_or_else(|| beside(d, BESIDE)))
            }
            None => {
                let by = if copy { beside(d, BETWEEN) } else { Vec2::ZERO };
                (add(d, around + by), by)
            }
        };
        let made = if copy {
            copy_into(d, &units, index, by)?
        } else {
            let board = d.artboards.get(index).map(|a| a.id);
            let objects = on_layers(d, &units)?;
            for id in &objects {
                let was_hidden = in_hidden(d, *id);
                if let Some(n) = d.node_mut(*id) {
                    steps::note(n, board);
                }
                shown_as(d, &[*id], was_hidden, index);
            }
            objects
        };
        follow::settle(d);
        if copy {
            sel.set(made.iter().copied());
        }
        Ok((index, made))
    })?;
    take::activate(s, index)?;
    Ok(json!({ "index": index, "ids": made.iter().map(|id| id.0).collect::<Vec<_>>() }))
}

fn change(s: &mut Session, p: &Value) -> Result<Value> {
    let d = &s.doc()?.doc;
    let index = step_of(d, p, SET)?;
    let name = str_param(p, "name").map(|n| n.trim().to_owned());
    let number = |key: &str, most: usize| match p.get(key).filter(|v| !v.is_null()) {
        None => Ok(None),
        Some(v) => {
            let n = v.as_u64().and_then(|n| usize::try_from(n).ok()).filter(|n| *n <= most);
            n.map(Some).ok_or_else(|| bad(SET, format!("`{key}` must be a whole number up to {most}")))
        }
    };
    let color = number("color", steps::COLORS.len() - 1)?.and_then(|c| u8::try_from(c).ok());
    let position = number("position", steps::steps(d).count())?;
    let hidden = if p.get("hidden").is_some_and(|v| !v.is_null()) { Some(switch_or(p, "hidden", false, SET)?) } else { None };
    let id = s.edit("Change Step", |d, sel| {
        let own: Vec<NodeId> = steps::members(d, index).iter().map(|n| n.id).collect();
        let gone = || EngineError::Other("the step is gone".into());
        let board = d.artboards.get_mut(index).ok_or_else(gone)?;
        let id = board.id;
        if let Some(name) = name {
            board.name = name;
        }
        if let BoardRole::Step(step) = &mut board.role {
            step.color = color.unwrap_or(step.color);
            step.hidden = hidden.unwrap_or(step.hidden);
        }
        if let Some(hidden) = hidden {
            for id in own {
                if let Some(n) = d.node_mut(id) {
                    n.visible = !hidden;
                }
            }
            sel.prune(d);
            if hidden {
                sel.clear();
            }
        }
        if let Some(position) = position {
            let places: Vec<usize> = steps::steps(d).map(|(i, _)| i).collect();
            let to = places.get(position.max(1) - 1).copied().ok_or_else(gone)?;
            let board = d.artboards.remove(index);
            d.artboards.insert(to, board);
        }
        Ok(id)
    })?;
    let at = s.doc()?.doc.artboards.iter().position(|a| a.id == id);
    Ok(json!({ "index": at }))
}

fn remove(s: &mut Session, p: &Value) -> Result<Value> {
    let index = step_of(&s.doc()?.doc, p, REMOVE)?;
    let removed = s.edit("Delete Step", |d, sel| {
        let before = d.clone();
        let own: Vec<NodeId> = steps::members(d, index).iter().map(|n| n.id).collect();
        drop_step(d, index, &own)?;
        follow::mend(d, &before, false);
        sel.prune(d);
        Ok(own.len())
    })?;
    Ok(json!({ "removed": removed }))
}

/// Take the artboard of a step away with the objects `gone`. One artboard always stays: the last step becomes an
/// empty page.
fn drop_step(d: &mut Document, index: usize, gone: &[NodeId]) -> Result<()> {
    if !gone.is_empty() {
        d.remove_many(gone)?;
    }
    if d.artboards.len() > 1 {
        d.artboards.remove(index);
    } else if let Some(board) = d.artboards.get_mut(index) {
        board.role = BoardRole::Page;
    }
    Ok(())
}

fn merge(s: &mut Session, p: &Value) -> Result<Value> {
    let d = &s.doc()?.doc;
    let index = step_of(d, p, MERGE)?;
    let into =
        steps::steps(d).take_while(|(i, _)| *i != index).last().map(|(i, _)| i).ok_or_else(|| bad(MERGE, "there is no step before this one"))?;
    let id = s.edit("Merge with Step Before", |d, sel| {
        let before = d.clone();
        let target = d.artboards.get(into).map(|a| a.id).unwrap_or_default();
        let old = pieces_of(d, into);
        let mut around = box_of(d, &steps::members(d, into).iter().map(|n| n.id).collect::<Vec<_>>());
        let mut gone = vec![];
        let hidden = is_hidden(d, index);
        for id in steps::members(d, index).iter().map(|n| n.id).collect::<Vec<_>>() {
            // The state it comes from, when that is in the step before.
            let mut inside = vec![];
            if let Some(n) = d.node(id) {
                n.walk(&mut |n: &Node| inside.push(n.id));
            }
            let source = old.iter().copied().find(|o| steps::replaced_by(d, *o).is_some_and(|by| inside.contains(&by)));
            let now = d.node(id).and_then(Node::geometric_bounds).unwrap_or_default();
            let by = match source
                .and_then(|o| steps::replaced_by(d, o))
                .and_then(|outline| steps::former_shape(d, outline)?.geometric_bounds())
                .zip(source)
            {
                // Its former shape tells where the piece lies on it.
                Some((shape, o)) => d.node(o).and_then(Node::geometric_bounds).map_or(Vec2::ZERO, |b| b.origin() - shape.origin()),
                None => around.map_or(Vec2::ZERO, |r| Vec2::new(r.x1 + BESIDE * PT_PER_CM - now.x0, r.y0 - now.y0)),
            };
            let was = source.and_then(|o| steps::former_shape(d, o)).cloned();
            if let Some(o) = source {
                gone.extend(bridge::piece_of(d, o).map(|f| follow::roots(d, &f)).into_iter().flatten());
            }
            if let Some(n) = d.node_mut(id) {
                n.transform(Affine::translate(by), Scaling::default());
                steps::note(n, Some(target));
            }
            shown_as(d, &[id], hidden, into);
            if source.is_some() {
                follow::set_former_of(d, id, was.as_ref())?;
            }
            around = around.map_or(Some(now + by), |r| Some(r.union(now + by)));
        }
        gone.sort_unstable();
        gone.dedup();
        let names = [into, index].map(|i| d.artboards.get(i).map(|a| a.name.trim().to_owned()).unwrap_or_default());
        if let Some(board) = d.artboards.get_mut(into) {
            board.name = names.iter().filter(|n| !n.is_empty() && !follow::unnamed(n)).cloned().collect::<Vec<_>>().join(", ");
        }
        drop_step(d, index, &gone)?;
        follow::mend(d, &before, false);
        follow::settle(d);
        sel.prune(d);
        Ok(target)
    })?;
    let at = s.doc()?.doc.artboards.iter().position(|a| a.id == id);
    if let Some(i) = at {
        take::activate(s, i)?;
    }
    Ok(json!({ "index": at }))
}

fn shift(s: &mut Session, p: &Value) -> Result<Value> {
    let index = step_of(&s.doc()?.doc, p, MOVE)?;
    let by = point(p, "by", MOVE)?.to_vec2();
    s.edit("Move Step", |d, _| {
        for id in steps::members(d, index).iter().map(|n| n.id).collect::<Vec<_>>() {
            if let Some(n) = d.node_mut(id) {
                n.transform(Affine::translate(by), Scaling::default());
            }
        }
        follow::settle(d);
        Ok(())
    })?;
    Ok(json!({ "index": index }))
}

fn auto(s: &mut Session, p: &Value) -> Result<Value> {
    let on = switch_or(p, "on", !s.makes_steps(), AUTO)?;
    s.prefs.pattern_steps = Some(on);
    Ok(json!({ "on": on }))
}
