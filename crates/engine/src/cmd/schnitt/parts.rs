//! Pieces made of others: dividing one along a line, copying one out of a draft, making a seam as
//! long as another, and the steps of a draft.

use std::collections::BTreeMap;
use std::sync::Arc;

use craft_geom::kurbo::Shape as _;
use craft_geom::{Affine, PathData, Point, Vec2};
use schnitt_kern::allowance::keep;
use schnitt_kern::areas::{Areas, CopiedOut};
use schnitt_kern::seam::{self, Stretch};
use schnitt_kern::split::{self, Half};
use schnitt_kern::{Line, measure};
use serde_json::{Value, json};
use vectorcraft_color::Paint;
use vectorcraft_doc::{Appearance, Document, Node, NodeId, NodeKind, Scaling};
use vectorcraft_tools::schnitt::bridge::{self, Found, PT_PER_CM, subpath_of, to_cm, to_pt};
use vectorcraft_tools::schnitt::copy::{NO_AREA, draft_lines};
use vectorcraft_tools::schnitt::draft::{DraftPiece, copyable_at};

use super::super::draw2::{set_geometry, sibling_with};
use super::super::panelcmds::{artboards_art, beside_artboards, copy_artboard};
use super::super::{CommandSpec, bad, cmd, finite_numbers, has_doc, id_param, number_or, switch_or};
use super::room::{Room, skin};
use super::take::{self, Made};
use super::{allowance, black, picked, piece, point};
use crate::{EngineError, Result, Session};

const SPLIT: &str = "schnitt.split";
const FIT: &str = "schnitt.fit";
const COPY: &str = "schnitt.copyOut";
/// How far a new part is put from the one it comes from when nothing else is said (cm).
const GAP: f64 = 2.0;
/// How far the two parts of a divided piece are apart at least when nothing else is said (cm).
const APART: f64 = 4.0;
/// A dividing line that comes nearer than this to both tips of a dart runs through it (cm).
const NEAR_TIP: f64 = 0.3;
/// How far a line that was drawn to divide a piece may stick out of it (cm). One that reaches farther
/// belongs to the draft.
const STICKS_OUT: f64 = 5.0;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "schnitt.split",
            "Divide Piece",
            [],
            None,
            "{id: the outline of a pattern piece, start and end: [x, y] pt on its edge, or points: [[x, y] pt…] from edge to edge, or line: the id of an open path drawn over it from edge to edge (what sticks out is left off, and the path goes, unless it belongs to a draft or reaches far beyond the piece), gap?: cm=4 (how far the smaller part moves away at least; farther when allowances or other parts are in the way, not at all for 0), reach?: pt=3 (how far the line's ends may be off the edge)} divides the piece in two. Both get the line as a seam; where it runs through the tips of a dart drawn on the piece, each part gets the leg on its side and the cloth between falls away. Lines and objects on the piece go with the part they lie on → {ids: [the outlines, the larger part's first], id: the new outline, seams: [{id, from, to: [x, y] pt, length: cm}], length: cm of the larger part's new seam, areas: [cm²]}",
            has_doc,
            divide
        ),
        cmd!(
            "schnitt.fit",
            "Match Seam Length",
            [],
            None,
            "{id: the outline of a pattern piece, seam: the number of a seam in schnitt.measure's `seams`, from 0, count?: 1 (so many seams from there on, as one), length: cm, atEnd?: bool=true (the seam's end moves, otherwise its start)} makes the seam that long: a longer one goes on straight, a shorter one stops earlier, and the edge beside it runs to its new end → {length: cm, was: cm}",
            has_doc,
            fit
        ),
        cmd!(
            "schnitt.copyOut",
            "Copy Out Piece",
            [],
            None,
            "{edges?: [[x, y] pt…], each on a line of a draft or on an edge of a piece: together, in any order, the lines go around the piece to copy; they may cross and stick out, gaps under 1 mm are closed, and those that lie on the piece come along; reach?: pt=3 (how far a place may be off its line). Or without `edges`: whole?: [[x, y] pt…], each on a piece of a loose draft (as schnitt.take finds them) or on a finished piece, points?: [[x, y] pt…], each in an area that lines of the draft enclose; one of the two at least, lines?: bool=true (the lines on them come along), by?: [x, y] pt (how far the copy is moved; onto a new artboard for the next step by default), name?} copies whole pieces out, each as a piece of its own, and the areas of `points` together as one piece, or the piece inside `edges`, which gets the name, darts and notches of the piece the draft knows by that outline: a closed outline, in a group with the lines on it. The draft stays as it is → {id: the first piece's group, outline, area: cm², ids: [all groups], index?: the new artboard's, warning?}",
            has_doc,
            copy_out
        ),
        cmd!(
            "schnitt.step",
            "New Step",
            [],
            None,
            "{} copies the active artboard with everything on it to the right of all others, as the next step of the draft (`Schritt 2`…), and makes the copy the active artboard. The step before stays as it is → {index, name}",
            has_doc,
            step
        ),
    ]
}

