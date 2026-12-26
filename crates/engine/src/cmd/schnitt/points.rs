//! Points on the lines: setting one that divides a line, changing its kind, and bending a line at one
//! that only shapes it.

use craft_geom::{PathData, Point};
use schnitt_kern::Line;
use schnitt_kern::allowance::keep;
use schnitt_kern::measure::{bends, is_corner, length};
use schnitt_kern::points::{between, divided, place_from, toggled};
use serde_json::{Value, json};
use vectorcraft_doc::NodeId;
use vectorcraft_tools::schnitt::bridge::{self, PT_PER_CM, as_read, subpath_of, to_cm, to_pt};
use vectorcraft_tools::schnitt::curve::{COMMAND as CURVE, Grip, bend};
use vectorcraft_tools::schnitt::point::COMMAND as SET;
use vectorcraft_tools::schnitt::points::{KIND_COMMAND as KIND, lines_of};

use super::super::{CommandSpec, bad, cmd, finite_numbers, has_doc, id_param, number_or, str_param};
use super::{allowance, marks, point, set_geometry};
use crate::{EngineError, Result, Session};

/// How far off its line or point a place may be (pt).
const REACH: f64 = 0.5;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "schnitt.point",
            "Set Point",
            [],
            None,
            "{id: a path (the outline of a pattern piece or any line), at: [x, y] pt on it, distance?: cm along the line from the corner to the point (without it the point goes to `at`), from?: [x, y] pt, that corner (one of the two that `at` lies between; the nearer one by default)} puts a point on the line that divides it as a corner does: one seam ends there and the next begins. The line keeps its shape, and seam allowances run on as they are. One undo step → {id, at: [x, y] pt, distances: [cm, cm] (to the corners before and after)}",
            has_doc,
            set
        ),
        cmd!(
            "schnitt.pointKind",
            "Change Point Kind",
            [],
            None,
            "{id: a path, at: [x, y] pt, one of its points} makes a point that divides its line one that only shapes the curve, or the other way round. The line keeps its shape and runs through a point that shapes it: such a point shows and moves with the Curve tool only. A sharp corner and the ends of a line stay as they are. One undo step → {id, at, divides}",
            has_doc,
            kind
        ),
        cmd!(
            "schnitt.curve",
            "Bend Line",
            [],
            None,
            "{id: a path, at: [x, y] pt, one of its points, to: [x, y] pt, handle?: \"in\"|\"out\"} moves a point that only shapes the line, with its handles, or with `handle` the handle before or after any point; where the line runs through that point without a corner, the other handle turns along. One undo step → {id, was: cm, length: cm (of the whole line)}",
            has_doc,
            curve
        ),
    ]
}

/// A part of a path that is to change.
struct Part {
    id: NodeId,
    all: Vec<Line>,
    part: usize,
    at: Point,
}

impl Part {
    fn line(&self) -> Result<&Line> {
        self.all.get(self.part).ok_or(EngineError::NoNode(self.id))
    }

    /// The point that is at the place that was named, preferably one that `fits`.
    fn point(&self, c: &str, fits: impl Fn(&Line, usize) -> bool) -> Result<usize> {
        let line = self.line()?;
        let near = |i: &usize| line.nodes.get(*i).is_some_and(|n| n.p.distance(self.at) * PT_PER_CM <= REACH);
        let all: Vec<usize> = (0..line.nodes.len()).filter(near).collect();
        let found = all.iter().find(|i| fits(line, **i)).or_else(|| all.first());
        found.copied().ok_or_else(|| bad(c, "There is no point here"))
    }
}

fn part(s: &Session, p: &Value, c: &str) -> Result<Part> {
    let id = id_param(p, "id").ok_or_else(|| bad(c, "`id` must be a path"))?;
    let at = to_cm(point(p, "at", c)?);
    let d = &s.doc()?.doc;
    let n = d.node(id).ok_or(EngineError::NoNode(id))?;
    if !d.is_editable(id) {
        return Err(bad(c, "the line is locked or hidden"));
    }
    let all = lines_of(n).ok_or_else(|| bad(c, "`id` must be a line: no cutting line, mark or guide"))?;
    let far = all.iter().enumerate().filter_map(|(i, l)| l.nearest(at).map(|n| (n.distance, i)));
    let nearest = far.min_by(|a, b| a.0.total_cmp(&b.0)).filter(|n| n.0 * PT_PER_CM <= REACH);
    let (_, part) = nearest.ok_or_else(|| bad(c, "`at` is not on the line"))?;
    Ok(Part { id, all, part, at })
}

