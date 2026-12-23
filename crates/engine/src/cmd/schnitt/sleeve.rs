//! The sleeve for an armhole, on an artboard of its own.

use std::sync::Arc;

use craft_geom::kurbo::Shape;
use craft_geom::{Affine, Point, Rect, Size, Vec2};
use schnitt_kern::measure::seams;
use schnitt_kern::over::Over;
use schnitt_kern::sleeve::{Measures, NARROW_ARM, armhole, sleeve};
use serde_json::{Value, json};
use vectorcraft_doc::{Document, Node};
use vectorcraft_tools::schnitt::bridge::{Found, PT_PER_CM};
use vectorcraft_tools::schnitt::sleeve::{check, narrow};

use super::super::panelcmds::beside_artboards;
use super::super::{CommandSpec, bad, cmd, has_doc, number_or, switch_or};
use super::pocket::drawn;
use super::{HAIR, MARGIN, SHEET, layout, marks, parts, piece};
use crate::{Result, Session};

const COMMAND: &str = "schnitt.sleeve";
const NAME: &str = "Ärmel";

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "schnitt.sleeve",
        "Sleeve",
        [],
        None,
        "{front: the outline of the front, frontSeam: the number of its armhole in schnitt.measure's `seams`, from 0 (an open dart in the armhole counts as closed, and the part beyond it belongs to it), back and backSeam: the same of the back; both stand upright, length?: cm=60 (from the top of the cap to the hem), hem?: cm=22 (around it, with a dart), lower?: cm=1 (more makes the cap flatter and the sleeve wider), less?: cm=0.5 (off half the armhole; more makes the sleeve narrower with less ease), dart?: bool=true (an elbow dart; without it the hem's width comes out by itself), marks?: bool=true (the sleeve marks go on both armholes, too)} draws the set-in sleeve for this armhole on an artboard of its own, with its elbow line, fold lines, grain line and notches → {id: the group, outline, index: the artboard's, round, high, across: cm (the armhole), width, cap, ease, arm, hem, stretch: cm, warning? when the upper arm is far narrower than usual}",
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
    let usual = Measures::default();
    let cm = |key: &str, default: f64| number_or(p, key, default, COMMAND);
    let m = Measures {
        length: cm("length", usual.length)?,
        hem: cm("hem", usual.hem)?,
        lower: cm("lower", usual.lower)?,
        less: cm("less", usual.less)?,
        dart: switch_or(p, "dart", usual.dart, COMMAND)?,
    };
    let on_pieces = switch_or(p, "marks", true, COMMAND)?;
    let doc = &s.doc()?.doc;
    if on_pieces && !(doc.is_editable(front.outline) && doc.is_editable(back.outline)) {
        return Err(bad(COMMAND, "the piece is locked or hidden"));
    }
    let made = sleeve(&front_line.line, &back_line.line, &m).map_err(|e| bad(COMMAND, e.to_string()))?;

    let bounds = made.piece.outline.to_path().bounding_box();
    let need = bounds.size() * PT_PER_CM + Size::new(2.0 * MARGIN * PT_PER_CM, 2.0 * MARGIN * PT_PER_CM);
    let size = Size::new(need.width.max(SHEET.0).ceil(), need.height.max(SHEET.1).ceil());
    let active = parts::active_artboard(s.doc()?);
    let from = doc.artboards.get(active).or_else(|| doc.artboards.first()).map_or(Point::ZERO, |a| a.rect.origin());
    let sheet = Rect::from_origin_size(from + beside_artboards(doc, Rect::from_origin_size(from, size)), size);
    let to = Affine::translate(sheet.origin().to_vec2() / PT_PER_CM + Vec2::new(MARGIN, MARGIN) - bounds.origin().to_vec2());

    let outline = made.piece.outline.turned(to);
    let parent = s.doc()?.target_parent()?;
    let (id, at, index) = s.edit("Sleeve", |d, sel| {
        let index = layout::add_artboard(d, name_of(d), sheet);
        let edge = drawn(d, std::slice::from_ref(&outline), "Umriss", 1.0);
        let at = edge.id;
        let mut children = vec![Arc::new(edge)];
        for (line, name) in made.piece.inner.iter().zip(made.names) {
            children.push(Arc::new(drawn(d, &[line.turned(to)], name, HAIR)));
        }
        let id = d.alloc_id();
        let mut group = Node::group(id, children);
        group.name = Some(NAME.into());
        d.insert(parent, usize::MAX, group)?;
        for mark in &made.marks {
            marks::add_notch(d, at, &outline, None, to * mark.at)?;
        }
        let crown = made.marks.iter().find(|m| m.name == "Schulter").map_or(bounds.center(), |m| Point::new(m.at.x, bounds.center().y));
        marks::add_grain(d, at, &outline, to * crown, Vec2::new(0.0, 1.0))?;
        if on_pieces {
            for (found, p) in [(&front, front_line.back(made.on_front)), (&back, back_line.back(made.on_back))] {
                let cutting = found.cutting.and_then(|id| marks::line_of(d, id));
                marks::add_notch(d, found.outline, &found.piece.outline, cutting.as_ref(), p)?;
            }
        }
        sel.clear();
        Ok((id, at, index))
    })?;
    let st = s.doc_mut()?;
    st.active_artboard = st.doc.artboards.get(index).map(|a| a.id);
    let mut out = check(&made.check);
    out["id"] = json!(id.0);
    out["outline"] = json!(at.0);
    out["index"] = json!(index);
    if made.check.arm < NARROW_ARM {
        out["warning"] = json!(narrow(made.check.arm));
    }
    Ok(out)
}

/// "Ärmel", with a number when there is one already.
fn name_of(d: &Document) -> String {
    let taken = |name: &str| d.artboards.iter().any(|a| a.name == name);
    let numbered = (2..).map(|n| format!("{NAME} {n}"));
    std::iter::once(NAME.to_owned()).chain(numbered).find(|name| !taken(name)).unwrap_or_default()
}
