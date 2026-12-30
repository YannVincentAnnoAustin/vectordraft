//! Pattern cutting (VectorDraft): turning a part of a pattern piece, measuring a piece, and the
//! invented test piece. The calculations are the `schnitt-kern` crate's; pieces are found in the
//! document and written back through [`vectorcraft_tools::schnitt::bridge`].

use std::collections::BTreeMap;
use std::sync::Arc;

use craft_geom::{PathData, Point, Rect};
use schnitt_kern::allowance::keep;
use schnitt_kern::{Amount, Cut, InnerPart, Line, Side, Turned, drawn_cut, measure};
use serde_json::{Value, json};
use vectorcraft_color::{Color, Paint};
use vectorcraft_doc::{Appearance, Document, Node, NodeId, NodeKind, Scaling};
use vectorcraft_tools::schnitt::bridge::{self, Found, PT_PER_CM, subpath_of, to_cm, to_pt};
use vectorcraft_tools::schnitt::profile;

use super::draw2;
use super::panelcmds::beside_artboards;
use super::{CommandSpec, always, bad, cmd, finite_numbers, has_doc, id_param, number_or, str_param};
use crate::{EngineError, Result, Session};

mod allowance;
mod block;
mod book;
mod cloth;
mod dxf;
mod export;
mod finished;
mod formulas;
mod label;
mod lapel;
mod layout;
mod mappe;
mod marks;
mod parts;
mod picked;
mod placket;
mod pocket;
mod points;
pub mod profiles;
mod room;
mod round;
mod sleeve;
mod smooth;
mod spread;
pub(crate) mod steps;
mod take;
mod unfold;

const TURN: &str = "schnitt.turn";
const MEASURE: &str = "schnitt.measure";
/// The name of the line that a closed dart leaves.
const OLD_DART: &str = "Alter Abnäher";
/// The width of the lines the commands draw (pt).
const HAIR: f64 = 0.5;

pub fn specs() -> Vec<CommandSpec> {
    let mut specs = vec![
        cmd!(
            "schnitt.turn",
            "Cut and Turn",
            [],
            None,
            "{id: the outline of a pattern piece (a closed path; in a group the lines on it belong to it), start?: [x, y] pt on its edge, tip?: [x, y] pt on its edge (a dart's tip, or the point to turn around), handles?: [[x, y], [x, y]] pt (the cut is a curve from start to tip with these two handles; straight by default), line?: the id of an open path instead of start and tip (straight or curved without a corner, drawn on the piece from its edge to a dart's tip or from edge to edge; its ends may miss by 1 mm, what sticks out beyond the edge is left off; the path goes, unless it belongs to a draft or reaches far beyond the piece), at?: [x, y] pt (without a dart the end nearer to it opens; the line's first point by default), side?: \"small\" (default)|\"large\"|\"a\"|\"b\" (the part that turns), percent? (100 closes the dart at the tip) | cm? (the opening at the edge, straight across) | degrees? (positive opens the cut; one of the three), reach?: pt=0.5 (how far start and tip may be off the edge)} cuts the piece from start to tip and turns one part around the tip. The outline stays one closed path; a dart closed exactly leaves one line, and lines on the piece are divided at the cut and turn along. One undo step, none for a turn of 0 → {degrees, percent (null without a dart), opening: cm, closed, joined, step: cm between the ends of the closed dart's legs that stays at the seam, evened: cm by which they differed and that was evened out (up to 0.05, half on each side), ids}",
            has_doc,
            turn
        ),
        cmd!(
            query "schnitt.measure",
            "Measure Pattern Piece",
            [],
            None,
            "{id: the outline of a pattern piece} → {id, area: cm², length: cm, seams: [{from: [x, y] pt, to: [x, y] pt, length: cm}] (from corner to corner), lines: [{id, length: cm}]}",
            has_doc,
            measure_piece
        ),
        cmd!(
            "schnitt.testPiece",
            "Insert Test Piece",
            [],
            None,
            "{at?: [x, y] pt (where its neck point at the centre front starts)} draws an invented front piece with a shoulder dart, bust and waist line and a control square of 10 × 10 cm. Without an open document it makes one in centimetres first; without `at`, an active artboard with art on it stays as it is and the piece goes onto a new one → {id: the group, outline, index: the artboard's, when one was added}",
            always,
            test_piece
        ),
    ];
    specs.extend(parts::specs());
    specs.extend(allowance::specs());
    specs.extend(label::specs());
    specs.extend(layout::specs());
    specs.extend(cloth::specs());
    specs.extend(marks::specs());
    specs.extend(spread::specs());
    specs.extend(steps::specs());
    specs.extend(take::specs());
    specs.extend(formulas::specs());
    specs.extend(unfold::specs());
    specs.extend(pocket::specs());
    specs.extend(points::specs());
    specs.extend(profiles::specs());
    specs.extend(round::specs());
    specs.extend(placket::specs());
    specs.extend(book::specs());
    specs.extend(lapel::specs());
    specs.extend(block::specs());
    specs.extend(export::specs());
    specs.extend(mappe::specs());
    specs.extend(dxf::specs());
    specs.extend(sleeve::specs());
    specs.extend(smooth::specs());
    specs
}

