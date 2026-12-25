//! What the pocket command is given.

use craft_geom::{Point, Vec2};
use schnitt_kern::measure::seams;
use schnitt_kern::pocket::{At, Corner, Field, Kind, Settings};
use serde_json::Value;
use vectorcraft_doc::Document;
use vectorcraft_tools::schnitt::bridge::{Found, to_cm};
use vectorcraft_tools::schnitt::pocket::place::{corner_at, down_of};

use super::super::super::{bad, number_or, switch_or, text_param};
use super::super::point;
use super::COMMAND;
use crate::Result;

/// How far a place may be off the edge it is meant to be on (cm).
const REACH: f64 = 1.0;

/// The kind of pocket with its measures, where it goes and the way down on the piece.
pub(super) fn read(d: &Document, found: &Found, p: &Value) -> Result<(Settings, At, Vec2)> {
    let kind = match text_param(p, "kind", COMMAND)? {
        None => Kind::default(),
        Some(key) => Kind::from_key(key).ok_or_else(|| {
            let all = Kind::ALL.map(|k| format!("\"{}\"", k.key())).join(", ");
            bad(COMMAND, format!("`kind` must be one of {all}"))
        })?,
    };
    for (key, _) in p.as_object().into_iter().flatten().filter(|(_, v)| !v.is_null()) {
        kind.takes(key).map_err(|e| bad(COMMAND, e))?;
    }
    let mut set = Settings::of(kind);
    for (field, usual, _) in kind.fields() {
        let (key, (least, most)) = (field.key(), field.range());
        let v = number_or(p, key, *usual, COMMAND)?;
        if v <= 0.0 && least > 0.0 {
            return Err(bad(COMMAND, "The measures of the pocket must be larger than 0"));
        }
        if !(least..=most).contains(&v) {
            return Err(bad(COMMAND, format!("`{key}` must be from {least} to {most}")));
        }
        set.set(*field, v);
    }
    for (tick, usual) in kind.ticks() {
        set.tick(*tick, switch_or(p, tick.key(), *usual, COMMAND)?);
    }
    let down = down_of(d, found);
    let at = if kind.is_drawn() {
        At::Opening { start: to_cm(point(p, "start", COMMAND)?), along: point(p, "along", COMMAND)?.to_vec2() }
    } else if kind == Kind::InSeam {
        let seam = p.get("seam").and_then(Value::as_u64).and_then(|i| usize::try_from(i).ok());
        let seam = seam.filter(|i| *i < seams(&found.piece.outline).len());
        At::Seam(seam.ok_or_else(|| bad(COMMAND, "`seam` is not the number of a seam of this piece"))?)
    } else if given(p, "corner") {
        corner_at(&found.piece, to_cm(point(p, "corner", COMMAND)?), down).map_err(|e| bad(COMMAND, e.to_string()))?.1
    } else {
        between(found, p, &mut set)?
    };
    Ok((set, at, down))
}

fn given(p: &Value, key: &str) -> bool {
    p.get(key).is_some_and(|v| !v.is_null())
}

/// Over the corner between `start` on the waist and `end` on the side seam. How far they are from it are
/// measures of `set`, unless these were typed.
fn between(found: &Found, p: &Value, set: &mut Settings) -> Result<At> {
    let on = |key: &str| {
        let at: Point = to_cm(point(p, key, COMMAND)?);
        let near = found.piece.outline.nearest(at).filter(|n| n.distance <= REACH);
        near.map(|n| n.p).ok_or_else(|| bad(COMMAND, format!("`{key}` must lie on the edge of the piece")))
    };
    let (waist, side) = (on("start")?, on("end")?);
    let corner = Corner::find(&found.piece, waist, side).map_err(|e| bad(COMMAND, e.to_string()))?;
    for (field, cm) in [Field::Waist, Field::Side].into_iter().zip(corner.from_corner) {
        let (least, most) = field.range();
        if !given(p, field.key()) {
            if !(least..=most).contains(&cm) {
                return Err(bad(COMMAND, format!("the opening must begin and end from {least} to {most} cm from the corner")));
            }
            set.set(field, cm);
        }
    }
    Ok(At::Seams { waist, side })
}
