//! The functions of the pattern books in a document: with the tool and by command.

use super::*;
use vectorcraft_tools::schnitt::bridge::{is_grain, is_label, is_notch, outlines, piece_of, to_pt};

const PT: f64 = 72.0 / 2.54;

/// A half piece whose centre is `x` cm from the left: a front with a deep neck, or a back.
fn half(t: &mut Sheet, x: f64, neck: f64) -> NodeId {
    let xy = |a: f64, b: f64| format!("{} {}", (x + a) * PT, (4.0 + b) * PT);
    let d = format!(
        "M {} C {} {} {} L {} C {} {} {} L {} L {} Z",
        xy(0.0, neck),
        xy(4.0, neck),
        xy(6.6, 0.6 * neck),
        xy(7.0, 0.0),
        xy(19.0, 4.0),
        xy(16.0, 11.0),
        xy(17.0, 20.0),
        xy(23.0, 21.0),
        xy(22.0, 43.0),
        xy(0.0, 43.0)
    );
    let r = t.run("path.create", json!({ "d": d }));
    let id = NodeId(r["id"].as_u64().or_else(|| r["ids"][0].as_u64()).unwrap());
    t.run("schnitt.allowance", json!({ "id": id.0, "all": 1.0 }));
    id
}

/// The middle of seam `i` of the piece (pt).
fn on_seam(t: &Sheet, id: NodeId, i: usize) -> Point {
    let line = piece_of(&t.doc(), id).unwrap().piece.outline;
    let s = schnitt_kern::measure::seams(&line)[i];
    to_pt(schnitt_kern::measure::place_on(&line, &s, 0.5 * s.length))
}

fn pieces(t: &mut Sheet) -> [NodeId; 2] {
    t.run("select.all", json!({}));
    t.run("edit.clear", json!({}));
    let out = [half(t, 4.0, 8.0), half(t, 34.0, 2.0)];
    t.run("select.none", json!({}));
    out
}

#[test]
fn new_pieces_lie_on_neither_of_two_that_are_drawn_over_each_other() {
    let mut t = sheet();
    t.run("select.all", json!({}));
    t.run("edit.clear", json!({}));
    let own = [half(&mut t, 4.0, 8.0), half(&mut t, 12.0, 2.0)];
    t.run("select.none", json!({}));
    t.s.select_tool("schnittCollar", ViewInfo::default()).unwrap();
    t.option("schnittCollar", "kind", json!("shirtStand"));
    let clicks = own.map(|id| on_seam(&t, id, 0));
    for p in clicks {
        t.click(p);
    }
    t.key(ToolKey::Enter);
    let doc = t.doc();
    let line = |id: NodeId| piece_of(&doc, id).unwrap().piece.outline;
    let new: Vec<NodeId> = outlines(&doc, None).into_iter().filter(|o| !own.contains(o)).collect();
    assert!(!new.is_empty());
    let lies_on = |a: &schnitt_kern::Line, b: &schnitt_kern::Line| a.nodes.iter().any(|n| schnitt_kern::shape::inside(&b.to_path(), n.p));
    for (a, b) in new.iter().flat_map(|a| own.iter().map(move |b| (line(*a), line(*b)))) {
        assert!(!lies_on(&a, &b) && !lies_on(&b, &a));
    }
}

#[test]
fn clicks_one_after_the_other_and_enter_draw_a_collar_in_one_step() {
    let mut t = sheet();
    let [front, back] = pieces(&mut t);
    let before = piece_of(&t.doc(), front).unwrap().piece;
    t.s.select_tool("schnittCollar", ViewInfo::default()).unwrap();
    t.option("schnittCollar", "kind", json!("shirtStand"));
    let (a, b) = (on_seam(&t, front, 0), on_seam(&t, back, 0));
    t.click(a);
    assert_eq!((&t.s.tool_options()["ask"], &t.s.tool_options()["ready"]), (&json!(1), &Value::Null));
    t.click(b);
    let o = t.s.tool_options();
    assert_eq!(o["ready"], json!(true), "{o}");
    let half: f64 = o["says"].as_array().unwrap()[..2].iter().map(|s| s["value"].as_f64().unwrap()).sum();
    let necks: f64 = [front, back].iter().map(|id| schnitt_kern::measure::seams(&piece_of(&t.doc(), *id).unwrap().piece.outline)[0].length).sum();
    near(half, necks, 1e-3);
    // A wider neck changes the pieces, and what they said.
    t.option("schnittCollar", "wider", json!(1.0));
    let steps = t.undo_steps();
    t.key(ToolKey::Enter);
    assert_eq!(t.undo_steps(), steps + 1);
    let doc = t.doc();
    let new: Vec<NodeId> = outlines(&doc, None).into_iter().filter(|o| ![front, back].contains(o)).collect();
    assert!(new.len() >= 3, "stand, under and upper collar: {}", new.len());
    let mut notched = 0;
    for id in &new {
        let f = piece_of(&doc, *id).unwrap();
        let has = |is: fn(&Node) -> bool| f.others.iter().any(|(id, _)| doc.node(*id).is_some_and(is));
        assert!(has(is_label) && has(is_grain), "{:?}", f.others.len());
        notched += usize::from(has(is_notch));
    }
    assert!(notched >= 2, "the stand and what is sewn to it: {notched}");
    let boxes: Vec<_> = new.iter().chain([&front, &back]).map(|o| doc.node(*o).unwrap().geometric_bounds().unwrap()).collect();
    for (i, a) in boxes.iter().enumerate() {
        assert!(boxes.iter().skip(i + 1).all(|b| a.intersect(*b).area() < 1e-6), "{boxes:?}");
    }
    let wide = piece_of(&doc, front).unwrap();
    assert!(wide.piece != before && wide.cutting.is_some());
    // The next picture of the page finds the document changed.
    t.overlays();
    assert!(t.s.tool_options()["ready"].is_null(), "the next collar begins anew");
    t.run("edit.undo", json!({}));
    assert_eq!(piece_of(&t.doc(), front).unwrap().piece, before);
    assert_eq!(outlines(&t.doc(), None).len(), 2);
}

