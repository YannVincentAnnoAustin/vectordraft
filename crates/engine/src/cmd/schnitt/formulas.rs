//! Basic blocks that hang on formulas, worked out with a file of measures (`.smis` or `.xlsx`) and
//! drawn on the page as the independent ones are. `schnitt.macroPreview` tells what the block asks
//! for and what would come out; nothing of the document changes.

use schnitt_kern::Line;
use schnitt_kern::block::{self, Block};
use schnitt_kern::recipe::measures::Measure;
use schnitt_kern::recipe::{Measures, Recipe, RecipeError, Solved};
use serde_json::{Value, json};

use super::super::fileio::read_file_head;
use super::super::{CommandSpec, always, bad, cmd, str_param, switch_or};
use crate::{Result, Session};

const MACRO: &str = "schnitt.macro";
const PREVIEW: &str = "schnitt.macroPreview";
/// The largest files that are read (bytes).
const MOST_PATTERN: usize = 32 << 20;
const MOST_TABLE: usize = 20 << 20;
/// No value given by hand is larger (cm, or as the file counts).
const LARGEST_VALUE: f64 = 10_000.0;
/// So many of the things that could not be worked out are named in an error.
const NAMED: usize = 8;
/// How near the preview's straight stretches come to the curves (cm).
const NEAR: f64 = 0.05;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            query "schnitt.macroPreview",
            "Preview Basic Block from Measures",
            [],
            None,
            "{…the params as schnitt.macro} works the block out and changes nothing → {parametric, block: its number, blocks: [{index, name, empty}], linkedMeasures: the measure file the pattern names, or null, needs: [{name, fullName, value: cm or null, changed, substitute: the pattern has a value of its own, from: [measures it is worked out from: a change of them does not change it]}], variables: [{name, description, value, start: what the file has, changed}] the file's own numbers its blocks use, such as eases, missing: [{name, fullName, why}], replaced: [{name, fullName, value: cm the pattern took instead, or null}], doubts: [{name, fullName, empty: [names]}], unsolved: [{block, object, why}], measuresError: why the measures could not be read, or null, ready: whether it can be inserted, width, height: cm of all pieces together, sizes: [{name, width, height: cm}], drawing: {lines: [{points: [[x, y] cm], dashed}], pieces: [{name, outline: [[x, y] cm], inner: [{points, dashed}]}]}}",
            always,
            |_, p| preview(p, PREVIEW)
        ),
        cmd!(
            "schnitt.macro",
            "Insert Basic Block from Measures",
            [],
            None,
            "{path: a pattern file (.sm2d) | data: its text, measures?: path of a table of measures (.xlsx or .smis) | measuresData?: its bytes as base64, measuresName?: the file name of measuresData (not needed when the block hangs on no formula), values?: {name: cm} (measures the block asks for, changed for this one time; 0: not given), variables?: {name: number} (other values for the file's own numbers, as schnitt.macroPreview lists them, for this one time), block?: index=0, preview?: true (only tells what would come out, as schnitt.macroPreview does), names?, pieces?: as schnitt.insertBlock} works the draft block out and draws it as schnitt.insertBlock does, in one undo step. Nothing is inserted when a measure is missing or something cannot be worked out → the result of schnitt.insertBlock with {replaced, doubts}",
            always,
            run
        ),
    ]
}

/// What the files and params say, worked out as far as it goes.
struct Worked {
    recipe: Recipe,
    index: usize,
    blocks: Vec<Block>,
    measures: Option<Measures>,
    /// Why the measures could not be read.
    table_error: Option<String>,
    changed: Vec<(String, f64)>,
    /// The file's own numbers changed by hand.
    set: Vec<(String, f64)>,
    solved: Option<std::result::Result<Solved, RecipeError>>,
}

/// The bytes of the file at `path`, refused when it is larger than `most`.
fn read(path: &str, most: usize, c: &str) -> Result<Vec<u8>> {
    let bytes = read_file_head(path, most + 1)?;
    if bytes.len() > most {
        return Err(bad(c, "the file is too large"));
    }
    Ok(bytes)
}

