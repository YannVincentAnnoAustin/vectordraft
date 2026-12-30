//! The booklet's file from the steps of a pattern, read again.

use super::*;
use craft_geom::Rect;
use vectorcraft_doc::{Document, NodeKind};
use vectorcraft_tools::schnitt::steps;

/// The test piece with two changes: its dart goes to the armhole, then a corner becomes round.
fn changed() -> Sheet {
    let mut t = sheet();
    t.s.steps_by_default = true;
    t.turn("percent", 100.0);
    let p = to_pt(line(&t.doc(), t.outline).nodes[0].p);
    t.run("schnitt.round", json!({ "id": t.outline.0, "corners": [[p.x, p.y]], "reach": 2.0 }));
    for (i, name) in NAMES.iter().enumerate() {
        t.run("schnitt.stepSet", json!({ "step": i, "name": name }));
    }
    t
}

const NAMES: [&str; 3] = ["Grundschnitt", "Abnäher ins Armloch", "Ecke rund"];

fn line(d: &Document, id: NodeId) -> schnitt_kern::Line {
    vectorcraft_tools::schnitt::bridge::first_line(d.node(id).unwrap()).unwrap()
}

/// The file that `schnitt.folder` writes with the params `p`, opened again: with the editing data, or as the
/// booklet script sees it.
fn written(t: &mut Sheet, p: Value, editing: bool) -> Document {
    let dir = std::env::temp_dir().join(format!("vd-mappe-{}-{:?}", std::process::id(), std::thread::current().id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("Mappe.ai").to_string_lossy().into_owned();
    let mut all = p;
    all["path"] = json!(path);
    t.run("schnitt.folder", all);
    let mut s = Session::new();
    s.execute("document.open", &json!({ "path": path, "editingData": editing })).unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    (*s.doc().unwrap().doc).clone()
}

/// Everything called `name` on the artboard `index`.
fn called<'a>(d: &'a Document, index: usize, name: &str) -> Vec<&'a Node> {
    let board = d.artboards[index].rect;
    let mut out = vec![];
    d.walk(|n| {
        if n.name.as_deref() == Some(name) && n.geometric_bounds().is_some_and(|b| board.contains(b.center())) {
            out.push(n);
        }
    });
    out
}

fn lengths(line: &schnitt_kern::Line) -> Vec<f64> {
    let mut all: Vec<f64> = schnitt_kern::measure::seams(line).iter().map(|s| s.length).collect();
    all.sort_by(f64::total_cmp);
    all
}

/// The box around everything drawn on the artboard `index` of a document whose pages lie free of each other.
fn art(d: &Document, index: usize) -> Rect {
    let board = d.artboards[index].rect;
    let boxes = steps::objects(d).into_iter().filter_map(|n| n.visual_bounds()).filter(|b| board.contains(b.center()));
    boxes.reduce(|a, b| a.union(b)).unwrap()
}

#[test]
fn every_step_is_a_page_just_as_large_as_what_is_on_it() {
    let mut t = changed();
    let (before, undo) = (t.doc(), t.undo_steps());
    let fit = t.run("schnitt.stepFit", json!({}));
    let d = written(&mut t, json!({}), true);
    assert_eq!(d.artboards.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), NAMES);
    for (i, a) in d.artboards.iter().enumerate() {
        let (r, art) = (a.rect, art(&d, i));
        assert!(r.x0 <= art.x0 && r.y0 <= art.y0 && r.x1 >= art.x1 && r.y1 >= art.y1, "{r:?} {art:?}");
        assert!(r.width() - art.width() < PT_PER_CM && r.height() - art.height() < PT_PER_CM, "{r:?} {art:?}");
        near(fit["steps"][i]["width"].as_f64().unwrap(), r.width() / PT_PER_CM, 1e-3);
        near(fit["steps"][i]["height"].as_f64().unwrap(), r.height() / PT_PER_CM, 1e-3);
        assert!(d.artboards.iter().skip(i + 1).all(|b| b.rect.intersect(r).area() <= 0.0));
    }
    // The document is as it was, and nothing is there to undo.
    assert_eq!(t.doc(), before);
    assert_eq!(t.undo_steps(), undo);
}