fn cm_param(p: &Value, key: &str, default: f64, c: &str) -> Result<f64> {
    let v = number_or(p, key, default, c)?;
    if v.is_finite() { Ok(v) } else { Err(bad(c, format!("`{key}` must be a finite number"))) }
}

/// The line to divide along: straight from point to point, or a drawn one.
fn dividing_line(s: &Session, p: &Value, found: &Found, reach: f64) -> Result<(Line, Option<NodeId>)> {
    if let Some(points) = p.get("points").filter(|v| !v.is_null()) {
        let all = points.as_array().and_then(|all| all.iter().map(|v| finite_numbers::<2>(v).map(|[x, y]| to_cm(Point::new(x, y)))).collect());
        let all: Vec<Point> = all.filter(|a: &Vec<Point>| a.len() > 1).ok_or_else(|| bad(SPLIT, "`points` must be two points [x, y] or more"))?;
        return Ok((Line::polyline(all), None));
    }
    let Some(id) = id_param(p, "line") else {
        return Ok((Line::polyline([to_cm(point(p, "start", SPLIT)?), to_cm(point(p, "end", SPLIT)?)]), None));
    };
    let n = s.doc()?.doc.node(id).ok_or(EngineError::NoNode(id))?;
    let drawn = match n.path_data().map(|d| d.subpaths.as_slice()) {
        Some([only]) if !only.closed => bridge::line_of(only),
        _ => return Err(bad(SPLIT, "`line` must be an open path in one part")),
    };
    let line =
        split::trimmed(&found.piece.outline, &drawn, reach).ok_or_else(|| bad(SPLIT, "the line does not run over the piece from edge to edge"))?;
    let gone = goes(&s.doc()?.doc, found, id, &drawn);
    Ok((line, gone.then_some(id)))
}

/// Does the drawn line `id` go once the piece is divided along it? One in the piece's own group does, and
/// one drawn just for this. A line of the draft, in a group of its own or far longer than the piece, stays.
pub(super) fn goes(d: &Document, found: &Found, id: NodeId, drawn: &Line) -> bool {
    if found.lines.iter().any(|l| l.0 == id) {
        return true;
    }
    let grouped = d.parent_of(id).and_then(|p| d.node(p)).is_some_and(|p| !matches!(p.kind, NodeKind::Layer { .. }));
    let region = found.piece.outline.to_path();
    let out = |p: Point| !schnitt_kern::meet::inside(&region, p) && found.piece.outline.nearest(p).is_none_or(|n| n.distance > STICKS_OUT);
    !grouped && !drawn.nodes.iter().any(|n| out(n.p))
}

/// What the seams of both halves are given: both parts keep what the piece had, and the new seam gets the
/// usual width.
fn given_to(found: &Found, half: &Half) -> Option<Vec<keep::Given>> {
    let given = found.given.as_deref()?;
    Some(keep::moved((&found.piece.outline, given), &half.piece.outline, keep::USUAL, |p| p))
}

