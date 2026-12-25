//! The sleeve for an armhole, on an artboard of its own.

use std::sync::Arc;

use craft_geom::kurbo::Shape;
use craft_geom::{Affine, Point, Rect, Size, Vec2};
use schnitt_kern::Line;
use schnitt_kern::measure::seams;
use schnitt_kern::over::Over;
use schnitt_kern::sleeve::{Kind, Part, Plan, armhole, lower_for_arm, sleeves};
use serde_json::{Value, json};
use vectorcraft_doc::{Document, Node, NodeId};
use vectorcraft_tools::schnitt::bridge::{Found, PT_PER_CM};
use vectorcraft_tools::schnitt::sleeve::{check, warning};

use super::super::panelcmds::beside_artboards;
use super::super::{CommandSpec, bad, cmd, has_doc, number_or, switch_or};
use super::pocket::drawn;
use super::{HAIR, MARGIN, SHEET, layout, marks, parts, piece};
use crate::{Result, Session};

const COMMAND: &str = "schnitt.sleeve";

/// What the artboard of a sleeve is called.
fn name(kind: Kind) -> &'static str {
    match kind {
        Kind::Half => "Ärmel",
        Kind::Narrow => "Ärmel eng",
        Kind::Two => "Zweinahtärmel",
        Kind::Cuff => "Ärmel mit Bündchen",
        Kind::Short => "Ärmel kurz",
        Kind::ToElbow => "Ärmel halblang",
    }
}

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "schnitt.sleeve",
        "Sleeve",
        [],
        None,
        "{front: the outline of the front, frontSeam: the number of its armhole in schnitt.measure's `seams`, from 0 (an open dart in the armhole counts as closed, and the part beyond it belongs to it), back and backSeam: the same of the back; both stand upright, kind?: \"half\" (half wide, one seam; the default)|\"narrow\" (one seam, elbow dart)|\"twoSeams\" (upper and under sleeve)|\"cuff\" (wide, gathered into a cuff of its own)|\"short\"|\"elbow\" (to the elbow or a little below), length?: cm=60, short 24, elbow 40 (from the top of the cap to the hem; with a cuff to the cuff's lower edge), hem?: cm=22, narrow 19, twoSeams 18 (around it, a dart closed, before it is gathered; for cuff, short and elbow it comes out by itself when left out, for cuff 6 cm wider than the straight sleeve), lower?: cm=1 (more makes the cap flatter and the sleeve wider), arm?: cm (around the upper arm; finds `lower` for it), less?: cm=0.5 (off half the armhole; more makes the sleeve narrower with less ease), dart?: bool=true (kind half: an elbow dart; without it the hem's width comes out by itself), bend?: cm=0.8 (twoSeams: how far the back seam bends out above the elbow), cuff?: cm=19 (around the closed cuff), cuffHeight?: cm=5, overlap?: cm=1.5 (the cuff goes on by it past the button and past the buttonhole), slit?: cm=7 (above the cuff; 0 for none), marks?: bool=true (the sleeve marks go on both armholes, too)} draws the set-in sleeve for this armhole on an artboard of its own, each piece as a group with its elbow line, fold lines, grain line and notches → {id: the group, outline (both of the first piece), pieces: [{id, outline, name}], index: the artboard's, round, high, across: cm (the armhole), width, cap, ease, arm, elbow, hem, stretch: cm, backEase: cm (twoSeams: what the back seam is longer on the upper sleeve), cuff: cm (its whole length), gather: cm (what the hem is wider than the closed cuff), warning? when the upper arm is far narrower than usual or the cap does not suit the armhole}",
        has_doc,
        run
    )]
}