fn point(p: &Value, key: &str, c: &str) -> Result<Point> {
    let [x, y] = p.get(key).and_then(finite_numbers).ok_or_else(|| bad(c, format!("`{key}` must be a point [x, y]")))?;
    Ok(Point::new(x, y))
}

/// The piece `p` names, which must be one that can be edited.
fn piece(s: &Session, p: &Value, c: &str) -> Result<Found> {
    let id = id_param(p, "id").ok_or_else(|| bad(c, "`id` must be the outline of a pattern piece"))?;
    let d = &s.doc()?.doc;
    d.node(id).ok_or(EngineError::NoNode(id))?;
    bridge::piece_of(d, id).ok_or_else(|| bad(c, "this is not a pattern piece: it needs a closed outline in one part"))
}

fn amount(p: &Value) -> Result<Amount> {
    let given: Vec<&str> = ["percent", "cm", "degrees"].into_iter().filter(|k| p.get(*k).is_some_and(|v| !v.is_null())).collect();
    let [key] = given.as_slice() else { return Err(bad(TURN, "give exactly one of `percent`, `cm` and `degrees`")) };
    let v = number_or(p, key, 0.0, TURN)?;
    if !v.is_finite() {
        return Err(bad(TURN, format!("`{key}` must be a finite number")));
    }
    Ok(match *key {
        "percent" => Amount::Percent(v),
        "cm" => Amount::Cm(v),
        _ => Amount::Degrees(v),
    })
}

/// The cut along the drawn line `id`, from where it starts to the point it turns around, and whether the
/// line goes with the turn.
fn along_line(s: &Session, p: &Value, found: &Found, id: NodeId) -> Result<(Line, bool)> {
    if ["start", "tip", "handles"].iter().any(|k| p.get(*k).is_some_and(|v| !v.is_null())) {
        return Err(bad(TURN, "give either `line` or `start` and `tip`"));
    }
    let d = &s.doc()?.doc;
    let n = d.node(id).ok_or(EngineError::NoNode(id))?;
    let drawn = match n.path_data().map(|d| d.subpaths.as_slice()) {
        Some([only]) if !only.closed && id != found.outline => bridge::line_in(n, only),
        _ => return Err(bad(TURN, "`line` must be an open path in one part")),
    };
    let near = match p.get("at").filter(|v| !v.is_null()) {
        Some(_) => Some(to_cm(point(p, "at", TURN)?)),
        None => drawn.nodes.first().map(|n| n.p),
    };
    let cut = near.and_then(|near| drawn_cut(&found.piece.outline, &drawn, near));
    let cut = cut.ok_or_else(|| bad(TURN, "the line does not lie on the piece"))?.map_err(|e| bad(TURN, e.to_string()))?;
    Ok((cut, parts::goes(d, found, id, &drawn)))
}