#[test]
fn a_piece_from_measures_needs_no_click_and_takes_the_length_of_clicked_seams() {
    let mut t = sheet();
    let [front, back] = pieces(&mut t);
    let made = t.run("schnitt.book", json!({ "group": "parts", "kind": "skirtCircle", "values": { "length": 40 } }));
    let skirt = NodeId(made["pieces"][0]["outline"].as_u64().unwrap());
    let doc = t.doc();
    let on = |id: NodeId| doc.node(id).unwrap().geometric_bounds().unwrap();
    assert!([front, back].iter().all(|id| on(*id).intersect(on(skirt)).area() < 1e-6));
    assert_eq!(doc.artboards.iter().filter(|a| a.rect.contains_rect(on(skirt))).count(), 1, "the artboard has grown");
    let clicks = json!([[{ "piece": front.0, "seam": 4 }, { "piece": back.0, "seam": 4 }]]);
    let made = t.run("schnitt.book", json!({ "group": "parts", "kind": "band", "clicks": clicks }));
    let seams: f64 = [front, back].iter().map(|id| schnitt_kern::measure::seams(&piece_of(&t.doc(), *id).unwrap().piece.outline)[4].length).sum();
    near(made["says"][0]["value"].as_f64().unwrap(), seams, 1e-6);
}

#[test]
fn what_a_function_does_not_have_is_an_error_and_changes_nothing() {
    let mut t = sheet();
    let [front, back] = pieces(&mut t);
    let before = t.doc();
    let neck = |id: NodeId, seam: u64| json!([{ "piece": id.0, "seam": seam }]);
    for p in [
        json!({ "group": "none", "kind": "shirt" }),
        json!({ "group": "collar", "kind": "none" }),
        json!({ "group": "collar", "kind": "shirt" }),
        json!({ "group": "collar", "kind": "shirt", "clicks": [neck(front, 0), neck(back, 99)] }),
        json!({ "group": "collar", "kind": "shirt", "clicks": [neck(front, 0), neck(front, 1)] }),
        json!({ "group": "collar", "kind": "shirt", "clicks": [neck(front, 0), neck(back, 0)], "values": { "none": 1 } }),
        json!({ "group": "collar", "kind": "shirt", "clicks": [neck(front, 0), neck(back, 0)], "values": { "stand": 1e9 } }),
        json!({ "group": "collar", "kind": "shirt", "clicks": [[{ "line": front.0 }], neck(back, 0)] }),
    ] {
        assert!(t.s.execute("schnitt.book", &p).is_err(), "{p}");
    }
    assert_eq!(t.doc(), before);
}