fn divide(s: &mut Session, p: &Value) -> Result<Value> {
    let mut found = piece(s, p, SPLIT)?;
    if !s.doc()?.doc.is_editable(found.outline) {
        return Err(bad(SPLIT, "the piece is locked or hidden"));
    }
    let gap = cm_param(p, "gap", APART, SPLIT)?.clamp(0.0, 1_000.0);
    let reach = number_or(p, "reach", 3.0, SPLIT)?.clamp(0.0, 100.0) / PT_PER_CM;
    let (line, drawn) = dividing_line(s, p, &found, reach)?;
    let darts = split::darts(&found.piece);
    // The drawn line becomes an edge of both parts.
    if let Some(id) = drawn {
        let (inner, lines) =
            std::mem::take(&mut found.piece.inner).into_iter().zip(std::mem::take(&mut found.lines)).filter(|(_, l)| l.0 != id).unzip();
        (found.piece.inner, found.lines) = (inner, lines);
    }
    let halves = split::split_at_darts(&found.piece, &line, reach, &darts, NEAR_TIP).map_err(|e| bad(SPLIT, e.to_string()))?;
    let area = |h: &Half| measure::area(&h.piece.outline);
    let [a, b] = halves;
    let (large, small) = if area(&a) >= area(&b) { (a, b) } else { (b, a) };
    let given = [&large, &small].map(|h| given_to(&found, h));
    let [stays, goes] = [(&large, &given[0]), (&small, &given[1])].map(|(h, g)| skin(&h.piece.outline, g.as_deref()));
    let mut room = Room::beside(&s.doc()?.doc, found.outline, &skin(&found.piece.outline, found.given.as_deref()));
    let by = if gap > 0.0 {
        room.add(&stays);
        let on = away(&small, &line);
        let sides = Room::sides(&goes, stays.to_path().bounding_box(), gap);
        room.place(&goes, &std::iter::once((on * gap, on)).chain(sides).collect::<Vec<_>>())
    } else {
        Vec2::ZERO
    };
    let new = s.edit("Divide Piece", |d, sel| {
        let new = write_halves(d, &found, [&large, &small], &given, to_pt(by.to_point()).to_vec2())?;
        if let Some(id) = drawn {
            d.remove(id)?;
        }
        room.grow(d, &goes.turned(Affine::translate(by)));
        sel.prune(d);
        if sel.contains(found.outline) {
            sel.select_path_whole(found.outline);
        }
        Ok(new)
    })?;
    let seam = |id: NodeId, half: &Half, by: Vec2| {
        let at = |i: usize| half.piece.outline.nodes.get(i % half.piece.outline.nodes.len().max(1)).map(|n| to_pt(n.p + by)).map(|p| [p.x, p.y]);
        json!({ "id": id.0, "from": at(half.seam.from), "to": at(half.seam.to), "length": seam::length(&half.piece.outline, half.seam) })
    };
    let seams = [seam(found.outline, &large, Vec2::ZERO), seam(new, &small, by)];
    let length = seams[0]["length"].clone();
    let mut out = json!({ "ids": [found.outline.0, new.0], "id": new.0, "seams": seams, "length": length, "areas": [area(&large), area(&small)] });
    allowance::warn(s, found.outline, &mut out);
    allowance::warn(s, new, &mut out);
    Ok(out)
}

/// The direction away from the other part: square to the line between the seam's ends.
fn away(half: &Half, line: &Line) -> Vec2 {
    let (Some(a), Some(b)) = (line.nodes.first(), line.nodes.last()) else { return Vec2::ZERO };
    let along = b.p - a.p;
    let square = Vec2::new(-along.y, along.x).normalize();
    // The middle of the part is on its own side of the line.
    let middle = half.piece.outline.to_path().bounding_box().center();
    if (middle - a.p.midpoint(b.p)).dot(square) < 0.0 { -square } else { square }
}

