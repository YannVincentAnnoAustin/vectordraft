//! Notches and grain lines in the document. A notch is a path in the piece's group whose first point
//! is on the seam line; it is drawn anew when the allowance changes.

use craft_geom::{Affine, PathData, Point, Vec2};
use schnitt_kern::marks::Arrow;
use schnitt_kern::{Line, marks};
use serde_json::{Value, json};
use vectorcraft_doc::{Document, NodeId, Scaling};
use vectorcraft_tools::schnitt::bridge::{self, MARK, PT_PER_CM, subpath_of, to_cm};

use super::super::{CommandSpec, bad, cmd, has_doc, id_param, str_param};
use super::{add_line, piece, point, set_geometry};
use crate::{Result, Session};

const COMMAND: &str = "schnitt.mark";
/// Two notches nearer to each other than this are the same one (cm).
const SAME_NOTCH: f64 = 0.1;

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

/// Notches at `places` on the piece whose outline is `id`, but no second one where there is one already.
pub(super) fn add_notches(d: &mut Document, id: NodeId, outline: &Line, cutting: Option<&Line>, places: &[Point]) -> Result<()> {
    if places.is_empty() {
        return Ok(());
    }
    // Read once: to find what belongs to a piece with hundreds of folds takes long.
    let others = bridge::piece_of(d, id).map(|f| f.others).unwrap_or_default();
    let notches = others.into_iter().filter(|(o, _)| d.node(*o).is_some_and(bridge::is_notch));
    let mut taken: Vec<Point> = notches.filter_map(|(o, _)| Some(line_of(d, o)?.nodes.first()?.p)).collect();
    for at in places {
        if taken.iter().any(|p| p.distance(*at) < SAME_NOTCH) {
            continue;
        }
        if let Some(line) = marks::notch(outline, cutting, *at) {
            taken.extend(line.nodes.first().map(|n| n.p));
            add_mark(d, id, &line, bridge::NOTCH, "Knips")?;
        }
    }
    Ok(())
}

/// A notch at `at` on the piece whose outline is `id`, unless there is one already.
pub(super) fn add_notch(d: &mut Document, id: NodeId, outline: &Line, cutting: Option<&Line>, at: Point) -> Result<()> {
    add_notches(d, id, outline, cutting, &[at])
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

/// The mark `id` of a piece whose outline becomes `new`, after it moved by `by`: a notch that its seam left behind
/// goes along with the seam, or away when that part of the seam is gone; a grain line that reaches out of the piece
/// is drawn anew within it.
pub(super) fn keep_on(d: &mut Document, id: NodeId, (old, new): (&Line, &Line), segments: &[Option<usize>], by: Affine) -> Result<()> {
    const ON: f64 = 0.05;
    let Some((line, n)) = line_of(d, id).zip(d.node(id)) else { return Ok(()) };
    let (notch, grain) = (bridge::is_notch(n), bridge::is_grain(n));
    if notch && let Some(at) = line.nodes.first().map(|n| n.p) {
        if new.nearest(at).is_some_and(|n| n.distance < ON) {
            return Ok(());
        }
        match marks::follow(old, new, segments, by.inverse() * at) {
            Some(to) => {
                if let Some(n) = d.node_mut(id) {
                    n.transform(Affine::translate((to - at) * PT_PER_CM), Scaling::default());
                }
            }
            None => {
                d.remove(id)?;
            }
        }
    } else if grain && let Some((a, b)) = line.nodes.get(1).zip(line.nodes.get(4)).map(|(a, b)| (a.p, b.p)) {
        let path = new.to_path();
        let on = |p: Point| schnitt_kern::shape::inside(&path, p) || new.nearest(p).is_some_and(|n| n.distance < ON);
        if on(a) && on(b) {
            return Ok(());
        }
        let ends = [on(a), on(b)];
        let within = if ends[0] == ends[1] {
            a.midpoint(b)
        } else if ends[0] {
            a.lerp(b, 0.1)
        } else {
            b.lerp(a, 0.1)
        };
        if let Some(line) = marks::grain(new, schnitt_kern::shape::roomy(new, within), b - a) {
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