/// The cut from `start` to `tip`, straight or with the two `handles` of a curve.
fn from_ends(p: &Value) -> Result<Line> {
    let (start, tip) = (to_cm(point(p, "start", TURN)?), to_cm(point(p, "tip", TURN)?));
    let Some(handles) = p.get("handles").filter(|v| !v.is_null()) else { return Ok(Line::polyline([start, tip])) };
    let given = handles.as_array().map(Vec::as_slice);
    let at = |v: &Value| finite_numbers(v).map(|[x, y]| to_cm(Point::new(x, y)));
    let both = if let Some([a, b]) = given { at(a).zip(at(b)) } else { None };
    let (a, b) = both.ok_or_else(|| bad(TURN, "`handles` must be two points [[x, y], [x, y]]"))?;
    Ok(Line { nodes: vec![schnitt_kern::Node::new(start, start, a), schnitt_kern::Node::new(tip, b, tip)], closed: false })
}

fn turn(s: &mut Session, p: &Value) -> Result<Value> {
    let mut found = piece(s, p, TURN)?;
    if !s.doc()?.doc.is_editable(found.outline) {
        return Err(bad(TURN, "the piece is locked or hidden"));
    }
    let amount = amount(p)?;
    let reach = number_or(p, "reach", 0.5, TURN)?.clamp(0.0, 100.0) / PT_PER_CM;
    let mut gone = None;
    let line = match id_param(p, "line") {
        Some(id) => {
            let (line, goes) = along_line(s, p, &found, id)?;
            gone = goes.then_some(id);
            line
        }
        None => from_ends(p)?,
    };
    // The line that goes is not divided or turned first.
    if let Some(id) = gone {
        let (inner, lines) =
            std::mem::take(&mut found.piece.inner).into_iter().zip(std::mem::take(&mut found.lines)).filter(|(_, l)| l.0 != id).unzip();
        (found.piece.inner, found.lines) = (inner, lines);
    }
    let cut = Cut::plan_along(&found.piece, &line, reach).map_err(|e| bad(TURN, e.to_string()))?;
    let side = match str_param(p, "side").unwrap_or("small") {
        "small" => cut.smaller(),
        "large" => cut.smaller().other(),
        "a" => Side::A,
        "b" => Side::B,
        _ => return Err(bad(TURN, "`side` must be \"small\", \"large\", \"a\" or \"b\"")),
    };
    let angle = cut.angle_for(amount, side).map_err(|e| bad(TURN, e.to_string()))?;
    let dart = cut.dart(side);
    let turned = cut.turn(side, angle);
    let mut out = json!({
        "degrees": angle.to_degrees(),
        "percent": dart.map(|d| 100.0 * angle / d.angle),
        "opening": cut.opening(angle),
        "closed": dart.is_some_and(|d| (d.angle - angle).abs() < 1e-9),
        "joined": turned.joined,
        "step": turned.step,
        "evened": turned.evened,
        "ids": [found.outline.0],
    });
    if angle.abs() < 1e-9 {
        return Ok(out);
    }
    let ids = s.edit("Cut and Turn", |d, sel| {
        let ids = write(d, &found, turned, |p| cut.contains(side, p))?;
        if let Some(id) = gone {
            d.remove(id)?;
            sel.prune(d);
        }
        // Points of the outline that were selected are other points now.
        for id in &ids {
            if sel.contains(*id) {
                sel.select_path_whole(*id);
            }
        }
        Ok(ids)
    })?;
    out["ids"] = json!(ids.iter().map(|i| i.0).collect::<Vec<_>>());
    allowance::warn(s, found.outline, &mut out);
    Ok(out)
}

/// Give `n` one stroke of a hairline's width, painted as its stroke was, no fill and no line profile.
fn hairline(n: &mut Node) {
    profile::note(n, None);
    let paint = n.appearance.stroke().map_or_else(black, |s| s.paint.clone());
    n.appearance = Appearance::basic(Paint::None, paint, HAIR).into();
}

/// A new path with `line`.
fn line_path(id: NodeId, line: &Line, look: Appearance) -> Node {
    let mut n = Node::path(id, PathData::single(subpath_of(line)), look);
    bridge::note_points(&mut n);
    n
}

/// Give path `id` the geometry `path`, which [`subpath_of`] made.
fn set_geometry(d: &mut Document, id: NodeId, path: PathData) -> Result<()> {
    draw2::set_geometry(d, id, path)?;
    d.node_mut(id).into_iter().for_each(bridge::note_points);
    Ok(())
}

