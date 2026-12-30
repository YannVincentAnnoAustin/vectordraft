//! Every change to a piece is a step of its own, and the state before stays beside it.

use super::*;
use craft_geom::kurbo::ParamCurve as _;
use vectorcraft_tools::schnitt::{bridge::piece_of, steps};

fn with_steps() -> Sheet {
    let mut t = sheet();
    t.s.steps_by_default = true;
    t
}

fn list(t: &mut Sheet) -> Vec<Value> {
    t.run("schnitt.steps", json!({}))["steps"].as_array().unwrap().clone()
}

fn outline(t: &Sheet, id: NodeId) -> schnitt_kern::Line {
    piece_of(&t.doc(), id).unwrap().piece.outline
}

fn outlines_in(step: &Value) -> Vec<NodeId> {
    step["pieces"].as_array().unwrap().iter().map(|p| NodeId(p["outline"].as_u64().unwrap())).collect()
}

fn lengths(line: &schnitt_kern::Line) -> Vec<f64> {
    schnitt_kern::measure::seams(line).iter().map(|s| s.length).collect()
}

/// A second change: the first corner of the piece becomes round.
fn round(t: &mut Sheet) {
    let p = to_pt(outline(t, t.outline).nodes[0].p);
    t.run("schnitt.round", json!({ "id": t.outline.0, "corners": [[p.x, p.y]], "reach": 2.0 }));
}

#[test]
fn a_change_makes_a_step_and_leaves_the_state_before() {
    let mut t = with_steps();
    let was = outline(&t, t.outline);
    let undo = t.undo_steps();
    let said = t.turn("percent", 100.0);
    assert_eq!(t.undo_steps(), undo + 1, "the step and the change are undone together");
    let all = list(&mut t);
    assert_eq!(all.len(), 2, "{all:?}");
    // The piece that was worked on keeps its number and lies in the new step.
    let (old, new) = (outlines_in(&all[0]), outlines_in(&all[1]));
    assert_eq!(new, [t.outline]);
    assert_eq!(old.len(), 1);
    assert_eq!(outline(&t, old[0]), was, "the state before is exactly as it was, at its place");
    assert_ne!(lengths(&outline(&t, t.outline)), lengths(&was));
    let doc = t.doc();
    let [a, b] = [old[0], t.outline].map(|id| doc.node(id).unwrap().geometric_bounds().unwrap());
    assert!(b.x0 > a.x1, "beside it");
    assert_eq!(said["step"]["index"], json!(1));
    assert_eq!(steps::replaced_by(&doc, old[0]), Some(t.outline));
    assert_eq!(steps::newest(&doc, None), [t.outline]);
    // Its former shape lies under it, as far away as the piece moved, and counts for no box.
    let former = steps::former_shape(&doc, t.outline).unwrap();
    let by = said["step"]["by"][0].as_f64().unwrap();
    near(former.geometric_bounds().unwrap().x0 - by, a.x0, 1e-6);
    let before = lengths(&outline(&t, t.outline));
    t.run("edit.undo", json!({}));
    assert_eq!(outline(&t, t.outline), was);
    assert!(t.doc().artboards.len() == 1);
    t.run("edit.redo", json!({}));
    assert_eq!(lengths(&outline(&t, t.outline)), before);
    assert_eq!(list(&mut t).len(), 2);
}

#[test]
fn what_is_only_written_on_a_piece_or_moved_makes_no_step() {
    let mut t = with_steps();
    t.turn("percent", 100.0);
    let id = t.outline.0;
    t.run("schnitt.allowance", json!({ "id": id, "all": 1.0 }));
    t.run("schnitt.label", json!({ "id": id, "at": [cm(20.0, 20.0).x, cm(20.0, 20.0).y], "name": "Vorderteil", "count": 2 }));
    let group = t.doc().parent_of(t.outline).unwrap();
    t.run("select.set", json!({ "ids": [group.0] }));
    t.run("object.transform", json!({ "matrix": [1, 0, 0, 1, 900, 40] }));
    t.run("object.transform", json!({ "matrix": [0, 1, -1, 0, 0, 0] }));
    let all = list(&mut t);
    assert_eq!(all.len(), 2, "{all:?}");
    // It belongs to its step wherever it lies.
    assert_eq!(outlines_in(&all[1]), [t.outline]);
}