/// The choice of a shape changes what nobody set, in the tool, in what it draws and by command.
#[test]
fn the_values_that_follow_a_choice_are_worked_with() {
    const TOOL: &str = "schnittCollar";
    let mut t = sheet();
    let [front, back] = pieces(&mut t);
    let clicks = json!([[{ "piece": front.0, "seam": 0 }], [{ "piece": back.0, "seam": 0 }]]);
    let mut high = |values: Value| {
        let made = t.run("schnitt.book", json!({ "group": "collar", "kind": "shirtStand", "clicks": clicks, "values": values }));
        let id = NodeId(made["pieces"].as_array().unwrap().iter().find(|p| p["name"] == "Kragensteg").unwrap()["outline"].as_u64().unwrap());
        let height = t.doc().node(id).unwrap().geometric_bounds().unwrap().height();
        t.run("edit.undo", json!({}));
        height
    };
    let own = high(json!({ "form": "high", "stand": 3.0, "standFront": 2.8 }));
    let (plain, tall) = (high(json!({ "form": "classic" })), high(json!({ "form": "high" })));
    assert!(tall > plain + 1.0 && own < tall - 1.0, "{plain} {tall} {own}");

    t.s.select_tool(TOOL, ViewInfo::default()).unwrap();
    t.option(TOOL, "kind", json!("shirtStand"));
    t.click(on_seam(&t, front, 0));
    t.click(on_seam(&t, back, 0));
    t.option(TOOL, "form", json!("high"));
    assert_eq!(t.s.tool_options()["stand"], json!(4.0));
    t.option(TOOL, "fall", json!(6.0));
    t.key(ToolKey::Enter);
    let doc = t.doc();
    let stand = outlines(&doc, None).into_iter().map(|id| doc.node(id).unwrap().geometric_bounds().unwrap().height());
    assert!(stand.into_iter().any(|h| (h - tall).abs() < 1e-6), "the stand is drawn as high as by command");
    // Set by hand it stays, and null lets it go along again.
    t.option(TOOL, "form", json!("curved"));
    assert_eq!((&t.s.tool_options()["stand"], &t.s.tool_options()["fall"]), (&json!(2.7), &json!(6.0)));
    t.option(TOOL, "fall", Value::Null);
    assert_eq!(t.s.tool_options()["fall"], json!(7.0));
}

/// A piece cut twice needs more cloth than once, one on the fold is laid whole, and the list says so.
#[test]
fn the_cloth_counts_every_piece_as_often_as_it_is_cut() {
    let mut t = sheet();
    let [front, back] = pieces(&mut t);
    let metres = |t: &mut Sheet| t.run("schnitt.cloth", json!({ "width": 60 }))["materials"][0].clone();
    let inside = |t: &Sheet, id: NodeId| t.doc().node(id).unwrap().geometric_bounds().unwrap().center();
    for (id, name) in [(front, "Vorderteil"), (back, "Rückenteil")] {
        let at = inside(&t, id);
        t.run("schnitt.label", json!({ "id": id.0, "at": [at.x, at.y], "name": name, "count": 1 }));
    }
    let once = metres(&mut t);
    t.run("schnitt.label", json!({ "id": front.0, "name": "Vorderteil", "count": 2, "cut": "mirrored" }));
    let twice = metres(&mut t);
    assert_eq!((&once["pieces"], &twice["pieces"]), (&json!(2), &json!(3)));
    assert!(twice["length"].as_f64() > once["length"].as_f64(), "{once} {twice}");
    t.run("schnitt.label", json!({ "id": back.0, "name": "Rückenteil", "count": 1, "cut": "fold" }));
    let seams = piece_of(&t.doc(), back).unwrap().piece.outline;
    let n = schnitt_kern::measure::seams(&seams).len();
    t.run("schnitt.allowance", json!({ "id": back.0, "seams": [{ "seam": n - 1, "width": 0.0 }] }));
    let said = t.run("schnitt.cloth", json!({}));
    let width = said["pieces"].as_array().unwrap().iter().find(|p| p["cut"] == "fold").unwrap()["width"].as_f64().unwrap();
    assert!(said["halves"].as_array().unwrap().is_empty() && width > 40.0, "{said}");
    let (boards, before) = (t.doc().artboards.len(), t.doc());
    for _ in 0..2 {
        let list = t.run("schnitt.partsList", json!({}));
        assert_eq!(list["artboard"], json!(boards), "the second takes the place of the first");
        assert_eq!(t.doc().artboards.len(), boards + 1);
    }
    assert_eq!(piece_of(&t.doc(), front).unwrap().piece, piece_of(&before, front).unwrap().piece);
}

/// On a small page with another next to it a piece from measures has no room: it gets an artboard of its own.
#[test]
fn a_piece_from_measures_lies_on_no_other_page() {
    let mut s = Session::new();
    s.execute("file.new", &json!({ "width": "20 cm", "height": "28 cm" })).unwrap();
    s.execute("artboard.new", &json!({ "x": 21.0 * PT, "y": 0, "width": 50.0 * PT, "height": 50.0 * PT })).unwrap();
    let st = s.doc_mut().unwrap();
    st.active_artboard = st.doc.artboards.first().map(|a| a.id);
    let made = s.execute("schnitt.book", &json!({ "group": "skirts", "kind": "block" })).unwrap();
    let doc = &s.doc().unwrap().doc;
    for p in made["pieces"].as_array().unwrap() {
        let b = doc.node(NodeId(p["outline"].as_u64().unwrap())).unwrap().geometric_bounds().unwrap();
        let on: Vec<usize> = (0..doc.artboards.len()).filter(|i| doc.artboards[*i].rect.intersect(b).area() > 0.0).collect();
        assert!(on.len() == 1 && doc.artboards[on[0]].rect.contains_rect(b), "{on:?}");
    }
}