fn pattern(p: &Value, c: &str) -> Result<String> {
    let text = match (str_param(p, "path"), str_param(p, "data")) {
        (Some(path), _) => String::from_utf8(read(path, MOST_PATTERN, c)?).map_err(|_| bad(c, "This is not a pattern file"))?,
        (None, Some(data)) => data.to_owned(),
        _ => return Err(bad(c, "`path` must be a pattern file")),
    };
    Ok(text.trim_start_matches('\u{feff}').to_owned())
}

/// The table of measures `p` names, if it names one. Why a file is no table comes back as its
/// message, so that the block's needs can be told all the same.
fn table(p: &Value, c: &str) -> Result<Option<std::result::Result<Measures, String>>> {
    let (bytes, name) = match (str_param(p, "measures"), str_param(p, "measuresData")) {
        (Some(path), _) => (read(path, MOST_TABLE, c), path),
        (None, Some(data)) => {
            let bytes = vectorcraft_format::base64_decode(data).ok_or_else(|| bad(c, "`measuresData` is not base64"));
            (bytes, str_param(p, "measuresName").unwrap_or_default())
        }
        _ => return Ok(None),
    };
    Ok(Some(Measures::read(&bytes?, name).map_err(|e| e.to_string())))
}

/// The numbers `p` has under `key` by their names, without the `sign` a formula puts before them.
/// `like` says what they should be.
fn numbers(p: &Value, (key, sign): (&str, char), like: &str, c: &str) -> Result<Vec<(String, f64)>> {
    let wrong = || bad(c, format!("`{key}` must be {like}"));
    let all = match p.get(key) {
        None | Some(Value::Null) => return Ok(vec![]),
        Some(v) => v.as_object().ok_or_else(wrong)?,
    };
    all.iter()
        .map(|(name, v)| {
            let v = v.as_f64().filter(|v| v.is_finite() && v.abs() <= LARGEST_VALUE).ok_or_else(wrong)?;
            Ok((name.trim_start_matches(sign).to_owned(), v))
        })
        .collect()
}

/// Write the values changed by hand into the table. They count as entered, not worked out.
fn change(measures: &mut Measures, changed: &[(String, f64)]) {
    for (name, cm) in changed {
        let value = Some(cm / measures.scale);
        measures.troubles.retain(|(n, _)| n != name);
        match measures.list.iter_mut().find(|m| m.name == *name) {
            Some(m) => {
                m.value = value;
                m.from.clear();
            }
            None => measures.list.push(Measure { name: name.clone(), value, ..Measure::default() }),
        }
    }
}