#[test]
fn changes_by_hand_go_into_one_step_until_a_function_follows() {
    let mut t = with_steps();
    t.turn("percent", 100.0);
    let id = t.outline.0;
    t.run("select.anchors", json!({ "id": id, "anchors": [[0, 0]], "mode": "set" }));
    t.run("path.moveAnchors", json!({ "dx": 0, "dy": -30 }));
    t.run("path.moveAnchors", json!({ "dx": 0, "dy": -10 }));
    let all = list(&mut t);
    assert_eq!(all.len(), 3, "{all:?}");
    assert!(all[2]["byHand"] == true && outlines_in(&all[2]) == [t.outline]);
    assert!(all[2]["name"].as_str().unwrap().contains("Changed by hand"), "{all:?}");
    // The first state of that step is what the function before made.
    let doc = t.doc();
    let former = bridge_line(steps::former_shape(&doc, t.outline).unwrap());
    assert!(schnitt_kern::change::motion(&former, &outline(&t, outlines_in(&all[1])[0])).is_some());
}

fn bridge_line(n: &vectorcraft_doc::Node) -> schnitt_kern::Line {
    vectorcraft_tools::schnitt::bridge::first_line(n).unwrap()
}

#[test]
fn a_shape_that_is_only_drawn_is_no_piece() {
    let mut t = with_steps();
    t.run("shape.rectangle", json!({ "x": 2000, "y": 0, "width": 100, "height": 100 }));
    t.run("object.transform", json!({ "matrix": [2, 0, 0, 1, 0, 0] }));
    assert!(list(&mut t).len() <= 1);
}

/// What is no pattern stays exactly as a command left it: the same document in the same revision as without steps.
#[test]
fn an_edit_of_an_ordinary_drawing_is_left_alone() {
    let revisions = |steps: bool| {
        let mut s = Session::new();
        s.steps_by_default = steps;
        s.execute("file.new", &json!({ "width": 300, "height": 300 })).unwrap();
        let id = s.execute("shape.rectangle", &json!({ "x": 20, "y": 20, "width": 100, "height": 100 })).unwrap()["id"].clone();
        s.execute("select.set", &json!({ "ids": [id] })).unwrap();
        let before = s.active().unwrap().revision;
        s.execute("object.move", &json!({ "dx": 5, "dy": 5 })).unwrap();
        s.active().unwrap().revision - before
    };
    assert_eq!(revisions(true), revisions(false));
}

#[test]
fn deleting_a_step_makes_the_one_before_the_newest_again() {
    let mut t = with_steps();
    t.turn("percent", 100.0);
    round(&mut t);
    let all = list(&mut t);
    assert_eq!(all.len(), 3, "{all:?}");
    let [first, second] = [0, 1].map(|i| outlines_in(&all[i])[0]);
    let doc = t.doc();
    assert_eq!((steps::replaced_by(&doc, first), steps::replaced_by(&doc, second)), (Some(second), Some(t.outline)));
    // The step in the middle goes: the first state was replaced by the last one then.
    t.run("schnitt.stepRemove", json!({ "step": all[1]["index"] }));
    assert_eq!(steps::replaced_by(&t.doc(), first), Some(t.outline));
    t.run("edit.undo", json!({}));
    t.run("schnitt.stepRemove", json!({ "step": all[2]["index"] }));
    assert_eq!(steps::newest(&t.doc(), None), [second]);
}

#[test]
fn merging_puts_the_newer_state_where_the_older_one_was() {
    let mut t = with_steps();
    t.turn("percent", 100.0);
    round(&mut t);
    let all = list(&mut t);
    let shape = lengths(&outline(&t, t.outline));
    let middle = t.doc().node(outlines_in(&all[1])[0]).unwrap().geometric_bounds().unwrap();
    t.run("schnitt.stepMerge", json!({ "step": all[2]["index"] }));
    let all = list(&mut t);
    assert_eq!(all.len(), 2, "{all:?}");
    assert_eq!(outlines_in(&all[1]), [t.outline]);
    for (a, b) in lengths(&outline(&t, t.outline)).iter().zip(&shape) {
        near(*a, *b, 1e-6);
    }
    let now = t.doc().node(t.outline).unwrap().geometric_bounds().unwrap();
    assert!((now.x1 - middle.x1).abs() < 1.0 && (now.y1 - middle.y1).abs() < 1.0, "{now:?} {middle:?}");
    assert_eq!(steps::newest(&t.doc(), None), [t.outline]);
}