/// Put `new` in place of the line. `from` tells which segment of the old line each of its segments comes from:
/// the seams keep what they are given.
fn write(s: &mut Session, name: &'static str, part: &Part, new: &Line, from: &[usize], out: &mut Value) -> Result<()> {
    let found = bridge::piece_of(&s.doc()?.doc, part.id).filter(|f| f.outline == part.id);
    let paths = part.all.iter().enumerate().map(|(i, l)| subpath_of(if i == part.part { new } else { l })).collect();
    s.edit(name, |d, sel| {
        set_geometry(d, part.id, PathData::new(paths))?;
        if sel.contains(part.id) {
            sel.select_path_whole(part.id);
        }
        if let Some(f) = &found {
            match &f.given {
                Some(given) => {
                    let given = keep::by_segment((&f.piece.outline, given), new, from);
                    allowance::renew(d, f.outline, f.cutting, new, &given)?;
                }
                None => marks::renew(d, f.outline, new, None)?,
            }
        }
        Ok(())
    })?;
    if found.is_some() {
        allowance::warn(s, part.id, out);
    }
    Ok(())
}

fn set(s: &mut Session, p: &Value) -> Result<Value> {
    let part = part(s, p, SET)?;
    let line = part.line()?;
    let fail = |e: schnitt_kern::points::PointError| bad(SET, e.to_string());
    let mut place = line.nearest(part.at).ok_or_else(|| bad(SET, "`at` is not on the line"))?;
    if p.get("distance").is_some_and(|v| !v.is_null()) {
        let cm = number_or(p, "distance", 0.0, SET)?;
        let b = between(line, &place).ok_or_else(|| bad(SET, "`at` is not on the line"))?;
        let k = match p.get("from").filter(|v| !v.is_null()) {
            None => b.nearer(),
            Some(v) => {
                let [x, y] = finite_numbers(v).ok_or_else(|| bad(SET, "`from` must be a point [x, y]"))?;
                let from = to_cm(Point::new(x, y));
                let is = |k: &usize| b.corners.get(*k).and_then(|i| line.nodes.get(*i)).is_some_and(|n| n.p.distance(from) * PT_PER_CM <= REACH);
                let both = [b.nearer(), 1 - b.nearer()];
                both.into_iter().find(is).ok_or_else(|| bad(SET, "`from` is not a corner beside `at`"))?
            }
        };
        place = place_from(line, b.corners.get(k).copied().unwrap_or(0), k == 0, cm).map_err(fail)?;
    }
    let (new, i) = divided(line, &place).map_err(fail)?;
    if new.nodes.len() == line.nodes.len() && is_corner(line, i) {
        return Err(bad(SET, "There is a corner point here already"));
    }
    let count = line.segments();
    let from: Vec<usize> = if new.nodes.len() > line.nodes.len() { (0..=place.seg).chain(place.seg..count).collect() } else { (0..count).collect() };
    let beside = |back: bool| {
        let all = schnitt_kern::measure::seams(&new);
        all.iter().find(|s| if back { s.to == i } else { s.from == i }).map(|s| s.length)
    };
    let at = new.nodes.get(i).map(|n| to_pt(n.p)).unwrap_or_default();
    let mut out = json!({ "id": part.id.0, "at": [at.x, at.y], "distances": [beside(true), beside(false)] });
    write(s, "Set Point", &part, &new, &from, &mut out)?;
    Ok(out)
}

fn kind(s: &mut Session, p: &Value) -> Result<Value> {
    let part = part(s, p, KIND)?;
    let line = part.line()?;
    let i = part.point(KIND, |l, i| !bends(l, i))?;
    let new = toggled(line, i).map_err(|e| bad(KIND, e.to_string()))?;
    let at = line.nodes.get(i).map(|n| to_pt(n.p)).unwrap_or_default();
    let mut out = json!({ "id": part.id.0, "at": [at.x, at.y], "divides": is_corner(&new, i) });
    write(s, "Change Point Kind", &part, &new, &(0..line.segments()).collect::<Vec<_>>(), &mut out)?;
    Ok(out)
}

fn curve(s: &mut Session, p: &Value) -> Result<Value> {
    let part = part(s, p, CURVE)?;
    let line = part.line()?;
    let grip = match str_param(p, "handle") {
        None => Grip::Point,
        Some(name) => Grip::named(name).ok_or_else(|| bad(CURVE, "`handle` must be \"in\" or \"out\""))?,
    };
    let i = part.point(CURVE, |l, i| grip != Grip::Point || !is_corner(l, i))?;
    let new = bend(line, i, grip, to_cm(point(p, "to", CURVE)?)).map_err(|e| bad(CURVE, e))?;
    // As it is read back: a point that comes to lie on another one is one with it.
    let read = as_read(&new);
    if read.nodes.len() != new.nodes.len() {
        return Err(bad(CURVE, "The point would lie on the one beside it"));
    }
    let mut out = json!({ "id": part.id.0, "was": length(line), "length": length(&new) });
    write(s, "Bend Line", &part, &new, &(0..line.segments()).collect::<Vec<_>>(), &mut out)?;
    Ok(out)
}