/// The paths of a half's lines, by the path each comes from.
fn by_path(found: &Found, half: &Half) -> BTreeMap<NodeId, PathData> {
    let mut out: BTreeMap<NodeId, PathData> = BTreeMap::new();
    for (line, from) in half.piece.inner.iter().zip(&half.from) {
        if let Some((id, _)) = found.lines.get(*from) {
            out.entry(*id).or_default().subpaths.push(subpath_of(line));
        }
    }
    out
}

/// Write the two parts, the larger one first, with what their seams are given: the piece itself becomes the
/// larger one, and the smaller one is new, moved by `by`. Returns the new outline.
fn write_halves(d: &mut Document, found: &Found, [large, small]: [&Half; 2], given: &[Option<Vec<keep::Given>>; 2], by: Vec2) -> Result<NodeId> {
    let mut outline = sibling_with(d, found.outline, PathData::single(subpath_of(&small.piece.outline)))?;
    let new = outline.id;
    let (stay, go) = (by_path(found, large), by_path(found, small));
    let mut children = vec![];
    for (id, path) in go {
        children.push(Arc::new(sibling_with(d, id, path)?));
    }
    // Objects that are no paths go with the part their centre lies on.
    let region = small.piece.outline.to_path();
    let own_group = d.parent_of(found.outline).filter(|p| d.node(*p).is_some_and(|n| matches!(n.kind, NodeKind::Group { clip: false, .. })));
    for (id, centre) in &found.others {
        if schnitt_kern::meet::inside(&region, *centre) {
            children.push(d.remove(*id)?);
        }
    }
    for id in found.lines.iter().map(|(id, _)| *id).collect::<std::collections::BTreeSet<_>>() {
        match stay.get(&id) {
            Some(path) => set_geometry(d, id, path.clone())?,
            None => {
                d.remove(id)?;
            }
        }
    }
    set_geometry(d, found.outline, PathData::single(subpath_of(&large.piece.outline)))?;
    bridge::set_data(&mut outline, bridge::GIVEN, None);
    let beside = own_group.unwrap_or(found.outline);
    let name = d.node(beside).and_then(|n| n.name.clone());
    let (parent, at, _) = d.position(beside).ok_or(EngineError::NoNode(beside))?;
    let mut node = if own_group.is_some() {
        children.insert(0, Arc::new(outline));
        let id = d.alloc_id();
        Node::group(id, children)
    } else {
        outline
    };
    if let Some(name) = name {
        node.name = Some(format!("{name} 2"));
        if let Some(n) = d.node_mut(beside) {
            n.name = Some(format!("{name} 1"));
        }
    }
    node.transform(Affine::translate(by), Scaling::default());
    d.insert(parent, at + 1, node)?;
    if let [Some(stays), Some(goes)] = given {
        allowance::renew(d, found.outline, found.cutting, &large.piece.outline, stays)?;
        let there = small.piece.outline.turned(Affine::translate(to_cm(by.to_point()).to_vec2()));
        allowance::renew(d, new, None, &there, goes)?;
    }
    Ok(new)
}