#[test]
fn pieces_go_into_a_step_themselves_or_as_copies() {
    let mut t = with_steps();
    t.turn("percent", 100.0);
    let all = list(&mut t);
    let first = outlines_in(&all[0])[0];
    let done = t.run("schnitt.toStep", json!({ "ids": [first.0], "step": all[1]["index"], "copy": true }));
    let now = list(&mut t);
    assert_eq!((outlines_in(&now[0]).len(), outlines_in(&now[1]).len()), (1, 2), "{now:?} {done}");
    let at = t.doc().node(first).unwrap().geometric_bounds();
    t.run("schnitt.toStep", json!({ "ids": [first.0], "step": all[1]["index"] }));
    let now = list(&mut t);
    assert_eq!((outlines_in(&now[0]).len(), outlines_in(&now[1]).len()), (0, 3));
    assert_eq!(t.doc().node(first).unwrap().geometric_bounds(), at, "it stays where it lies");
}

#[test]
fn a_step_moves_hides_and_changes_its_place_as_a_whole() {
    let mut t = with_steps();
    t.turn("percent", 100.0);
    let index = list(&mut t)[1]["index"].clone();
    let at = t.doc().node(t.outline).unwrap().geometric_bounds().unwrap();
    t.run("schnitt.stepMove", json!({ "step": index, "by": [10, 700] }));
    let now = t.doc().node(t.outline).unwrap().geometric_bounds().unwrap();
    near(now.y0 - at.y0, 700.0, 1e-6);
    t.run("schnitt.stepSet", json!({ "step": index, "hidden": true, "name": "Abnäher zu" }));
    assert!(!t.doc().is_visible(t.outline));
    t.run("schnitt.stepSet", json!({ "step": index, "hidden": false, "position": 1 }));
    let all = list(&mut t);
    assert!(all[0]["name"] == "Abnäher zu" && outlines_in(&all[0]) == [t.outline], "{all:?}");
}

#[test]
fn with_the_switch_off_the_piece_itself_changes() {
    let mut t = with_steps();
    t.run("schnitt.autoStep", json!({ "on": false }));
    t.turn("percent", 100.0);
    assert_eq!(t.doc().artboards.len(), 1);
    assert!(list(&mut t).len() <= 1);
}

#[test]
fn a_file_from_before_there_were_steps_opens_with_one_for_each_page() {
    let mut old = sheet();
    old.turn("percent", 100.0);
    old.run("schnitt.step", json!({}));
    old.run("schnitt.allowance", json!({ "id": old.outline.0, "all": 1.0 }));
    let doc = old.doc();
    assert!(doc.artboards.iter().all(|a| a.role == vectorcraft_doc::BoardRole::Page));
    let mut s = Session::new();
    s.steps_by_default = true;
    s.add_document(doc.clone(), None);
    let now = s.active().unwrap().doc.clone();
    let all = s.execute("schnitt.steps", &json!({})).unwrap();
    assert_eq!(all["steps"].as_array().unwrap().len(), 2, "{all}");
    let boxes = |d: &vectorcraft_doc::Document| steps::objects(d).iter().map(|n| (n.id, n.geometric_bounds())).collect::<Vec<_>>();
    assert_eq!(boxes(&now), boxes(&doc), "nothing moves");
    assert!(!s.active().unwrap().is_dirty(), "it was only opened");
}

#[test]
fn both_parts_of_a_divided_piece_are_in_the_new_step() {
    let mut t = with_steps();
    let was = outline(&t, t.outline);
    let area = schnitt_kern::measure::area(&was);
    t.s.select_tool("schnittSplit", ViewInfo::default()).unwrap();
    let (a, b) = (cm(0.0, 28.0), to_pt(was.nearest(to_cm(cm(24.0, 30.0))).unwrap().p));
    t.drag(&[a, a.lerp(b, 0.5), b + (3.0, 2.0)], Mods::default());
    let all = list(&mut t);
    assert_eq!(all.len(), 2, "{all:?}");
    let (old, new) = (outlines_in(&all[0]), outlines_in(&all[1]));
    assert_eq!((old.len(), new.len()), (1, 2), "{all:?}");
    assert_eq!(outline(&t, old[0]), was);
    near(new.iter().map(|id| schnitt_kern::measure::area(&outline(&t, *id))).sum(), area, 1e-6);
}

