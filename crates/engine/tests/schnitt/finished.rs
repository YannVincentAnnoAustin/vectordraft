//! What needs finished pieces takes the newest state of each in a pattern kept in steps, and nothing that goes out
//! holds a former shape.

use std::collections::BTreeSet;
use std::sync::Arc;

use super::*;
use vectorcraft_doc::Document;
use vectorcraft_engine::cmd::fileio::encode_with_warnings;
use vectorcraft_tools::schnitt::{bridge, steps};

/// The test piece and a square beside it, both changed three times with steps on: turned, a corner of the
/// piece rounded, turned again.
fn changed() -> (Sheet, NodeId) {
    let mut t = sheet();
    let far = cm(60.0, 0.0);
    let side = 8.0 * PT_PER_CM;
    let r = t.run("shape.rectangle", json!({ "x": far.x, "y": far.y, "width": side, "height": side }));
    let square = NodeId(r["id"].as_u64().unwrap());
    let st = t.s.doc_mut().unwrap();
    Arc::make_mut(&mut st.doc).node_mut(square).unwrap().name = Some("Beleg".into());
    t.run("select.none", json!({}));
    t.s.steps_by_default = true;
    t.turn("percent", 100.0);
    let p = to_pt(outline(&t, t.outline).nodes[0].p);
    t.run("schnitt.round", json!({ "id": t.outline.0, "corners": [[p.x, p.y]], "reach": 2.0 }));
    let q = to_pt(outline(&t, square).nodes[0].p);
    t.run("schnitt.round", json!({ "id": square.0, "corners": [[q.x, q.y]], "reach": 1.0 }));
    t.run("select.none", json!({}));
    assert_eq!(list(&mut t).len(), 4, "three changes");
    (t, square)
}

fn list(t: &mut Sheet) -> Vec<Value> {
    t.run("schnitt.steps", json!({}))["steps"].as_array().unwrap().clone()
}

fn outline(t: &Sheet, id: NodeId) -> schnitt_kern::Line {
    bridge::piece_of(&t.doc(), id).unwrap().piece.outline
}

fn lengths(line: &schnitt_kern::Line) -> Vec<f64> {
    let mut all: Vec<f64> = schnitt_kern::measure::seams(line).iter().map(|s| s.length).collect();
    all.sort_by(f64::total_cmp);
    all
}

fn same(a: &[f64], b: &[f64]) {
    assert_eq!(a.len(), b.len(), "{a:?} {b:?}");
    a.iter().zip(b).for_each(|(a, b)| near(*a, *b, 1e-6));
}

/// The outlines of the copies on the sheets.
fn laid(d: &Document) -> Vec<NodeId> {
    let mut all = bridge::outlines(d, None);
    all.retain(|id| d.ancestry(*id).unwrap().iter().any(|i| bridge::data(d.node(*i).unwrap(), bridge::LAID).is_some()));
    all
}

/// The seam lengths of every outline in `ids`, each set sorted.
fn all_lengths(t: &Sheet, ids: &[NodeId]) -> Vec<Vec<f64>> {
    let mut all: Vec<Vec<f64>> = ids.iter().map(|id| lengths(&outline(t, *id))).collect();
    all.sort_by(|a, b| a.iter().sum::<f64>().total_cmp(&b.iter().sum()));
    all
}

fn assert_newest_on_the_sheets(t: &Sheet, square: NodeId) {
    let copies = laid(&t.doc());
    assert_eq!(copies.len(), 2, "each piece once");
    for (a, b) in all_lengths(t, &copies).iter().zip(&all_lengths(t, &[t.outline, square])) {
        same(a, b);
    }
}

#[test]
fn each_piece_lies_on_the_sheet_once_in_its_newest_state() {
    let (mut t, square) = changed();
    let out = t.run("schnitt.layout", json!({ "sheet": "A0" }));
    assert_eq!(out["pieces"], 2, "{out}");
    assert_eq!(out["elsewhere"], json!([]), "old states are not missing");
    assert_newest_on_the_sheets(&t, square);
    // The copies belong to no step, have no former shape and no newer state.
    let d = t.doc();
    for id in laid(&d) {
        let root = *d.ancestry(id).unwrap().iter().find(|i| bridge::data(d.node(**i).unwrap(), bridge::LAID).is_some()).unwrap();
        d.node(root).unwrap().walk(&mut |n| {
            assert!(!n.is_former_shape() && bridge::data(n, steps::STEP).is_none() && bridge::data(n, steps::REPLACED).is_none(), "{n:?}");
        });
    }
    let all = list(&mut t);
    assert_eq!(all.len(), 4, "the sheet is no step");
    let inside: usize = all.iter().map(|s| s["pieces"].as_array().unwrap().len()).sum();
    assert_eq!(inside, 5, "no copy is counted in a step: {all:?}");
    // Laid out again it takes the place of the first time, still once each.
    t.run("schnitt.layout", json!({ "sheet": "A0" }));
    assert_newest_on_the_sheets(&t, square);
}