fn fit(s: &mut Session, p: &Value) -> Result<Value> {
    let found = piece(s, p, FIT)?;
    if !s.doc()?.doc.is_editable(found.outline) {
        return Err(bad(FIT, "the piece is locked or hidden"));
    }
    let outline = &found.piece.outline;
    let seams = measure::seams(outline);
    let whole = |key: &str, default: u64| p.get(key).map_or(Some(default), Value::as_u64).and_then(|v| usize::try_from(v).ok());
    let first = whole("seam", u64::MAX).filter(|i| *i < seams.len()).ok_or_else(|| bad(FIT, "`seam` is not the number of a seam of this piece"))?;
    let count = whole("count", 1).filter(|n| (1..seams.len()).contains(n)).ok_or_else(|| bad(FIT, "`count` must leave a seam that stays"))?;
    let last = (first + count - 1) % seams.len();
    let (Some(a), Some(b)) = (seams.get(first), seams.get(last)) else { return Err(bad(FIT, "no such seam")) };
    let stretch = Stretch { from: a.from, to: b.to };
    let was = seam::length(outline, stretch);
    let length = cm_param(p, "length", f64::NAN, FIT)?;
    let at_end = switch_or(p, "atEnd", true, FIT)?;
    let made = seam::fit(outline, stretch, at_end, length).map_err(|e| bad(FIT, e.to_string()))?;
    let now = seam::length(&made.line, made.stretch);
    if made.line != *outline {
        s.edit("Match Seam Length", |d, sel| {
            set_geometry(d, found.outline, PathData::single(subpath_of(&made.line)))?;
            if sel.contains(found.outline) {
                sel.select_path_whole(found.outline);
            }
            if let Some(given) = &found.given {
                // The seams are the same ones in the same order, unless a corner went flat; but the
                // line may start at another of them now, and the edge beside the new end lies elsewhere.
                let now = measure::seams(&made.line);
                let start = now.iter().position(|s| s.from == made.stretch.from % made.line.nodes.len());
                let given = match start.filter(|_| now.len() == given.len()) {
                    Some(start) => {
                        let n = now.len();
                        let was = |i: usize| given.get((first + i + n - start) % n);
                        now.iter().enumerate().filter_map(|(i, s)| was(i).map(|g| keep::Given { length: s.length, ..*g })).collect()
                    }
                    None => keep::moved((outline, given), &made.line, keep::USUAL, |p| p),
                };
                allowance::renew(d, found.outline, found.cutting, &made.line, &given)?;
            } else {
                super::marks::renew(d, found.outline, &made.line, None)?;
            }
            Ok(())
        })?;
    }
    let mut out = json!({ "length": now, "was": was });
    allowance::warn(s, found.outline, &mut out);
    Ok(out)
}

/// The places in `p[key]`; none when it is not given.
fn places(p: &Value, key: &str) -> Result<Vec<Point>> {
    let all = match p.get(key) {
        None | Some(Value::Null) => Some(vec![]),
        Some(v) => v.as_array().and_then(|all| all.iter().map(|v| finite_numbers::<2>(v).map(|[x, y]| Point::new(x, y))).collect()),
    };
    all.ok_or_else(|| bad(COPY, format!("`{key}` must be points [x, y]")))
}

