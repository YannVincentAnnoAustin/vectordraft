//! One rounded line in place of two.

use craft_geom::PathData;
use schnitt_kern::allowance::keep;
use schnitt_kern::smooth::ROUNDNESS;
use serde_json::{Value, json};
use vectorcraft_tools::schnitt::bridge::{self, subpath_of};
use vectorcraft_tools::schnitt::smooth::{COMMAND, Picked, WAYS, make, name_of, way_named};

use super::super::draw2::set_geometry;
use super::super::{CommandSpec, bad, cmd, has_doc, id_param, number_or, str_param};
use super::{allowance, marks, point};
use crate::{EngineError, Result, Session};

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "schnitt.smooth",
        "Round Out Lines",
        [],
        None,
        "{a: {id: the outline of a pattern piece or an open path, at: [x, y] pt on it}, b: the same (another part of the same outline or path, or another open path), way?: \"auto\" (default)|\"along\" (one goes on where the other ends)|\"between\" (they run beside each other), roundness?: 0 (near the old lines) to 100 (as round as can be)=50, only for \"along\"} puts one rounded line in place of the two lines at those places (from corner to corner). Along: a smooth curve from the outer end of the one to the outer end of the other, with the directions they have there, without the kink, step, gap or overlap between them; in an outline what lies between them goes and the piece stays closed. Between: the line exactly in the middle of both. Of two paths the second goes. One undo step → {id: the path, was: [cm, cm], length: cm, way}",
        has_doc,
        run
    )]
}

fn picked(s: &Session, p: &Value, key: &str) -> Result<Picked> {
    let one = p.get(key).ok_or_else(|| bad(COMMAND, format!("`{key}` must be {{id, at}}")))?;
    let id = id_param(one, "id").ok_or_else(|| bad(COMMAND, format!("`{key}` must have the `id` of a path")))?;
    let d = &s.doc()?.doc;
    d.node(id).ok_or(EngineError::NoNode(id))?;
    if !d.is_editable(id) {
        return Err(bad(COMMAND, "the line is locked or hidden"));
    }
    Ok(Picked { id, at: point(one, "at", COMMAND)? })
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let (a, b) = (picked(s, p, "a")?, picked(s, p, "b")?);
    let way = str_param(p, "way").unwrap_or(WAYS[0]);
    if !WAYS.contains(&way) {
        return Err(bad(COMMAND, "`way` must be \"auto\", \"along\" or \"between\""));
    }
    let roundness = number_or(p, "roundness", ROUNDNESS, COMMAND)?;
    if !(0.0..=100.0).contains(&roundness) {
        return Err(bad(COMMAND, "`roundness` must be from 0 to 100"));
    }
    let d = &s.doc()?.doc;
    let made = make(d, a, b, way_named(way), roundness).map_err(|e| bad(COMMAND, e))?;
    let found = bridge::piece_of(d, made.path).filter(|f| f.outline == made.path);
    let line = &made.smoothed.line;
    s.edit("Round Out Lines", |d, sel| {
        set_geometry(d, made.path, PathData::single(subpath_of(line)))?;
        if sel.contains(made.path) {
            sel.select_path_whole(made.path);
        }
        if let Some(found) = &found {
            let old = &found.piece.outline;
            match &found.given {
                Some(given) => {
                    let given = keep::by_segment((old, given), line, &made.smoothed.from);
                    allowance::renew(d, found.outline, found.cutting, line, &given)?;
                }
                None => marks::renew(d, found.outline, line, None)?,
            }
        }
        if let Some(gone) = made.gone {
            d.remove(gone)?;
            sel.prune(d);
        }
        Ok(())
    })?;
    let done = &made.smoothed;
    let mut out = json!({ "id": made.path.0, "was": done.before, "length": done.after, "way": name_of(done.way) });
    if found.is_some() {
        allowance::warn(s, made.path, &mut out);
    }
    Ok(out)
}