#[test]
fn a_hidden_step_does_not_count_and_a_chosen_step_does() {
    let (mut t, square) = changed();
    let all = list(&mut t);
    // The last step holds the square's newest state; without it the one before counts.
    t.run("schnitt.stepSet", json!({ "step": all[3]["index"], "hidden": true }));
    let out = t.run("schnitt.layout", json!({ "sheet": "A0" }));
    assert_eq!(out["pieces"], 2, "{out}");
    let d = t.doc();
    let old = bridge::outlines(&d, None).into_iter().find(|id| steps::replaced_by(&d, *id) == Some(square)).unwrap();
    for (a, b) in all_lengths(&t, &laid(&d)).iter().zip(&all_lengths(&t, &[t.outline, old])) {
        same(a, b);
    }
    t.run("schnitt.stepSet", json!({ "step": all[3]["index"], "hidden": false }));
    // A step that is chosen gives what is in it, an old state among it, also when another piece is selected.
    t.run("select.set", json!({ "ids": [square.0] }));
    let out = t.run("schnitt.layout", json!({ "sheet": "A0", "step": all[0]["index"] }));
    assert_eq!(out["pieces"], 1, "{out}");
    assert_eq!(out["elsewhere"].as_array().unwrap().len(), 2, "{out}");
    let first = all[0]["pieces"][0]["outline"].as_u64().unwrap();
    same(&all_lengths(&t, &laid(&t.doc())).concat(), &lengths(&outline(&t, NodeId(first))));
    assert!(t.s.execute("schnitt.layout", &json!({ "step": 999 })).is_err());
}

#[test]
fn the_parts_list_the_cloth_and_the_dxf_count_each_piece_once() {
    let (mut t, square) = changed();
    let now = [t.outline, square].map(|id| schnitt_kern::measure::length(&outline(&t, id)));
    let dxf = t.run("schnitt.dxf", json!({}));
    let pieces = dxf["pieces"].as_array().unwrap();
    assert_eq!(pieces.len(), 2, "{dxf}");
    for length in now {
        assert!(pieces.iter().any(|p| (p["seam"].as_f64().unwrap() - length).abs() < 1e-6), "{pieces:?} {now:?}");
    }
    assert_eq!(dxf["warnings"].as_array().unwrap().iter().filter(|w| w.as_str().unwrap().contains("another")).count(), 0);
    assert_eq!(t.run("schnitt.cloth", json!({}))["pieces"].as_array().unwrap().len(), 2);
    assert_eq!(t.run("schnitt.partsList", json!({}))["pieces"].as_array().unwrap().len(), 2);
    let first = list(&mut t)[0]["index"].clone();
    assert_eq!(t.run("schnitt.dxf", json!({ "step": first }))["pieces"].as_array().unwrap().len(), 1);
}

#[test]
fn the_collection_has_a_picture_for_each_step_in_order() {
    let (mut t, _) = changed();
    let all = list(&mut t);
    t.run("schnitt.stepSet", json!({ "step": all[1]["index"], "name": "Abnäher zu" }));
    let first = all[0]["name"].clone();
    let out = t.run("schnitt.collection", json!({}));
    assert_eq!(out["steps"], json!([first, "Abnäher zu", all[2]["name"], all[3]["name"]]), "{}", out["empty"]);
    let svg = out["data"].as_str().unwrap();
    assert!(!svg.contains("dasharray") && !svg.contains("Vorher"), "no former shape");
    let xml = roxmltree::Document::parse(svg).unwrap();
    let groups: Vec<_> = xml.root_element().children().filter(|n| n.has_tag_name("g")).collect();
    assert_eq!(groups.len(), 4);
    // Each picture draws the paths of its step and no more: every state is in one picture only.
    let d = t.doc();
    for (g, (index, _)) in groups.iter().zip(steps::steps(&d)) {
        let mut paths = 0;
        for n in steps::members(&d, index) {
            n.walk(&mut |n| paths += usize::from(n.visible && n.path_data().is_some()));
        }
        let drawn = g.descendants().filter(|n| ["path", "line", "rect", "polygon", "polyline"].iter().any(|t| n.has_tag_name(*t))).count();
        assert_eq!(drawn, paths, "step {index}");
    }
    t.run("schnitt.stepSet", json!({ "step": all[2]["index"], "hidden": true }));
    assert_eq!(t.run("schnitt.collection", json!({}))["steps"].as_array().unwrap().len(), 3);
}