/// A copy of path `id` with the geometry `path`, which [`subpath_of`] made.
fn sibling_with(d: &mut Document, id: NodeId, path: PathData) -> Result<Node> {
    let mut n = draw2::sibling_with(d, id, path)?;
    bridge::note_points(&mut n);
    Ok(n)
}

fn black() -> Paint {
    Paint::solid(Color::BLACK)
}

/// Put `turned` in place of the piece `found`. Every path keeps its look; one that the cut divided
/// becomes a path for each part. `moves` tells whether a place of the piece turned along. Returns
/// the paths that changed.
fn write(d: &mut Document, found: &Found, turned: Turned, moves: impl Fn(Point) -> bool) -> Result<Vec<NodeId>> {
    // As it is read back: what the seams are given is noted for these seams.
    let outline = turned.outline.clone().without_doubles();
    let old = &found.piece.outline;
    let given = found.given.as_ref().map(|given| keep::moved((old, given), &outline, 0.0, |p| turned.back(old, p)));
    set_geometry(d, found.outline, PathData::single(subpath_of(&outline)))?;
    let mut ids = vec![found.outline];
    let mut by_path: BTreeMap<NodeId, Vec<InnerPart>> = BTreeMap::new();
    let mut old = vec![];
    for part in turned.inner {
        match part.from.and_then(|i| found.lines.get(i)) {
            Some((id, _)) => by_path.entry(*id).or_default().push(part),
            None => old.push(part.line),
        }
    }
    for (id, parts) in by_path {
        if parts.iter().any(|p| p.moved || p.divided) {
            ids.extend(write_lines(d, id, parts)?);
        }
    }
    let turn = craft_geom::Affine::scale(PT_PER_CM) * turned.by * craft_geom::Affine::scale(1.0 / PT_PER_CM);
    for (id, centre) in &found.others {
        if moves(*centre)
            && let Some(n) = d.node_mut(*id)
        {
            n.transform(turn, Scaling::default());
            ids.push(*id);
        }
    }
    if let Some(given) = given {
        allowance::renew(d, found.outline, found.cutting, &outline, &given)?;
    } else {
        marks::renew(d, found.outline, &outline, None)?;
    }
    for line in old {
        ids.push(add_line(d, found.outline, &line, OLD_DART)?);
    }
    Ok(ids)
}

/// Path `id` made of `parts`: one path when nothing was divided and all of it turned, otherwise a
/// path for each part, right above one another.
fn write_lines(d: &mut Document, id: NodeId, parts: Vec<InnerPart>) -> Result<Vec<NodeId>> {
    let whole = |parts: &[InnerPart]| PathData::new(parts.iter().map(|p| subpath_of(&p.line)).collect());
    if parts.iter().all(|p| p.moved && !p.divided) {
        set_geometry(d, id, whole(&parts))?;
        return Ok(vec![id]);
    }
    let mut ids = vec![id];
    let mut pieces = parts.into_iter().map(|p| PathData::single(subpath_of(&p.line)));
    let Some(first) = pieces.next() else { return Ok(vec![]) };
    let mut above = vec![];
    for path in pieces {
        above.push(sibling_with(d, id, path)?);
    }
    set_geometry(d, id, first)?;
    let (parent, at, _) = d.position(id).ok_or(EngineError::NoNode(id))?;
    for (k, n) in above.into_iter().enumerate() {
        ids.push(d.insert(parent, at + 1 + k, n)?);
    }
    Ok(ids)
}

/// Draw `line` on the piece with outline `outline`, right above it. A piece that is a path on its
/// own becomes a group, so that the line belongs to it.
fn add_line(d: &mut Document, outline: NodeId, line: &Line, name: &str) -> Result<NodeId> {
    let mut n = sibling_with(d, outline, PathData::single(subpath_of(line)))?;
    n.name = Some(name.into());
    hairline(&mut n);
    add_node(d, outline, n)
}