/// The piece `key` names and its armhole.
fn armhole_of(s: &Session, p: &Value, key: &str) -> Result<(Found, Over)> {
    let found = piece(s, &json!({ "id": p.get(key) }), COMMAND)?;
    let number = p.get(format!("{key}Seam")).and_then(Value::as_u64).and_then(|i| usize::try_from(i).ok());
    let all = seams(&found.piece.outline).len();
    let seam = number.filter(|i| *i < all).ok_or_else(|| bad(COMMAND, format!("`{key}Seam` is not the number of a seam of this piece")))?;
    let whole = armhole(&found.piece.outline, seam).map_err(|e| bad(COMMAND, e.to_string()))?;
    Ok((found, whole))
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let (front, front_line) = armhole_of(s, p, "front")?;
    let (back, back_line) = armhole_of(s, p, "back")?;
    let plan = plan(p, &front_line.line, &back_line.line)?;
    let on_pieces = switch_or(p, "marks", true, COMMAND)?;
    let doc = &s.doc()?.doc;
    if on_pieces && !(doc.is_editable(front.outline) && doc.is_editable(back.outline)) {
        return Err(bad(COMMAND, "the piece is locked or hidden"));
    }
    let made = sleeves(&front_line.line, &back_line.line, &plan).map_err(|e| bad(COMMAND, e.to_string()))?;

    let boxes = made.parts.iter().map(|part| part.piece.outline.to_path().bounding_box());
    let bounds = boxes.reduce(|a, b| a.union(b)).unwrap_or_default();
    let need = bounds.size() * PT_PER_CM + Size::new(2.0 * MARGIN * PT_PER_CM, 2.0 * MARGIN * PT_PER_CM);
    let size = Size::new(need.width.max(SHEET.0).ceil(), need.height.max(SHEET.1).ceil());
    let active = parts::active_artboard(s.doc()?);
    let from = doc.artboards.get(active).or_else(|| doc.artboards.first()).map_or(Point::ZERO, |a| a.rect.origin());
    let sheet = Rect::from_origin_size(from + beside_artboards(doc, Rect::from_origin_size(from, size)), size);
    let to = Affine::translate(sheet.origin().to_vec2() / PT_PER_CM + Vec2::new(MARGIN, MARGIN) - bounds.origin().to_vec2());

    let parent = s.doc()?.target_parent()?;
    let (pieces, index) = s.edit("Sleeve", |d, sel| {
        let index = layout::add_artboard(d, name_of(d, name(plan.kind)), sheet);
        let mut pieces = vec![];
        for part in &made.parts {
            pieces.push(draw(d, parent, part, to)?);
        }
        if on_pieces {
            for (found, p) in [(&front, front_line.back(made.on_front)), (&back, back_line.back(made.on_back))] {
                let cutting = found.cutting.and_then(|id| marks::line_of(d, id));
                marks::add_notch(d, found.outline, &found.piece.outline, cutting.as_ref(), p)?;
            }
        }
        sel.clear();
        Ok((pieces, index))
    })?;
    let st = s.doc_mut()?;
    st.active_artboard = st.doc.artboards.get(index).map(|a| a.id);
    let mut out = check(&made.check);
    let all: Vec<Value> = pieces.iter().zip(&made.parts).map(|((id, at), part)| json!({ "id": id.0, "outline": at.0, "name": part.name })).collect();
    if let Some(first) = all.first() {
        out["id"] = first["id"].clone();
        out["outline"] = first["outline"].clone();
    }
    out["pieces"] = json!(all);
    out["index"] = json!(index);
    if let Some(warning) = warning(&made.check) {
        out["warning"] = json!(warning);
    }
    Ok(out)
}

/// The sleeve `p` asks for: what it leaves out is as usual for its kind.
fn plan(p: &Value, front: &Line, back: &Line) -> Result<Plan> {
    let kind = match p.get("kind").filter(|k| !k.is_null()) {
        None => Kind::default(),
        Some(k) => {
            let keys = Kind::ALL.map(Kind::key).join("\", \"");
            k.as_str().and_then(Kind::from_key).ok_or_else(|| bad(COMMAND, format!("`kind` must be one of \"{keys}\"")))?
        }
    };
    let usual = Plan::of(kind);
    let cm = |key: &str, default: f64| number_or(p, key, default, COMMAND);
    let given = |key: &str| p.get(key).is_some_and(|v| !v.is_null());
    let mut plan = Plan {
        kind,
        length: cm("length", usual.length)?,
        hem: if given("hem") { Some(cm("hem", 0.0)?) } else { usual.hem },
        lower: cm("lower", usual.lower)?,
        less: cm("less", usual.less)?,
        dart: switch_or(p, "dart", usual.dart, COMMAND)?,
        bend: cm("bend", usual.bend)?,
        cuff: cm("cuff", usual.cuff)?,
        high: cm("cuffHeight", usual.high)?,
        lap: cm("overlap", usual.lap)?,
        slit: cm("slit", usual.slit)?,
    };
    if given("arm") {
        plan.lower = lower_for_arm(front, back, &plan, cm("arm", 0.0)?).map_err(|e| bad(COMMAND, e.to_string()))?;
    }
    Ok(plan)
}

/// Draw one piece of a sleeve as a group, moved by `to` (cm): the group's id and its outline's.
fn draw(d: &mut Document, parent: Option<NodeId>, part: &Part, to: Affine) -> Result<(NodeId, NodeId)> {
    let outline = part.piece.outline.turned(to);
    let edge = drawn(d, std::slice::from_ref(&outline), "Umriss", 1.0);
    let at = edge.id;
    let mut children = vec![Arc::new(edge)];
    for (line, name) in part.piece.inner.iter().zip(&part.names) {
        children.push(Arc::new(drawn(d, &[line.turned(to)], name, HAIR)));
    }
    let id = d.alloc_id();
    let mut group = Node::group(id, children);
    group.name = Some(part.name.into());
    d.insert(parent, usize::MAX, group)?;
    for mark in &part.marks {
        marks::add_notch(d, at, &outline, None, to * mark.at)?;
    }
    marks::add_grain(d, at, &outline, to * part.grain.0, part.grain.1)?;
    Ok((id, at))
}

/// `name`, with a number when there is one already.
fn name_of(d: &Document, name: &str) -> String {
    let taken = |name: &str| d.artboards.iter().any(|a| a.name == name);
    let numbered = (2..).map(|n| format!("{name} {n}"));
    std::iter::once(name.to_owned()).chain(numbered).find(|name| !taken(name)).unwrap_or_default()
}