#[test]
fn a_page_shows_the_new_state_in_true_size_with_the_former_shape_and_what_changed() {
    let mut t = changed();
    let source = t.doc();
    let d = written(&mut t, json!({}), true);
    let states: Vec<NodeId> = (0..3)
        .map(|i| {
            let all = t.run("schnitt.steps", json!({}));
            NodeId(all["steps"][i]["pieces"][0]["outline"].as_u64().unwrap())
        })
        .collect();
    for (i, state) in states.iter().enumerate() {
        let new = lengths(&line(&source, *state));
        let outlines: Vec<Vec<f64>> = called(&d, i, "Umriss").iter().map(|n| lengths(&line(&d, n.id))).collect();
        assert!(outlines.len() == 1 && outlines[0].len() == new.len(), "{i}: {outlines:?} {new:?}");
        outlines[0].iter().zip(&new).for_each(|(a, b)| near(*a, *b, 1e-3));
        let (former, yellow) = (called(&d, i, "Vorher"), called(&d, i, "Geändert"));
        let count = usize::from(i > 0);
        assert_eq!((former.len(), yellow.len()), (count, count), "{i}");
        if i == 0 {
            continue;
        }
        // It is the outline of the state before, dashed, where that lay under the new one.
        assert!(former[0].visible && former[0].appearance.stroke().unwrap().dash.is_some());
        let was = lengths(&line(&source, states[i - 1]));
        lengths(&line(&d, former[0].id)).iter().zip(&was).for_each(|(a, b)| near(*a, *b, 1e-3));
        assert!(former[0].geometric_bounds().unwrap().intersect(called(&d, i, "Umriss")[0].geometric_bounds().unwrap()).area() > 0.0);
        // The first thing on the page, so that every line lies over it.
        let first = steps::objects(&d).into_iter().find(|n| n.geometric_bounds().is_some_and(|b| d.artboards[i].rect.contains(b.center())));
        assert_eq!(first.map(|n| n.id), Some(yellow[0].id));
        assert!(yellow[0].appearance.fill().unwrap().paint.color().is_some() && yellow[0].children().is_some_and(|c| c.len() == 2));
    }
    // What the script sees has as many pages, as large.
    let seen = written(&mut t, json!({}), false);
    assert_eq!(seen.artboards.len(), 3);
    for (a, b) in seen.artboards.iter().zip(&d.artboards) {
        near(a.rect.width(), b.rect.width(), 0.01);
        near(a.rect.height(), b.rect.height(), 0.01);
    }
}

#[test]
fn hidden_steps_stay_out_and_single_ones_can_be_chosen() {
    let mut t = changed();
    let names = |d: &Document| d.artboards.iter().map(|a| a.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&written(&mut t, json!({ "artboards": [2, 0] }), true)), [NAMES[0], NAMES[2]]);
    t.run("schnitt.stepSet", json!({ "step": 1, "hidden": true }));
    assert_eq!(names(&written(&mut t, json!({}), true)), [NAMES[0], NAMES[2]]);
    assert_eq!(t.run("schnitt.stepFit", json!({}))["steps"].as_array().unwrap().len(), 2);
    let e = t.s.execute("schnitt.folder", &json!({ "artboards": [1] })).unwrap_err().to_string();
    assert!(e.contains("no step to export"), "{e}");
}

#[test]
fn pieces_far_apart_come_together_only_in_the_file() {
    let mut t = changed();
    let step = json!({ "ids": [t.outline.0], "step": 2, "copy": true });
    let copy = t.run("schnitt.toStep", step)["ids"][0].clone();
    t.run("select.set", json!({ "ids": [copy] }));
    t.run("object.transform", json!({ "matrix": [1, 0, 0, 1, 9000, 4000] }));
    let source = t.doc();
    let wide = source.artboards[2].rect.width();
    let d = written(&mut t, json!({ "artboards": [2] }), true);
    let boxes: Vec<Rect> =
        steps::objects(&d).iter().filter(|n| matches!(n.kind, NodeKind::Group { .. })).filter_map(|n| n.geometric_bounds()).collect();
    assert_eq!(boxes.len(), 2);
    let (a, b) = if boxes[0].x0 < boxes[1].x0 { (boxes[0], boxes[1]) } else { (boxes[1], boxes[0]) };
    // Beside each other as they are, a few centimetres apart.
    assert!(b.x0 > a.x1 && b.x0 - a.x1 < 5.0 * PT_PER_CM && b.y0 < a.y1, "{a:?} {b:?}");
    assert!(d.artboards[0].rect.width() < wide / 3.0);
    // Each piece of the copy keeps its former shape and its own yellow area under it.
    let yellow = called(&d, 0, "Geändert");
    assert_eq!(yellow.len(), called(&d, 0, "Vorher").len());
    assert!(yellow.iter().all(|n| n.geometric_bounds().is_some_and(|y| [a, b].iter().any(|r| r.inflate(1.0, 1.0).union(y) == r.inflate(1.0, 1.0)))));
    assert_eq!(t.doc(), source);
}

#[test]
fn a_step_too_large_for_the_frame_has_no_scale() {
    let mut t = changed();
    let fit = t.run("schnitt.stepFit", json!({}));
    let scales: Vec<u64> = fit["steps"].as_array().unwrap().iter().map(|s| s["scale"].as_u64().unwrap()).collect();
    assert_eq!(fit["scale"].as_u64(), scales.iter().copied().max());
    // A line two metres long in the first step.
    let from = t.doc().artboards[0].rect.center();
    t.run("path.create", json!({ "d": format!("M{} {}l0 {}", from.x, from.y, 200.0 * PT_PER_CM) }));
    let id = t.s.doc().unwrap().selection.objects[0].0;
    t.run("schnitt.toStep", json!({ "ids": [id], "step": 0 }));
    let fit = t.run("schnitt.stepFit", json!({}));
    assert!(fit["steps"][0]["scale"].is_null() && fit["scale"].is_null(), "{fit}");
    assert_eq!(t.run("schnitt.stepFit", json!({ "artboards": [1, 2] }))["scale"].as_u64(), scales[1..].iter().copied().max());
}