/// Put `n` right above the outline of a piece, in the piece's group.
fn add_node(d: &mut Document, outline: NodeId, n: Node) -> Result<NodeId> {
    let id = n.id;
    let (parent, at, _) = d.position(outline).ok_or(EngineError::NoNode(outline))?;
    let grouped = parent.and_then(|p| d.node(p)).is_some_and(|p| matches!(p.kind, NodeKind::Group { clip: false, .. }));
    if grouped {
        d.insert(parent, at + 1, n)?;
    } else {
        let piece = d.remove(outline)?;
        let group = d.alloc_id();
        d.insert(parent, at, Node::group(group, vec![piece, Arc::new(n)]))?;
    }
    Ok(id)
}

fn measure_piece(s: &mut Session, p: &Value) -> Result<Value> {
    let found = piece(s, p, MEASURE)?;
    let xy = |p: Point| [to_pt(p).x, to_pt(p).y];
    let outline = &found.piece.outline;
    let seams: Vec<Value> = measure::seams(outline).iter().map(|s| json!({ "from": xy(s.start), "to": xy(s.end), "length": s.length })).collect();
    let lines: Vec<Value> =
        found.piece.inner.iter().zip(&found.lines).map(|(l, (id, _))| json!({ "id": id.0, "length": measure::length(l) })).collect();
    Ok(json!({ "id": found.outline.0, "area": measure::area(outline), "length": measure::length(outline), "seams": seams, "lines": lines }))
}

/// How far the test piece stays off the artboard's corner (cm).
const MARGIN: f64 = 5.0;
/// The size of the test piece's artboard: 50 × 60 cm (pt).
const SHEET: (f64, f64) = (50.0 * PT_PER_CM, 60.0 * PT_PER_CM);

fn test_piece(s: &mut Session, p: &Value) -> Result<Value> {
    let fresh = s.active().is_none();
    if fresh {
        s.execute("file.new", &json!({ "name": "Testschnitt", "width": "50 cm", "height": "60 cm", "units": "Centimeters" }))?;
    }
    let index = parts::active_artboard(s.doc()?);
    let mut beside = None;
    let at = match p.get("at") {
        Some(v) if !v.is_null() => to_cm(point(p, "at", "schnitt.testPiece")?),
        _ => {
            let d = &s.doc()?.doc;
            let mut corner = d.artboards.get(index).map_or(Point::ZERO, |a| a.rect.origin());
            if let Some(board) = d.artboards.get(index).filter(|a| parts::has_art(d, a.rect)) {
                corner += beside_artboards(d, board.rect);
                beside = Some(Rect::from_origin_size(corner, SHEET));
            }
            to_cm(corner) + (MARGIN, MARGIN)
        }
    };
    let parent = s.doc()?.target_parent()?;
    let (piece, names) = schnitt_kern::sample::front();
    let to = craft_geom::Affine::translate(at.to_vec2());
    let (group, outline, added) = s.edit("Insert Test Piece", |d, sel| {
        if let Some(board) = d.artboards.first_mut().filter(|_| fresh) {
            board.name = "Schritt 1".into();
        }
        let added = beside.map(|rect| {
            let name = parts::step_name(d);
            layout::add_artboard(d, name, rect)
        });
        let mut path = |line: &Line, name: &str, width: f64| {
            let id = d.alloc_id();
            let mut n = line_path(id, &line.turned(to), Appearance::basic(Paint::None, black(), width));
            n.name = Some(name.into());
            Arc::new(n)
        };
        let mut children = vec![path(&piece.outline, "Umriss", 1.0)];
        children.extend(piece.inner.iter().zip(names).map(|(l, name)| path(l, name, HAIR)));
        let outline = children.first().map_or(NodeId(0), |n| n.id);
        let id = d.alloc_id();
        let mut group = Node::group(id, children);
        group.name = Some("Testschnitt".into());
        d.insert(parent, usize::MAX, group)?;
        sel.clear();
        Ok((id, outline, added))
    })?;
    let mut out = json!({ "id": group.0, "outline": outline.0 });
    if let Some(index) = added {
        out["index"] = json!(index);
        let st = s.doc_mut()?;
        st.active_artboard = st.doc.artboards.get(index).map(|a| a.id);
    }
    Ok(out)
}