/// Every piece of a function with many is beside the others or in a row below, not all in one column.
#[test]
fn many_new_pieces_stand_in_rows() {
    let mut t = sheet();
    let [front, back] = pieces(&mut t);
    let click = |id: NodeId| {
        let p = on_seam(&t, id, 0);
        json!({ "piece": id.0, "at": [p.x, p.y] })
    };
    let clicks = json!([[click(front), click(back)]]);
    let made = t.run("schnitt.book", json!({ "group": "sizes", "kind": "grade", "clicks": clicks, "values": { "smaller": 2, "larger": 2 } }));
    let doc = t.doc();
    let ids: Vec<_> = made["pieces"].as_array().unwrap().iter().map(|p| NodeId(p["outline"].as_u64().unwrap())).collect();
    let on = |id: NodeId| doc.node(id).unwrap().geometric_bounds().unwrap();
    let boxes: Vec<_> = ids.iter().map(|id| on(*id)).collect();
    assert!(boxes.len() >= 6, "{made}");
    for (i, a) in boxes.iter().enumerate() {
        assert!(boxes.iter().skip(i + 1).all(|b| a.intersect(*b).area() < 1e-6), "{boxes:?}");
        assert!(doc.artboards.iter().any(|b| b.rect.contains_rect(*a)), "{a:?}");
    }
    let all = boxes.iter().copied().reduce(|a, b| a.union(b)).unwrap();
    let heights: f64 = boxes.iter().map(|b| b.height()).sum();
    assert!(all.height() < 0.7 * heights, "{} of {heights}", all.height());
}

#[test]
fn one_click_is_a_side_and_shift_takes_another_seam_for_it() {
    let mut t = sheet();
    let [front, back] = pieces(&mut t);
    let long = |t: &Sheet, id: NodeId, i: usize| schnitt_kern::measure::seams(&piece_of(&t.doc(), id).unwrap().piece.outline)[i].length;
    let sides = |t: &Sheet| {
        let o = t.s.tool_options();
        assert_eq!(o["ready"], json!(true), "{o}");
        [0, 1].map(|i| o["says"][i]["value"].as_f64().unwrap())
    };
    t.s.select_tool("schnittCompare", ViewInfo::default()).unwrap();
    t.option("schnittCompare", "kind", json!("seams"));
    let (a, b, c) = (on_seam(&t, front, 3), on_seam(&t, back, 3), on_seam(&t, front, 4));
    t.click(a);
    t.click(b);
    let [first, second] = sides(&t);
    near(first, long(&t, front, 3), 1e-3);
    near(second, long(&t, back, 3), 1e-3);
    // Both seams of the front before the back.
    t.key(ToolKey::Escape);
    t.click(a);
    t.drag(&[c, c], Mods { shift: true, ..Mods::default() });
    t.click(b);
    let [first, second] = sides(&t);
    near(first, long(&t, front, 3) + long(&t, front, 4), 1e-3);
    near(second, long(&t, back, 3), 1e-3);
}

/// What a tool said about a step is over when the step is undone or another document is in front.
#[test]
fn a_remark_goes_with_its_document() {
    let mut t = sheet();
    let _ = pieces(&mut t);
    t.s.select_tool("schnittCollar", ViewInfo::default()).unwrap();
    t.click(Point::new(2.0, 2.0));
    assert!(t.s.tool_said().is_some());
    t.run("file.new", json!({ "width": 400, "height": 300 }));
    assert_eq!(t.s.tool_said(), None);
}

/// Where the side seam moves into a piece, the notches on it go along instead of staying outside.
#[test]
fn notches_follow_a_seam_that_moves_into_the_piece() {
    let mut t = sheet();
    let [front, back] = pieces(&mut t);
    let side = on_seam(&t, back, 3);
    let id = t.run("schnitt.mark", json!({ "id": back.0, "kind": "notch", "at": [side.x, side.y] }))["id"].as_u64().map(NodeId).unwrap();
    let click = |p: NodeId| json!([{ "piece": p.0, "seam": 3, "at": [on_seam(&t, p, 3).x, on_seam(&t, p, 3).y] }]);
    let clicks = json!([click(front), click(back)]);
    t.run("schnitt.book", json!({ "group": "darts", "kind": "sideSeam", "clicks": clicks, "values": { "by": 2.0 } }));
    let doc = t.doc();
    let begins = doc.node(id).unwrap().path_data().unwrap().subpaths[0].anchors[0].p;
    let line = piece_of(&doc, back).unwrap().piece.outline;
    assert!(line.nearest(vectorcraft_tools::schnitt::bridge::to_cm(begins)).unwrap().distance < 0.01, "the notch stays on the seam");
    assert!(side.distance(begins) > PT, "it moved with it");
}