#[test]
fn a_tool_goes_on_with_the_piece_that_moved_into_the_step() {
    let mut t = with_steps();
    let id = t.outline.0;
    let ((_, a), (_, b)) = (t.seam(id, cm(9.0, 0.8)), t.seam(id, cm(19.0, 4.8)));
    t.s.select_tool("schnittSeams", ViewInfo::default()).unwrap();
    let line = outline(&t, t.outline);
    for p in [cm(9.0, 0.8), cm(19.0, 4.8)] {
        t.click(to_pt(line.nearest(to_cm(p)).unwrap().p));
    }
    let o = t.option("schnittSeams", "do", json!("second"));
    assert!(b > a && list(&mut t).len() == 2);
    near(o["lengths"][0].as_f64().unwrap(), a, 1e-6);
    near(o["lengths"][1].as_f64().unwrap(), a, 1e-6);
}

/// Divided along a bent line, both seams stay measured when the bend of one becomes round, which puts that part into
/// a step of its own, and when that is undone.
#[test]
fn the_seams_of_a_division_stay_known_when_a_part_goes_on_in_a_step() {
    let mut t = with_steps();
    let was = outline(&t, t.outline);
    t.s.select_tool("schnittSplit", ViewInfo::default()).unwrap();
    let edge = |x: f64, y: f64| to_pt(was.nearest(to_cm(cm(x, y))).unwrap().p);
    t.drag(&[edge(0.0, 28.0), cm(6.0, 29.0), cm(12.0, 32.0)], Mods::default());
    t.click(edge(24.0, 30.0));
    let sewn = |t: &mut Sheet| {
        t.s.overlays(ViewInfo::default());
        t.s.tool_options()["sewn"].as_array().unwrap().clone()
    };
    let before = sewn(&mut t);
    assert!(before.len() == 2 && before[0]["corners"].as_u64() > Some(0), "{before:?}");
    t.option("schnittSplit", "do", json!("round1"));
    let after = sewn(&mut t);
    assert_eq!(list(&mut t).len(), 3);
    assert_eq!(after.len(), 2, "{after:?}");
    assert!(after[0]["length"].as_f64() < before[0]["length"].as_f64() && after[1]["length"] == before[1]["length"], "{after:?}");
    t.run("edit.undo", json!({}));
    let back = sewn(&mut t);
    assert_eq!(back.len(), 2, "{back:?}");
    near(back[0]["length"].as_f64().unwrap(), before[0]["length"].as_f64().unwrap(), 1e-6);
}

/// A step is known by the id of its artboard, also when the steps change places.
#[test]
fn a_step_keeps_its_id_when_it_changes_places() {
    let mut t = with_steps();
    t.turn("percent", 100.0);
    let ids = |all: &[Value]| all.iter().map(|s| s["id"].as_u64().unwrap()).collect::<Vec<_>>();
    let before = ids(&list(&mut t));
    assert_eq!(before.len(), 2);
    t.run("schnitt.stepSet", json!({ "step": 1, "position": 1 }));
    assert_eq!(ids(&list(&mut t)), [before[1], before[0]]);
}

#[test]
fn a_line_that_was_cut_along_stays_with_the_state_before() {
    let mut t = with_steps();
    let (a, b) = (t.armhole, t.tip);
    let line = t.run("path.create", json!({ "d": format!("M{} {}L{} {}", a.x, a.y, b.x, b.y) }))["id"].clone();
    let middle = a.midpoint(b);
    t.run("schnitt.turn", json!({ "id": t.outline.0, "line": line, "at": [middle.x, middle.y], "percent": 100 }));
    let all = list(&mut t);
    assert_eq!(all.len(), 2, "{all:?}");
    let doc = t.doc();
    let first = all[0]["index"].as_u64().unwrap() as usize;
    let lines = steps::members(&doc, first).into_iter().filter(|n| n.path_data().is_some_and(|p| !p.subpaths[0].closed));
    assert_eq!(lines.filter(|n| n.geometric_bounds().unwrap().center().distance(middle) < 1e-6).count(), 1);
    t.run("edit.undo", json!({}));
    assert_eq!(steps::objects(&t.doc()).iter().filter(|n| n.id.0 == line.as_u64().unwrap()).count(), 1);
}

