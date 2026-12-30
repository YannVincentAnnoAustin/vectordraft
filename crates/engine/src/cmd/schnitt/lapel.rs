//! The lapel collar.

use craft_geom::{PathData, Vec2};
use schnitt_kern::allowance::keep;
use schnitt_kern::lapel::{Collar, Measures, Shape, back, lapel};
use schnitt_kern::{Line, measure};
use serde_json::{Value, json};
use vectorcraft_doc::{Document, NodeId};
use vectorcraft_tools::schnitt::bridge::{Found, subpath_of};
use vectorcraft_tools::schnitt::lapel::{LENGTHS, SAME_PIECE, length_of};

use super::super::{CommandSpec, bad, cmd, has_doc, number_or};
use super::placket::{New, given_for, part_beside};
use super::pocket::drawn;
use super::room::{settle, show, skin};
use super::{HAIR, add_node, allowance, marks, piece, set_geometry};
use crate::{Result, Session};

const COMMAND: &str = "schnitt.lapel";

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "schnitt.lapel",
        "Lapel Collar",
        [],
        None,
        "{front: the outline of the front, frontSeam: the number of its straight front edge in schnitt.measure's `seams` (from 0), at: cm (how far below the edge's upper end the lapel begins), back: the outline of the back, backSeam: the number of its neck (both pieces stand upright), shape?: \"notched\" (falling; the default)|\"peaked\", overlap?: cm=2 (how far the front goes on past this edge; 0 when it has its overlap), wider?: cm=0 (how much wider the neck gets at both shoulders; at the centre back half of it), stand?: cm=2 (at the shoulder; 0.5 more at the centre back), collar?: cm=4 (its height at the centre back from the roll line), spring?: cm=0.5 (more makes the collar's outer edge longer), width?: cm=7 (the lapel's, square to the roll line), gorge?: cm=5 (how far down the neckline from the shoulder the seam between collar and lapel begins, 4 at least), notch?: cm=3.5 (the lapel's upper edge beside the collar), point?: cm=3.5 (the collar's front edge), round?: cm=0 (how far before and behind the corners of lapel and collar their rounding begins), roll?: cm=0.5 (what the upper collar and the facing are larger at their outer edges), facing?: cm=7 (its width from the centre front; 0 for none), shoulder?: cm=3 (what it takes of the shoulder), buttons?: number=3, spacing?: cm=8, hole?: cm=2 (a buttonhole's length; 0 for none)} gives the front a lapel and draws half of the under collar, half of the upper collar and the facing beside it → {id, under, upper, facing?: their outlines, neck: cm (half of the back neck), seam: cm (the collar's from the centre back to its front edge), buttons: how many have room, bounds?: [x0, y0, x1, y1] pt around the front and the new pieces}",
        has_doc,
        run
    )]
}

/// The piece `key` names and the number of the seam that belongs to it.
fn part(s: &Session, p: &Value, key: &str) -> Result<(Found, usize)> {
    let found = piece(s, &json!({ "id": p.get(key) }), COMMAND)?;
    if !s.doc()?.doc.is_editable(found.outline) {
        return Err(bad(COMMAND, "the piece is locked or hidden"));
    }
    let number = p.get(format!("{key}Seam")).and_then(Value::as_u64).and_then(|i| usize::try_from(i).ok());
    let all = measure::seams(&found.piece.outline).len();
    let seam = number.filter(|i| *i < all).ok_or_else(|| bad(COMMAND, format!("`{key}Seam` is not the number of a seam of this piece")))?;
    Ok((found, seam))
}

fn measures(p: &Value) -> Result<Measures> {
    let mut m = Measures::default();
    for (key, least, most) in LENGTHS {
        if let Some(own) = length_of(&mut m, key) {
            let v = number_or(p, key, *own, COMMAND)?;
            if !(least..=most).contains(&v) {
                return Err(bad(COMMAND, format!("`{key}` must be from {least} to {most} cm")));
            }
            *own = v;
        }
    }
    if let Some(shape) = p.get("shape").filter(|v| !v.is_null()) {
        let shape = shape.as_str().and_then(Shape::from_key);
        m.shape = shape.ok_or_else(|| bad(COMMAND, "`shape` must be \"notched\" or \"peaked\""))?;
    }
    if let Some(n) = p.get("buttons").filter(|v| !v.is_null()) {
        let n = n.as_u64().and_then(|n| usize::try_from(n).ok()).filter(|n| *n <= 100);
        m.buttons = n.ok_or_else(|| bad(COMMAND, "`buttons` must be a number from 0 to 100"))?;
    }
    Ok(m)
}

