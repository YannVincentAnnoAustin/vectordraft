//! Rounding corners of a piece.

use craft_geom::kurbo::ParamCurve;
use craft_geom::{PathData, Point};
use schnitt_kern::allowance::keep;
use schnitt_kern::seam::{self, RoundError};
use schnitt_kern::{Line, measure};
use serde_json::{Value, json};
use vectorcraft_tools::schnitt::bridge::{PT_PER_CM, subpath_of, to_cm};

use super::super::draw2::set_geometry;
use super::super::{CommandSpec, bad, cmd, finite_numbers, has_doc, number_or};
use super::{allowance, marks, piece};
use crate::{Result, Session};

const COMMAND: &str = "schnitt.round";
/// How far a corner may be from the place that names it (cm).
const NEAR: f64 = 3.0 / PT_PER_CM;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "schnitt.round",
        "Round Corners",
        [],
        None,
        "{id: the outline of a pattern piece, corners: [[x, y] pt…], corners of it, reach?: cm=3 (how far before and behind the corner the curve begins and ends; half of the way to the next corner at most)} puts a smooth curve in place of each corner → {id, was: cm around the piece before, length: cm now}",
        has_doc,
        run
    )]
}

/// For each segment of `new`, the one of `old` that it lies on; a new curve belongs to the segment before it.
fn origins(new: &Line, old: &Line) -> Vec<usize> {
    let of = |c: craft_geom::kurbo::CubicBez| {
        let places = [0.3, 0.5, 0.7].map(|t| old.nearest(c.eval(t)).filter(|n| n.distance < 1e-4));
        places.iter().all(Option::is_some).then_some(places[1]).flatten().map(|n| n.seg)
    };
    let mut from: Vec<Option<usize>> = new.iter_segments().map(of).collect();
    let mut before = from.iter().rev().find_map(|f| *f);
    for f in &mut from {
        *f = f.or(before);
        before = *f;
    }
    from.into_iter().map(|f| f.unwrap_or(usize::MAX)).collect()
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let found = piece(s, p, COMMAND)?;
    if !s.doc()?.doc.is_editable(found.outline) {
        return Err(bad(COMMAND, "the piece is locked or hidden"));
    }
    let corners: Option<Vec<Point>> = p
        .get("corners")
        .and_then(Value::as_array)
        .and_then(|all| all.iter().map(|v| finite_numbers::<2>(v).map(|[x, y]| to_cm(Point::new(x, y)))).collect());
    let corners = corners.filter(|c| !c.is_empty()).ok_or_else(|| bad(COMMAND, "`corners` must be points [x, y]"))?;
    let reach = number_or(p, "reach", 3.0, COMMAND)?;
    let old = &found.piece.outline;
    let mut line = old.clone();
    for corner in corners {
        let near = line.nodes.iter().enumerate().map(|(i, n)| (i, n.p.distance(corner))).filter(|(_, d)| *d < NEAR);
        let i = near.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i).ok_or_else(|| bad(COMMAND, RoundError::NoCorner.to_string()))?;
        line = seam::round(&line, i, reach).map_err(|e| bad(COMMAND, e.to_string()))?;
    }
    s.edit("Round Corners", |d, sel| {
        set_geometry(d, found.outline, PathData::single(subpath_of(&line)))?;
        if sel.contains(found.outline) {
            sel.select_path_whole(found.outline);
        }
        match &found.given {
            Some(given) => {
                let given = keep::by_segment((old, given), &line, &origins(&line, old));
                allowance::renew(d, found.outline, found.cutting, &line, &given)?;
            }
            None => marks::renew(d, found.outline, &line, None)?,
        }
        Ok(())
    })?;
    let mut out = json!({ "id": found.outline.0, "was": measure::length(old), "length": measure::length(&line) });
    allowance::warn(s, found.outline, &mut out);
    Ok(out)
}