#[test]
fn in_an_older_file_the_piece_on_the_last_page_is_the_newest() {
    let mut old = sheet();
    old.turn("percent", 100.0);
    old.run("schnitt.step", json!({}));
    let named = || {
        let mut old = sheet();
        let at = cm(20.0, 20.0);
        old.run("schnitt.label", json!({ "id": old.outline.0, "at": [at.x, at.y], "name": "Vorderteil", "count": 2 }));
        old.run("schnitt.step", json!({}));
        // The first page goes on being worked on, so the shapes differ.
        old.turn("percent", 100.0);
        old
    };
    for old in [old, named()] {
        let mut s = Session::new();
        s.steps_by_default = true;
        s.add_document(old.doc(), None);
        let doc = s.active().unwrap().doc.clone();
        let all = s.execute("schnitt.steps", &json!({})).unwrap();
        assert_eq!(steps::newest(&doc, None), outlines_in(&all["steps"][1]), "{all}");
    }
}

fn newest(t: &Sheet) -> Vec<NodeId> {
    let mut all = steps::newest(&t.doc(), None);
    all.sort_unstable();
    all
}

fn closed(t: &mut Sheet, points: &[(f64, f64)]) -> NodeId {
    let d: Vec<String> =
        points.iter().enumerate().map(|(i, (x, y))| format!("{}{} {}", if i == 0 { "M" } else { "L" }, cm(*x, *y).x, cm(*x, *y).y)).collect();
    NodeId(t.run("path.create", json!({ "d": format!("{}Z", d.concat()) }))["id"].as_u64().unwrap())
}

/// The piece and a second one in one group: (group, second).
fn grouped(t: &mut Sheet) -> (NodeId, NodeId) {
    let other = closed(t, &[(60.0, 0.0), (80.0, 0.0), (80.0, 30.0), (60.0, 30.0)]);
    let own = t.doc().parent_of(t.outline).unwrap();
    t.run("select.set", json!({ "ids": [own.0, other.0] }));
    t.run("object.group", json!({}));
    (steps::object_of(&t.doc(), other).unwrap().id, other)
}

#[test]
fn merging_leaves_the_other_pieces_of_a_group() {
    let mut t = with_steps();
    let (_, other) = grouped(&mut t);
    let line = outline(&t, other);
    t.turn("percent", 100.0);
    let all = list(&mut t);
    assert_eq!(all.len(), 2, "{all:?}");
    t.run("schnitt.stepMerge", json!({ "step": all[1]["index"] }));
    assert_eq!(outline(&t, other), line);
    let mut both = vec![t.outline, other];
    both.sort_unstable();
    assert_eq!(newest(&t), both);
}

#[test]
fn a_piece_goes_into_a_step_without_the_others_of_its_group() {
    let mut t = with_steps();
    let (_, other) = grouped(&mut t);
    t.turn("percent", 100.0);
    let all = list(&mut t);
    let before = t.doc().node(other).unwrap().geometric_bounds();
    let copied = t.run("schnitt.toStep", json!({ "ids": [other.0], "step": all[1]["index"], "copy": true }));
    let now = list(&mut t);
    assert_eq!((outlines_in(&now[0]).len(), outlines_in(&now[1]).len()), (2, 2), "{now:?} {copied}");
    t.run("edit.undo", json!({}));
    t.run("schnitt.toStep", json!({ "ids": [other.0], "step": all[1]["index"] }));
    let now = list(&mut t);
    assert_eq!((outlines_in(&now[0]).len(), outlines_in(&now[1]).len()), (1, 2), "{now:?}");
    assert_eq!(t.doc().node(other).unwrap().geometric_bounds(), before);
}