/// Give the piece `found` the outline `new`, whose segments come from `from`.
fn reshape(d: &mut Document, found: &Found, new: &Line, from: &[Option<usize>]) -> Result<()> {
    set_geometry(d, found.outline, PathData::single(subpath_of(new)))?;
    match given_for(found, new, from) {
        Some(given) => {
            allowance::renew(d, found.outline, found.cutting, new, &given)?;
            Ok(())
        }
        None => marks::renew(d, found.outline, new, None),
    }
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let (front, edge) = part(s, p, "front")?;
    let (behind, neck) = part(s, p, "back")?;
    if front.outline == behind.outline {
        return Err(bad(COMMAND, SAME_PIECE));
    }
    let at = number_or(p, "at", f64::NAN, COMMAND)?;
    if !at.is_finite() {
        return Err(bad(COMMAND, "`at` must be how far below the neck the lapel begins, in cm"));
    }
    let m = measures(p)?;
    let wide = back(&behind.piece, neck, m.wider).map_err(|e| bad(COMMAND, e.to_string()))?;
    let made = lapel(&front.piece, edge, at, wide.neck, &m).map_err(|e| bad(COMMAND, e.to_string()))?;
    let parent = s.doc()?.target_parent()?;
    let stays = s.makes_steps();
    let parts = s.edit("Lapel Collar", |d, sel| {
        if m.wider > 0.0 {
            reshape(d, &behind, &wide.outline, &wide.segments)?;
        }
        reshape(d, &front, &made.outline, &made.segments)?;
        let one = |line: &Line| vec![line.clone()];
        let lines = [
            (one(&made.centre), "Vordere Mitte"),
            (one(&made.roll), "Reversbruch"),
            (made.crosses.clone(), "Knöpfe"),
            (made.holes.clone(), "Knopflöcher"),
        ];
        for (all, name) in lines.iter().rev().filter(|(all, _)| !all.is_empty()) {
            let n = drawn(d, all, name, HAIR);
            add_node(d, front.outline, n)?;
        }
        let places = [made.begins, made.ends];
        notches(d, front.outline, &made.outline, &places)?;
        for id in [front.outline, behind.outline] {
            if sel.contains(id) {
                sel.select_path_whole(id);
            }
        }
        settle(d, front.outline, &skin(&front.piece.outline, front.given.as_deref()), stays)?;
        let mut parts = vec![];
        for (name, collar) in [("Unterkragen", &made.under), ("Oberkragen", &made.upper)] {
            parts.push(collar_beside(d, &front, collar, name, parent)?);
        }
        if let Some(f) = &made.facing {
            let new = New { outline: &f.piece.outline, lines: &[], given: given_for(&front, &f.piece.outline, &f.segments), name: "Beleg" };
            parts.push(part_beside(d, &front, new, parent, |d, id| notches(d, id, &f.piece.outline, &places))?.1);
        }
        Ok(parts)
    })?;
    let mut out = json!({
        "id": front.outline.0, "neck": wide.neck, "seam": wide.neck + made.neck, "buttons": made.crosses.len() / 2,
    });
    for (key, id) in ["under", "upper", "facing"].into_iter().zip(&parts) {
        out[key] = json!(id.0);
    }
    show(&s.doc()?.doc, parts.iter().copied().chain([front.outline]), &mut out);
    allowance::warn(s, front.outline, &mut out);
    if made.crosses.len() / 2 < m.buttons && out.get("warning").is_none() {
        out["warning"] = json!("Not all buttons have room");
    }
    Ok(out)
}

fn notches(d: &mut Document, id: NodeId, outline: &Line, places: &[craft_geom::Point]) -> Result<()> {
    let cutting = vectorcraft_tools::schnitt::bridge::piece_of(d, id).and_then(|f| f.cutting).and_then(|c| marks::line_of(d, c));
    marks::add_notches(d, id, outline, cutting.as_ref(), places)
}

/// Draw half a collar beside the front. The upper one runs along the grain at its centre back, the under
/// one is cut on the bias.
fn collar_beside(d: &mut Document, front: &Found, collar: &Collar, name: &str, parent: Option<NodeId>) -> Result<NodeId> {
    let bias = name == "Unterkragen";
    let along = if bias { Vec2::new(collar.centre.x - collar.centre.y, collar.centre.x + collar.centre.y) } else { collar.centre };
    let none = vec![None; collar.outline.segments()];
    let given: Option<Vec<keep::Given>> = given_for(front, &collar.outline, &none);
    let new = New { outline: &collar.outline, lines: &[(&collar.roll, "Kragenbruch")], given, name };
    let made = part_beside(d, front, new, parent, |d, id| {
        notches(d, id, &collar.outline, &[collar.at_shoulder])?;
        marks::add_grain(d, id, &collar.outline, collar.middle, along)
    })?;
    Ok(made.1)
}
