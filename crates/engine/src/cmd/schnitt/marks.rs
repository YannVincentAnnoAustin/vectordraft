//! Notches and grain lines in the document. A notch is a path in the piece's group whose first point
//! is on the seam line; it is drawn anew when the allowance changes.

use craft_geom::{PathData, Point, Vec2};
use schnitt_kern::marks::Arrow;
use schnitt_kern::measure::seams;
use schnitt_kern::shape::inside;
use schnitt_kern::{Line, Node, marks};
use serde_json::{Value, json};
use vectorcraft_doc::{Document, NodeId};
use vectorcraft_tools::schnitt::bridge::{self, Found, MARK, subpath_of, to_cm};

use super::super::{CommandSpec, bad, cmd, has_doc, id_param, str_param};
use super::{add_line, piece, point, set_geometry};
use crate::{Result, Session};

const COMMAND: &str = "schnitt.mark";
/// Two notches nearer to each other than this are the same one (cm).
const SAME_NOTCH: f64 = 0.1;
/// How far from square a notch may move to a seam that took the place of its own (the cosine).
const SQUARE: f64 = 0.35;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "schnitt.mark",
        "Mark Piece",
        [],
        None,
        "{id: the outline of a pattern piece, kind: \"notch\"|\"grain\", at: [x, y] pt (a notch goes on the seam nearest to it, the grain line through it), along?: [x, y] (the grain line's direction, down the page by default), arrow?: \"down\" (default)|\"up\"|\"both\" (where the grain line's arrow points; a level line points the way of along for down, against it for up)} or {change: the id of a grain line, arrow?} or {remove: the id of a mark}: marks the piece, turns a grain line's arrow without moving the line, or takes a mark away. A notch runs square from the seam line to the cutting line and follows both; a piece has one grain line → {id: the mark, or null}",
        has_doc,
        mark
    )]
}

fn mark(s: &mut Session, p: &Value) -> Result<Value> {
    if let Some(id) = id_param(p, "remove") {
        let d = &s.doc()?.doc;
        if !d.is_editable(id) || !d.node(id).is_some_and(bridge::is_mark) {
            return Err(bad(COMMAND, "`remove` must be a mark that is not locked"));
        }
        s.edit("Remove Mark", |d, sel| {
            d.remove(id)?;
            sel.prune(d);
            Ok(())
        })?;
        return Ok(json!({ "id": null }));
    }
    let arrow = match str_param(p, "arrow") {
        Some(key) => Arrow::named(key).ok_or_else(|| bad(COMMAND, "`arrow` must be \"down\", \"up\" or \"both\""))?,
        None => Arrow::default(),
    };
    if let Some(id) = id_param(p, "change") {
        return change(s, id, arrow);
    }
    let found = piece(s, p, COMMAND)?;
    let doc = &s.doc()?.doc;
    if !doc.is_editable(found.outline) {
        return Err(bad(COMMAND, "the piece is locked or hidden"));
    }
    let at = to_cm(point(p, "at", COMMAND)?);
    let outline = &found.piece.outline;
    let (line, kind, name) = match str_param(p, "kind") {
        Some("notch") => {
            let cutting = found.cutting.and_then(|id| line_of(doc, id));
            (marks::notch(outline, cutting.as_ref(), at), bridge::NOTCH, "Knips")
        }
        Some("grain") => {
            let along = if p.get("along").is_some_and(|v| !v.is_null()) { point(p, "along", COMMAND)?.to_vec2() } else { Vec2::new(0.0, 1.0) };
            (marks::grain_pointing(outline, at, along, arrow), bridge::GRAIN, "Fadenlauf")
        }
        _ => return Err(bad(COMMAND, "`kind` must be \"notch\" or \"grain\"")),
    };
    let line = line.ok_or_else(|| bad(COMMAND, "there is no room for this mark here"))?;
    // The grain line that was there.
    let old = found.others.iter().map(|(id, _)| *id).find(|id| kind == bridge::GRAIN && doc.node(*id).is_some_and(bridge::is_grain));
    let id = s.edit("Mark Piece", |d, sel| {
        if let Some(old) = old {
            d.remove(old)?;
        }
        let id = add_mark(d, found.outline, &line, kind, name)?;
        sel.prune(d);
        Ok(id)
    })?;
    Ok(json!({ "id": id.0 }))
}

/// Turn the arrow of the grain line `id` as `arrow` says; its ends stay where they are.
fn change(s: &mut Session, id: NodeId, arrow: Arrow) -> Result<Value> {
    let d = &s.doc()?.doc;
    let old = d.node(id).filter(|n| d.is_editable(id) && bridge::is_grain(n)).and_then(|_| line_of(d, id));
    let ends = old.as_ref().and_then(|l| Some((l.nodes.get(1)?.p, l.nodes.get(4)?.p)));
    let line = ends.and_then(|(a, b)| marks::grain_between(a, b, arrow));
    let line = line.ok_or_else(|| bad(COMMAND, "`change` must be a grain line that is not locked"))?;
    let path = PathData::single(subpath_of(&line));
    if d.node(id).and_then(|n| n.path_data()) != Some(&path) {
        s.edit("Mark Piece", |d, _| set_geometry(d, id, path))?;
    }
    Ok(json!({ "id": id.0 }))
}