fn copy_out(s: &mut Session, p: &Value) -> Result<Value> {
    let (whole, points) = (places(p, "whole")?, places(p, "points")?);
    let edges = places(p, "edges")?;
    if !edges.is_empty() && !(whole.is_empty() && points.is_empty()) {
        return Err(bad(COPY, "`edges` can't be given together with `whole` or `points`"));
    }
    let first = edges.first().or(whole.first()).or(points.first()).copied();
    let first = first.ok_or_else(|| bad(COPY, "`edges`, `whole` or `points` must name what to copy"))?;
    let reach = number_or(p, "reach", 3.0, COPY)?.clamp(0.0, 100.0);
    let with_lines = switch_or(p, "lines", true, COPY)?;
    let name = p.get("name").and_then(Value::as_str).map(str::to_owned);
    let st = s.doc()?;
    let draft = copyable_at(&st.doc, st.isolation, first);
    let mut pieces: Vec<DraftPiece> = vec![];
    if !whole.is_empty() {
        let at = whole.iter().map(|p| draft.piece_at(*p, 0.0)).collect::<Option<std::collections::BTreeSet<_>>>();
        let at = at.ok_or_else(|| bad(COPY, NO_AREA))?;
        pieces.extend(at.into_iter().filter_map(|i| draft.pieces.get(i).cloned()));
    }
    let mut lines = if with_lines { draft.lines.clone() } else { vec![] };
    if !edges.is_empty() {
        let made = picked::piece_of_lines(&st.doc, st.isolation, &draft, &edges, reach, with_lines).map_err(|e| bad(COPY, e))?;
        pieces.push(made.0);
        lines = made.1;
    }
    if !with_lines {
        // Closed lines on a piece are its darts.
        pieces.iter_mut().filter(|p| p.finished).for_each(|p| p.inner.retain(|(l, _)| l.closed));
    }
    if let Some(name) = &name {
        pieces.iter_mut().for_each(|p| p.name = Some(name.clone()));
    }
    let areas = if points.is_empty() { None } else { Some(areas_out(s, &points, with_lines)?) };
    let by = p.get("by").filter(|v| !v.is_null()).map(|_| point(p, "by", COPY)).transpose()?.map(Point::to_vec2);
    let size = areas.as_ref().map(|(_, copy)| &copy.outline).into_iter().chain(pieces.iter().map(|p| &p.outline)).next().map(measure::area);
    let sheet = take::sheet_of(&s.doc()?.doc, &draft);
    let parent = s.doc()?.target_parent()?;
    let (made, index) = s.edit("Copy Out Piece", |d, sel| {
        let (index, by) = match by {
            Some(by) => (None, by),
            None => {
                let (index, by) = take::next_step(d, sheet);
                (Some(index), by)
            }
        };
        let mut made = take::write(d, parent, &pieces, &lines, by)?;
        if let Some((sources, copy)) = &areas {
            made.push(write_areas(d, parent, sources, copy, name.unwrap_or_else(|| take::UNNAMED.into()), by)?);
        }
        sel.clear();
        made.iter().for_each(|m| {
            sel.add(m.group);
        });
        Ok((made, index))
    })?;
    let one = made.first().ok_or_else(|| bad(COPY, NO_AREA))?;
    let mut out = json!({ "id": one.group.0, "outline": one.outline.0, "area": size, "ids": made.iter().map(|m| m.group.0).collect::<Vec<_>>() });
    if let Some(index) = index {
        take::activate(s, index)?;
        out["index"] = json!(index);
    }
    if draft.strips > 0 && edges.is_empty() && pieces.iter().any(|p| !p.finished) {
        out["warning"] = json!(take::STRIPS);
    }
    Ok(out)
}

/// The areas at `points` as one piece, and the draft's lines it is made of.
fn areas_out(s: &Session, points: &[Point], with_lines: bool) -> Result<(Vec<(NodeId, Line)>, CopiedOut)> {
    let st = s.doc()?;
    let draft = draft_lines(&st.doc, st.isolation, points.first().copied());
    let lines: Vec<Line> = draft.iter().map(|(_, l)| l.clone()).collect();
    let areas = Areas::of(&lines).map_err(|e| bad(COPY, e.to_string()))?;
    let chosen: Vec<usize> = points.iter().map(|p| areas.at(to_cm(*p))).collect::<Option<_>>().ok_or_else(|| bad(COPY, NO_AREA))?;
    let mut copy = areas.copy_out(&chosen).map_err(|e| bad(COPY, e.to_string()))?;
    if !with_lines {
        copy.inner.clear();
    }
    Ok((draft, copy))
}

/// Draw the piece `copy`, whose lines look like those of the draft they are of, moved by `by` (pt).
fn write_areas(d: &mut Document, parent: Option<NodeId>, draft: &[(NodeId, Line)], copy: &CopiedOut, name: String, by: Vec2) -> Result<Made> {
    let outline = d.alloc_id();
    let mut path = Node::path(outline, PathData::single(subpath_of(&copy.outline)), Appearance::basic(Paint::None, black(), 1.0));
    path.name = Some("Umriss".into());
    let mut children = vec![Arc::new(path)];
    for (line, from) in &copy.inner {
        let Some((source, _)) = draft.get(*from) else { continue };
        let mut n = sibling_with(d, *source, PathData::single(subpath_of(line)))?;
        bridge::set_data(&mut n, bridge::GIVEN, None);
        children.push(Arc::new(n));
    }
    let id = d.alloc_id();
    let mut group = Node::group(id, children);
    group.name = Some(name.clone());
    group.transform(Affine::translate(by), Scaling::default());
    d.insert(parent, usize::MAX, group)?;
    Ok(Made { group: id, outline, name })
}