#[test]
fn no_way_out_of_the_program_shows_a_former_shape() {
    let (mut t, _) = changed();
    t.run("schnitt.layout", json!({ "sheet": "A0" }));
    let doc = t.doc();
    let mut without = doc.clone();
    let former: BTreeSet<NodeId> = {
        let mut all = BTreeSet::new();
        doc.walk(|n| all.extend(n.is_former_shape().then_some(n.id)));
        all
    };
    assert!(!former.is_empty());
    without.remove_many(&former.into_iter().collect::<Vec<_>>()).unwrap();
    let plain = json!({ "preserveEditing": false });
    let ways = [
        ("svg", json!({})),
        ("svg", json!({ "hiddenLayers": true })),
        ("pdf", plain.clone()),
        ("ai", plain),
        ("dxf", json!({})),
        ("png", json!({})),
        ("eps", json!({})),
    ];
    for (format, p) in ways {
        let out = |d: &Document| {
            let (bytes, _) = encode_with_warnings(d, format, &p).unwrap_or_else(|e| panic!("{format}: {e}"));
            // Dates and the editing data that keeps the document as it is.
            let text = String::from_utf8_lossy(&bytes).into_owned();
            // Of an EPS: what is printed, after its binary head and without the native copy.
            let text = text.find("%!PS").map_or(text.as_str(), |at| &text[at..]);
            let mut native = false;
            let drawn = text.lines().filter(|l| {
                native |= l.starts_with("%VectorCraft_BeginData: native");
                let keep = !native && !l.contains("Date") && !l.starts_with("/ID") && !l.contains("/ID [");
                native &= !l.starts_with("%VectorCraft_EndData");
                keep
            });
            drawn.collect::<Vec<_>>().join("\n")
        };
        // The copy in an .ai file that other programs edit, read back.
        if format == "ai" {
            let editable = |d: &Document| {
                let (bytes, _) = encode_with_warnings(d, format, &p).unwrap();
                let data = vectorcraft_pdf::illustrator_data(&bytes, None).unwrap();
                vectorcraft_eps::decode_ai_private(&mut data.as_slice()).unwrap()
            };
            // The former shapes are the only hidden objects.
            assert_eq!(editable(&doc).len(), editable(&without).len(), "no former shape for other programs");
            continue;
        }
        let (with, not) = (out(&doc), out(&without));
        if with != not {
            std::fs::write(format!("/tmp/auslegen-with.{format}"), &with).unwrap();
            std::fs::write(format!("/tmp/auslegen-not.{format}"), &not).unwrap();
        }
        assert!(with == not, "{format} {p}: {} and {} bytes", with.len(), not.len());
    }
}

#[test]
fn only_the_sheets_are_printed() {
    let (mut t, _) = changed();
    let err = t.s.execute("print.preview", &json!({})).unwrap_err();
    assert!(err.to_string().contains("lay the pieces out first"), "{err}");
    t.run("schnitt.layout", json!({ "sheet": "A0" }));
    let sheets = t.run("schnitt.sheets", json!({}));
    let shown = t.run("print.preview", json!({ "settings": { "media": "a3" } }));
    let boards: Vec<u64> = shown["sheets"].as_array().unwrap().iter().map(|s| s["artboard"].as_u64().unwrap()).collect();
    let expected: Vec<u64> = sheets["artboards"].as_array().unwrap().iter().map(|a| a["index"].as_u64().unwrap()).collect();
    assert_eq!(boards, expected, "{shown}");
}

#[test]
fn without_steps_the_active_artboard_counts_as_before() {
    let mut t = sheet();
    t.turn("percent", 100.0);
    assert!(t.doc().artboards.iter().all(|a| a.role.step().is_none()));
    assert!(t.s.execute("schnitt.dxf", &json!({ "step": 0 })).is_err());
}