#[test]
fn a_change_to_an_old_state_counts_from_then_on() {
    let mut t = with_steps();
    t.turn("percent", 100.0);
    let first = outlines_in(&list(&mut t)[0])[0];
    let p = to_pt(outline(&t, first).nodes[0].p);
    t.run("schnitt.round", json!({ "id": first.0, "corners": [[p.x, p.y]], "reach": 2.0 }));
    let all = list(&mut t);
    assert_eq!((all.len(), newest(&t)), (3, vec![first]), "{all:?}");
    // Without that step the other way counts again.
    t.run("schnitt.stepRemove", json!({ "step": all[2]["index"] }));
    assert_eq!(newest(&t), [t.outline]);
}

#[test]
fn a_piece_that_was_cut_and_pasted_is_still_the_newest_state() {
    let mut t = with_steps();
    t.turn("percent", 100.0);
    let group = t.doc().parent_of(t.outline).unwrap();
    t.run("select.set", json!({ "ids": [group.0] }));
    t.run("edit.cut", json!({}));
    assert_eq!(newest(&t).len(), 1);
    t.run("edit.paste", json!({}));
    let now = newest(&t);
    assert_eq!(now.len(), 1, "{:?}", list(&mut t));
    assert!(steps::former_shape(&t.doc(), now[0]).is_some());
}

#[test]
fn a_piece_from_another_pattern_brings_no_notes() {
    let mut t = with_steps();
    t.turn("percent", 100.0);
    let first = outlines_in(&list(&mut t)[0])[0];
    let group = t.doc().parent_of(first).unwrap();
    t.run("select.set", json!({ "ids": [group.0] }));
    t.run("edit.copy", json!({}));
    t.run("file.new", json!({}));
    t.run("edit.paste", json!({}));
    let doc = t.doc();
    let own = steps::objects(&doc);
    assert!(own.iter().all(|n| steps::noted(&doc, n).is_none_or(|i| i < doc.artboards.len())));
    assert_eq!(newest(&t).len(), 1);
}

#[test]
fn a_piece_scaled_twice_by_hand_shows_what_it_was_before_both() {
    let mut t = with_steps();
    t.turn("percent", 100.0);
    let size = |n: &vectorcraft_doc::Node| n.path_data().unwrap().control_bounds().unwrap().width();
    let was = size(t.doc().node(t.outline).unwrap());
    let group = t.doc().parent_of(t.outline).unwrap();
    for _ in 0..2 {
        t.run("select.set", json!({ "ids": [group.0] }));
        t.run("object.transform", json!({ "matrix": [1.1, 0, 0, 1.1, 0, 0] }));
    }
    assert_eq!(list(&mut t).len(), 3);
    near(size(steps::former_shape(&t.doc(), t.outline).unwrap()), was, 1e-6);
    near(size(t.doc().node(t.outline).unwrap()), 1.21 * was, 1e-6);
}

#[test]
fn hidden_steps_take_no_changes_by_hand_and_show_all_brings_them_back() {
    let mut t = with_steps();
    t.turn("percent", 100.0);
    let id = t.outline.0;
    let nudge = |t: &mut Sheet, id: u64| {
        t.run("select.anchors", json!({ "id": id, "anchors": [[0, 0]], "mode": "set" }));
        t.run("path.moveAnchors", json!({ "dx": 0, "dy": -30 }));
    };
    nudge(&mut t, id);
    let all = list(&mut t);
    t.run("schnitt.stepSet", json!({ "step": all[2]["index"], "hidden": true }));
    let second = outlines_in(&all[1])[0];
    nudge(&mut t, second.0);
    let all = list(&mut t);
    assert_eq!((all.len(), outlines_in(&all[3])), (4, vec![second]), "{all:?}");
    t.run("object.showAll", json!({}));
    assert!(list(&mut t).iter().all(|s| s["hidden"] == false));
    // Merged into one that shows, the pieces of a hidden step show.
    t.run("schnitt.stepSet", json!({ "step": all[3]["index"], "hidden": true }));
    t.run("schnitt.stepMerge", json!({ "step": all[3]["index"] }));
    assert!(t.doc().is_visible(second));
}

