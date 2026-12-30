//! Every change to a piece is a step of its own, and the state before stays beside it.

use super::*;
use vectorcraft_tools::schnitt::steps;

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
    t.run("schnitt.allowance", json!({ "id": id, "width": 1.0 }));
    t.run("schnitt.label", json!({ "id": id, "name": "Vorderteil", "count": 2 }));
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
    t.run("select.anchors", json!({ "id": id, "anchors": [0], "mode": "set" }));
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
    t.run("shape.rectangle", json!({ "x": 2000, "y": 0, "w": 100, "h": 100 }));
    t.run("object.transform", json!({ "matrix": [2, 0, 0, 1, 0, 0] }));
    assert!(list(&mut t).len() <= 1);
}

#[test]
fn deleting_a_step_makes_the_one_before_the_newest_again() {
    let mut t = with_steps();
    t.turn("percent", 100.0);
    t.run("schnitt.round", json!({ "id": t.outline.0, "corner": 0, "radius": 2.0 }));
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
    t.run("schnitt.round", json!({ "id": t.outline.0, "corner": 0, "radius": 2.0 }));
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