fn work(p: &Value, c: &str) -> Result<Worked> {
    let index = match p.get("block") {
        None | Some(Value::Null) => 0,
        Some(v) => v.as_u64().and_then(|i| usize::try_from(i).ok()).ok_or_else(|| bad(c, "`block` must be the number of a draft block"))?,
    };
    let text = pattern(p, c)?;
    let mut recipe = Recipe::read(&text).map_err(|e| bad(c, e.to_string()))?;
    if index >= recipe.blocks.len() {
        return Err(bad(c, "the file has no such draft block"));
    }
    let set = numbers(p, ("variables", '#'), "numbers by their names, such as {\"Ease\": 2}", c)?;
    recipe.set(&set).map_err(|e| bad(c, e.to_string()))?;
    let changed = numbers(p, ("values", '@'), "measures with their values in cm, such as {\"Bu\": 92}", c)?;
    // One the block does not ask for may be what the table works others out from, which a value given
    // here does not reach.
    if let Some((name, _)) = changed.iter().find(|(name, _)| recipe.needs().iter().all(|n| n.name != *name)) {
        return Err(bad(c, format!("The basic block does not ask for the measure {name}")));
    }
    let mut out = Worked { recipe, index, blocks: vec![], measures: None, table_error: None, changed, set, solved: None };
    if !out.recipe.is_parametric() {
        // Made independent already: it needs no measures.
        out.blocks = block::read(&text).map_err(|e| bad(c, e.to_string()))?;
        return Ok(out);
    }
    match table(p, c)? {
        None => {}
        Some(Err(why)) => out.table_error = Some(why),
        Some(Ok(mut measures)) => {
            change(&mut measures, &out.changed);
            let solved = out.recipe.solve(&measures);
            if let Ok(s) = &solved {
                out.blocks.clone_from(&s.blocks);
            }
            out.measures = Some(measures);
            out.solved = Some(solved);
        }
    }
    Ok(out)
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    if switch_or(p, "preview", false, MACRO)? {
        return preview(p, MACRO);
    }
    let names = switch_or(p, "names", true, MACRO)?;
    let with_pieces = switch_or(p, "pieces", true, MACRO)?;
    let mut worked = work(p, MACRO)?;
    if let Some(why) = &worked.table_error {
        return Err(bad(MACRO, why.clone()));
    }
    let (mut replaced, mut doubts) = (json!([]), json!([]));
    match &worked.solved {
        Some(Err(e)) => return Err(bad(MACRO, e.to_string())),
        Some(Ok(solved)) => {
            if !solved.unsolved.is_empty() {
                let named: Vec<String> = solved.unsolved.iter().take(NAMED).map(|u| format!("{} ({})", u.object, u.fault)).collect();
                let more = if solved.unsolved.len() > NAMED { " …" } else { "" };
                return Err(bad(MACRO, format!("These parts of the basic block could not be worked out: {}{more}", named.join(", "))));
            }
            replaced = told_replaced(solved);
            doubts = told_doubts(solved);
        }
        None if worked.recipe.is_parametric() => return Err(bad(MACRO, "This basic block needs a file of measures")),
        None => {}
    }
    let block = worked.blocks.swap_remove(worked.index);
    if block.dependent > 0 {
        return Err(bad(MACRO, "Some objects of this draft block could not be worked out"));
    }
    let mut out = super::block::place(s, block, names, with_pieces, MACRO)?;
    out["replaced"] = replaced;
    out["doubts"] = doubts;
    Ok(out)
}

fn told_replaced(solved: &Solved) -> Value {
    solved.replaced.iter().map(|r| json!({ "name": r.name, "fullName": r.full_name, "value": r.value })).collect()
}

fn told_doubts(solved: &Solved) -> Value {
    solved.doubts.iter().map(|d| json!({ "name": d.name, "fullName": d.full_name, "empty": d.empty })).collect()
}

fn points(line: &Line) -> Vec<[f64; 2]> {
    let mut out = vec![];
    craft_geom::kurbo::flatten(line.to_path(), NEAR, |e| match e {
        craft_geom::kurbo::PathEl::MoveTo(p) | craft_geom::kurbo::PathEl::LineTo(p) => out.push([p.x, p.y]),
        craft_geom::kurbo::PathEl::ClosePath => out.extend(out.first().copied()),
        _ => {}
    });
    out
}

fn stroke(line: &Line, dashed: bool) -> Value {
    json!({ "points": points(line), "dashed": dashed })
}