#[test]
fn a_batch_with_a_layout_makes_a_step_as_well() {
    let mut t = with_steps();
    let turn = json!({ "id": t.outline.0, "start": [t.armhole.x, t.armhole.y], "tip": [t.tip.x, t.tip.y], "percent": 100 });
    let was = lengths(&outline(&t, t.outline));
    t.run("command.batch", json!({ "commands": [{ "command": "schnitt.turn", "params": turn }, { "command": "schnitt.layout", "params": {} }] }));
    let all = list(&mut t);
    assert_eq!(all.len(), 2, "{all:?}");
    assert_eq!(lengths(&outline(&t, outlines_in(&all[0])[0])), was);
}

#[test]
fn a_piece_keeps_the_step_of_the_group_it_was_in() {
    let mut t = with_steps();
    let (group, other) = grouped(&mut t);
    let made = t.run("schnitt.toStep", json!({ "ids": [group.0] }));
    t.run("select.set", json!({ "ids": [group.0] }));
    t.run("object.ungroup", json!({}));
    let index = made["index"].as_u64().map(|i| i as usize);
    assert_eq!((steps::board_of_part(&t.doc(), other), steps::board_of_part(&t.doc(), t.outline)), (index, index));
}

#[test]
fn pieces_that_grow_wider_stay_clear_of_each_other() {
    let mut t = with_steps();
    let board = |x: f64| [(x, 200.0), (x + 20.0, 200.0), (x + 20.0, 260.0), (x, 260.0)];
    let (a, b) = (closed(&mut t, &board(100.0)), closed(&mut t, &board(122.0)));
    let click = |id: NodeId, x: f64, seam: u32| json!({ "piece": id.0, "at": [cm(x, 230.0).x, cm(x, 230.0).y], "seam": seam });
    let clicks = json!([[click(a, 120.0, 1), click(b, 122.0, 3)], []]);
    let gap = |t: &Sheet| {
        let [a, b] = [a, b].map(|id| t.doc().node(id).unwrap().geometric_bounds().unwrap());
        b.x0 - a.x1
    };
    let was = gap(&t);
    t.run("schnitt.book", json!({ "group": "shape", "kind": "flareSeams", "clicks": clicks, "values": { "from": "above" } }));
    near(gap(&t), was, 1e-6);
    // Each lies over its own former shape, however far it went.
    for id in [a, b] {
        let (now, old) = (outline(&t, id), bridge_line(steps::former_shape(&t.doc(), id).unwrap()));
        let far = now.nodes.iter().map(|n| old.nodes.iter().map(|o| o.p.distance(n.p)).fold(f64::INFINITY, f64::min)).fold(f64::INFINITY, f64::min);
        near(far, 0.0, 1e-6);
    }
}

#[test]
fn new_pieces_go_into_the_row_of_the_steps() {
    let mut t = with_steps();
    t.turn("percent", 100.0);
    let p = to_pt(outline(&t, t.outline).segment(0).unwrap().eval(0.5));
    let click = json!({ "piece": t.outline.0, "at": [p.x, p.y], "seam": 0 });
    let made = t.run("schnitt.book", json!({ "group": "lining", "kind": "strip", "clicks": [[click]], "values": {} }));
    let doc = t.doc();
    let [last, new] = doc.artboards.as_slice().last_chunk().unwrap();
    assert_eq!((list(&mut t).len(), made["pieces"].as_array().unwrap().len()), (3, 1));
    near(new.rect.y0, last.rect.y0, 1e-6);
    assert!(new.rect.x0 > last.rect.x1);
}

#[test]
fn a_new_step_copies_the_last_one_while_a_blank_page_is_active() {
    let mut t = with_steps();
    t.turn("percent", 100.0);
    let r = t.run("artboard.new", json!({ "x": 0, "y": -2000, "width": 300, "height": 300 }));
    let blank = t.doc().artboards.last().unwrap().id;
    t.s.doc_mut().unwrap().active_artboard = Some(blank);
    let was = lengths(&outline(&t, t.outline));
    t.run("schnitt.step", json!({}));
    let all = list(&mut t);
    assert_eq!(all.len(), 3, "{r}");
    lengths(&outline(&t, outlines_in(&all[2])[0])).into_iter().zip(was).for_each(|(now, was)| near(now, was, 1e-6));
}