/// How far to move a copy so that it lies right of the whole draft, on nothing else (pt).
pub(super) fn right_of(doc: &Document, draft: &[Line], copy: &Line) -> Vec2 {
    let own = Affine::scale(PT_PER_CM) * copy.to_path();
    let own = own.bounding_box();
    let right = draft.iter().map(|l| l.to_path().bounding_box().x1).fold(f64::MIN, f64::max) * PT_PER_CM;
    let gap = GAP * PT_PER_CM;
    let mut others = vec![];
    doc.walk(|n| {
        if !matches!(n.kind, NodeKind::Layer { .. } | NodeKind::Group { .. }) {
            others.extend(n.geometric_bounds());
        }
    });
    let mut x = right + gap;
    // Each step goes past one object at least, so this ends.
    for _ in 0..=others.len() {
        let there = own + Vec2::new(x - own.x0, 0.0);
        let on = |b: &&craft_geom::Rect| b.x0 < there.x1 && b.x1 > there.x0 && b.y0 < there.y1 && b.y1 > there.y0;
        let Some(next) = others.iter().filter(on).map(|b| b.x1).max_by(f64::total_cmp) else { break };
        x = next + gap;
    }
    Vec2::new(x - own.x0, 0.0)
}

/// Is there anything on the page within `rect`?
pub(super) fn has_art(doc: &Document, rect: craft_geom::Rect) -> bool {
    let mut on = false;
    doc.walk(|n| {
        on |= !matches!(n.kind, NodeKind::Layer { .. } | NodeKind::Group { .. })
            && n.geometric_bounds().is_some_and(|b| b.x0 < rect.x1 && b.x1 > rect.x0 && b.y0 < rect.y1 && b.y1 > rect.y0);
    });
    on
}

/// The name of the next step's artboard: "Schritt" with a number no other has.
pub(super) fn step_name(d: &Document) -> String {
    let taken = |name: &str| d.artboards.iter().any(|a| a.name == name);
    (d.artboards.len().max(1)..).map(|n| format!("Schritt {n}")).find(|name| !taken(name)).unwrap_or_default()
}

/// The index of the view's active artboard, else of the one the document opened on, else the first.
pub(super) fn active_artboard(st: &crate::DocState) -> usize {
    let at = |id: Option<u32>| id.and_then(|id| st.doc.artboards.iter().position(|a| a.id == id));
    at(st.active_artboard).or_else(|| at(st.doc.opened_artboard)).unwrap_or(0)
}

fn step(s: &mut Session, _p: &Value) -> Result<Value> {
    let index = active_artboard(s.doc()?);
    let art = artboards_art(s, &[index], true, true, false)?.into_iter().flat_map(|(_, art)| art).collect::<Vec<_>>();
    let (new, name, id) = s.edit("New Step", |d, sel| {
        // The step before gets its name, too, unless it was given one.
        if let Some(board) = d.artboards.get_mut(index).filter(|a| a.name.starts_with("Artboard")) {
            board.name = format!("Schritt {}", index + 1);
        }
        let rect = d.artboards.get(index).map(|a| a.rect).ok_or_else(|| EngineError::Other("there is no artboard".into()))?;
        let by = beside_artboards(d, rect);
        let (new, _) = copy_artboard(d, index, by, &art, Scaling::default())?;
        let name = step_name(d);
        let board = d.artboards.get_mut(new).ok_or_else(|| EngineError::Other("the artboard was not copied".into()))?;
        board.name.clone_from(&name);
        sel.clear();
        Ok((new, name, board.id))
    })?;
    s.doc_mut()?.active_artboard = Some(id);
    Ok(json!({ "index": new, "name": name }))
}