fn preview(p: &Value, c: &str) -> Result<Value> {
    let mut w = work(p, c)?;
    let parametric = w.recipe.is_parametric();
    let measures = w.measures.as_ref();
    let cm = |name: &str| measures.and_then(|m| m.get(name).and_then(|x| x.value).map(|v| v * m.scale));
    let full = |name: &str| measures.and_then(|m| m.get(name)).map(|m| m.full_name.clone()).unwrap_or_default();
    let changed = |name: &str| w.changed.iter().find(|c| c.0 == name).map(|c| c.1);
    // What the table works a measure out from, or in a sheet the body measure of a construction one.
    let from = |name: &str| {
        let mut from = measures.and_then(|m| m.get(name)).map(|m| m.from.clone()).unwrap_or_default();
        from.extend(name.strip_prefix("Konstr_").map(str::to_owned));
        from
    };
    let need = |n: &schnitt_kern::recipe::Need| {
        let value = changed(&n.name).or_else(|| cm(&n.name));
        json!({ "name": n.name, "fullName": full(&n.name), "value": value, "changed": changed(&n.name).is_some(), "substitute": n.substitute, "from": from(&n.name) })
    };
    let needs: Vec<Value> = w.recipe.needs().iter().map(need).collect();
    let own = |o: &schnitt_kern::recipe::Own| {
        let set = w.set.iter().rev().find(|s| s.0 == o.name).map(|s| s.1);
        json!({ "name": o.name, "description": o.description, "value": set.unwrap_or(o.value), "start": o.value, "changed": set.is_some() })
    };
    let variables: Vec<Value> = w.recipe.own_values().iter().map(own).collect();
    let (mut missing, mut replaced, mut doubts, mut unsolved) = (json!([]), json!([]), json!([]), vec![]);
    match &w.solved {
        Some(Err(RecipeError::Missing(all))) => {
            let one = |m: &schnitt_kern::recipe::Missing| json!({ "name": m.name, "fullName": m.full_name, "why": m.why.as_ref().map(ToString::to_string) });
            missing = all.iter().map(one).collect();
        }
        Some(Err(e)) => return Err(bad(c, e.to_string())),
        Some(Ok(solved)) => {
            replaced = told_replaced(solved);
            doubts = told_doubts(solved);
            unsolved = solved.unsolved.iter().map(|u| json!({ "block": u.block, "object": u.object, "why": u.fault.to_string() })).collect();
        }
        None => {}
    }
    // Independent files tell which blocks have nothing in them; formulas do so only once worked out.
    let blocks: Vec<Value> = w
        .recipe
        .blocks
        .iter()
        .enumerate()
        .map(|(index, name)| {
            let empty = w.blocks.get(index).is_some_and(|b| b.lines.is_empty() && b.dependent == 0);
            json!({ "index": index, "name": name, "empty": empty })
        })
        .collect();
    let mut out = json!({
        "parametric": parametric,
        "block": w.index,
        "blocks": blocks,
        "linkedMeasures": w.recipe.measures,
        "needs": needs,
        "variables": variables,
        "missing": missing,
        "replaced": replaced,
        "doubts": doubts,
        "unsolved": unsolved,
        "measuresError": w.table_error,
        "ready": false,
        "width": null,
        "height": null,
        "sizes": [],
        "drawing": { "lines": [], "pieces": [] },
    });
    if w.index >= w.blocks.len() {
        return Ok(out);
    }
    let mut block = w.blocks.swap_remove(w.index);
    block.tidy();
    let Some(bounds) = block.bounds() else { return Ok(out) };
    // All pieces together, or the draft when the file takes none from it.
    let pieces = block.pieces.iter().map(|p| craft_geom::Shape::bounding_box(&p.outline.to_path())).reduce(|a, b| a.union(b));
    let all = pieces.unwrap_or(bounds);
    let size = |p: &block::Cutout| {
        let r = craft_geom::Shape::bounding_box(&p.outline.to_path());
        json!({ "name": p.name, "width": r.width(), "height": r.height() })
    };
    let piece = |p: &block::Cutout| {
        let inner: Vec<Value> = p.inner.iter().map(|i| stroke(&i.line, i.dashed)).collect();
        json!({ "name": p.name, "outline": points(&p.outline), "inner": inner })
    };
    out["ready"] = json!(block.dependent == 0 && out["unsolved"].as_array().is_some_and(Vec::is_empty));
    out["width"] = json!(all.width());
    out["height"] = json!(all.height());
    out["sizes"] = block.pieces.iter().map(size).collect();
    out["drawing"] = json!({
        "lines": block.lines.iter().map(|l| stroke(&l.line, l.dashed)).collect::<Vec<_>>(),
        "pieces": block.pieces.iter().map(piece).collect::<Vec<_>>(),
    });
    Ok(out)
}