fn add_mark(d: &mut Document, outline: NodeId, line: &Line, kind: &str, name: &str) -> Result<NodeId> {
    let id = add_line(d, outline, line, name)?;
    if let Some(n) = d.node_mut(id) {
        bridge::set_data(n, bridge::GIVEN, None);
        bridge::set_data(n, MARK, Some(kind.into()));
    }
    Ok(id)
}

/// A notch at `at` on the piece whose outline is `id`, unless there is one already.
pub(super) fn add_notch(d: &mut Document, id: NodeId, outline: &Line, cutting: Option<&Line>, at: Point) -> Result<()> {
    let others = bridge::piece_of(d, id).map(|f| f.others).unwrap_or_default();
    let on = |other: NodeId| line_of(d, other).and_then(|l| l.nodes.first().map(|n| n.p));
    let there = others.iter().any(|(o, _)| d.node(*o).is_some_and(bridge::is_notch) && on(*o).is_some_and(|p| p.distance(at) < SAME_NOTCH));
    if let Some(line) = marks::notch(outline, cutting, at).filter(|_| !there) {
        add_mark(d, id, &line, bridge::NOTCH, "Knips")?;
    }
    Ok(())
}

/// The grain line of a new piece.
pub(super) fn add_grain(d: &mut Document, id: NodeId, outline: &Line, at: Point, along: Vec2) -> Result<()> {
    if let Some(line) = marks::grain(outline, at, along) {
        add_mark(d, id, &line, bridge::GRAIN, "Fadenlauf")?;
    }
    Ok(())
}

pub(super) fn line_of(d: &Document, id: NodeId) -> Option<Line> {
    bridge::first_line(d.node(id)?)
}

/// Notches of the piece `found` on a seam that moved into the piece: they go along to the seam that took its
/// place, square to it, so that [`renew`] finds them. `from` names for each segment of the outline `new` the one it
/// comes from. One of a stretch that was cut off stays where it is.
pub(super) fn follow(d: &mut Document, found: &Found, new: &Line, from: &[Option<usize>]) -> Result<()> {
    let old = &found.piece.outline;
    let all = seams(old);
    let count = old.nodes.len().max(1);
    let of = |seg: usize| all.iter().position(|s| (seg + count - s.from) % count < (s.to + count - s.from - 1) % count + 1);
    let region = new.to_path();
    let marks: Vec<NodeId> = found.others.iter().map(|(id, _)| *id).filter(|id| d.node(*id).is_some_and(bridge::is_notch)).collect();
    for id in marks {
        let Some(at) = line_of(d, id).and_then(|l| l.nodes.first().map(|n| n.p)) else { continue };
        let Some(own) = old.nearest(at) else { continue };
        if inside(&region, at) || new.nearest(at).is_none_or(|n| n.distance < SAME_NOTCH) {
            continue;
        }
        let seam = of(own.seg);
        let on = |i: usize| {
            let c = new.segment(i).filter(|_| from.get(i).copied().flatten().is_some_and(|s| of(s) == seam))?;
            let near = Line { nodes: vec![Node::new(c.p0, c.p0, c.p1), Node::new(c.p3, c.p2, c.p3)], closed: false }.nearest(at)?;
            let along = (c.p3 - c.p0).normalize();
            let away = near.p - at;
            (away.dot(along).abs() < SQUARE * away.hypot()).then_some(near)
        };
        let near = (0..new.segments()).filter_map(on).min_by(|a, b| a.distance.total_cmp(&b.distance));
        if let Some(line) = near.and_then(|n| marks::notch(new, None, n.p)) {
            set_geometry(d, id, PathData::single(subpath_of(&line)))?;
        }
    }
    Ok(())
}

/// Draw the notches of the piece with outline `id` anew, from where they are on its seam line to its
/// cutting line.
pub(super) fn renew(d: &mut Document, id: NodeId, outline: &Line, cutting: Option<&Line>) -> Result<()> {
    let notches: Vec<(NodeId, Line)> = bridge::piece_of(d, id)
        .map(|f| f.others)
        .unwrap_or_default()
        .into_iter()
        .filter(|(id, _)| d.node(*id).is_some_and(bridge::is_notch))
        .filter_map(|(id, _)| Some((id, line_of(d, id)?)))
        .collect();
    for (id, old) in notches {
        if let Some(new) = old.nodes.first().and_then(|n| marks::notch(outline, cutting, n.p)) {
            set_geometry(d, id, PathData::single(subpath_of(&new)))?;
        }
    }
    Ok(())
}
