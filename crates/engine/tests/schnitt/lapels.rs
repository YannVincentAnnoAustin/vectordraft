//! Lapel collars on pieces in a document.

use super::*;
use vectorcraft_tools::schnitt::bridge::{outlines, piece_of};

/// Half a back beside the front, its centre back at 45 cm.
fn plain_back(t: &mut Sheet) -> NodeId {
    let d = "M 45 7 C 49 7 51.4 6.6 52 5 L 64 9 C 61 16 62 25 68 26 L 67 48 L 45 48 Z";
    let scaled: Vec<String> = d.split(' ').map(|w| w.parse::<f64>().map_or_else(|_| w.to_owned(), |v| (v * PT).to_string())).collect();
    let r = t.run("path.create", json!({"d": scaled.join(" ")}));
    NodeId(r["id"].as_u64().or_else(|| r["ids"][0].as_u64()).unwrap())
}

const PT: f64 = 72.0 / 2.54;

fn names(t: &Sheet, id: NodeId) -> Vec<String> {
    let f = piece_of(&t.doc(), id).unwrap();
    let ids = f.others.iter().map(|(id, _)| *id).chain(f.lines.iter().map(|(id, _)| *id));
    ids.filter_map(|id| t.doc().node(id)?.name.as_deref().map(str::to_owned)).collect()
}

#[test]
fn two_clicks_and_enter_draw_lapel_collar_and_facing() {
    let mut t = sheet();
    let front = plain_front(&mut t);
    let back = plain_back(&mut t);
    t.run("schnitt.allowance", json!({"id": front.0, "all": 1.5}));
    let before = piece_of(&t.doc(), back).unwrap().piece;
    t.s.select_tool("schnittLapel", ViewInfo::default()).unwrap();
    // The front edge first: the back is asked for.
    t.click(cm(0.0, 26.0));
    assert_eq!(t.s.tool_said(), Some("Click the neck of the back first"));
    let on = before.outline.nearest(Point::new(50.0, 7.0)).unwrap().p;
    t.click(vectorcraft_tools::schnitt::bridge::to_pt(on));
    // 18.1 cm below the neck counts as 18.
    t.click(cm(0.0, 8.0 + 18.1));
    assert_eq!(t.s.tool_options()["at"], json!(18.0));
    assert_eq!(t.s.tool_options()["ready"], json!(true), "{}", t.s.tool_options());
    t.option("schnittLapel", "width", json!(8));
    let steps = t.undo_steps();
    let seam = t.s.tool_options()["seam"].as_f64().unwrap();
    t.key(ToolKey::Enter);
    assert_eq!(t.undo_steps(), steps + 1);
    assert_eq!(piece_of(&t.doc(), back).unwrap().piece, before, "without widening the back stays");
    let own = names(&t, front);
    for name in ["Vordere Mitte", "Reversbruch", "Knöpfe", "Knopflöcher"] {
        assert!(own.iter().any(|n| n == name), "{name}: {own:?}");
    }
    // Under collar, upper collar and facing lie on nothing else and have their allowances.
    let new: Vec<NodeId> = outlines(&t.doc(), None).into_iter().filter(|o| ![front, back].contains(o)).collect();
    assert_eq!(new.len(), 3);
    let boxes: Vec<_> = outlines(&t.doc(), None)
        .iter()
        .map(|o| {
            let cut = piece_of(&t.doc(), *o).unwrap().cutting.unwrap_or(*o);
            t.doc().node(cut).unwrap().geometric_bounds().unwrap()
        })
        .collect();
    for (i, a) in boxes.iter().enumerate() {
        assert!(boxes.iter().skip(i + 1).all(|b| a.intersect(*b).area() < 1e-6), "{boxes:?}");
    }
    for id in &new {
        assert!(piece_of(&t.doc(), *id).unwrap().cutting.is_some());
    }
    // The seam shown is the one drawn: neck and gorge of the collar.
    let under = piece_of(&t.doc(), new[0]).unwrap().piece.outline;
    let all: Vec<f64> = schnitt_kern::measure::seams(&under).iter().map(|s| s.length).collect();
    assert!((0..all.len()).any(|i| (all[i] + all[(i + 1) % all.len()] - seam).abs() < 1e-3), "{all:?} {seam}");
    assert!(all.iter().any(|l| (l - 3.5).abs() < 1e-3), "the front edge of the collar is the one typed: {all:?}");
    t.overlays();
    assert!(t.s.tool_options().get("neck").is_none(), "the tool begins anew");
    t.run("edit.undo", json!({}));
    assert_eq!(outlines(&t.doc(), None).len(), 2);
}

#[test]
fn a_wider_neck_changes_both_pieces_in_one_step() {
    let mut t = sheet();
    let front = plain_front(&mut t);
    let back = plain_back(&mut t);
    let has = |t: &mut Sheet, id: NodeId, long: f64| {
        let seams = t.run("schnitt.measure", json!({"id": id.0}))["seams"].clone();
        seams.as_array().unwrap().iter().any(|s| (s["length"].as_f64().unwrap() - long).abs() < 1e-4)
    };
    let shoulder = 12f64.hypot(4.0);
    assert!(has(&mut t, front, shoulder) && has(&mut t, back, shoulder));
    let edge = |t: &mut Sheet, id: NodeId, long: f64| {
        let seams = t.run("schnitt.measure", json!({"id": id.0}))["seams"].clone();
        seams.as_array().unwrap().iter().position(|s| (s["length"].as_f64().unwrap() - long).abs() < 0.8).unwrap()
    };
    let (f, b) = (edge(&mut t, front, 35.0), edge(&mut t, back, 7.7));
    let steps = t.undo_steps();
    let p = json!({"front": front.0, "frontSeam": f, "back": back.0, "backSeam": b, "at": 18, "wider": 1, "shape": "peaked", "facing": 0});
    let r = t.run("schnitt.lapel", p);
    assert!(r.get("facing").is_none() && r["upper"].is_u64(), "{r}");
    assert_eq!(t.undo_steps(), steps + 1);
    for id in [front, back] {
        assert!(has(&mut t, id, shoulder - 1.0) && !has(&mut t, id, shoulder));
    }
}

/// With another artboard to the right, what is drawn beside a piece stays on the piece's own one, and the view is told where.
#[test]
fn collar_and_facing_stay_off_the_next_artboard() {
    let mut t = sheet();
    let front = plain_front(&mut t);
    let back = plain_back(&mut t);
    let on = |t: &Sheet, id: NodeId| t.doc().node(id).unwrap().geometric_bounds().unwrap();
    let own = t.doc().artboards.iter().position(|a| a.rect.contains_rect(on(&t, front))).unwrap();
    let r = t.doc().artboards[own].rect;
    let next = craft_geom::Rect::new(r.x1 + 20.0, r.y0, r.x1 + 20.0 + r.width(), r.y1);
    t.run("artboard.new", json!({ "x": next.x0, "y": next.y0, "width": next.width(), "height": next.height() }));
    let next = *t.doc().artboards.iter().map(|a| &a.rect).find(|a| a.x0 > r.x1).unwrap();
    let old = outlines(&t.doc(), None);
    let made = t.run("schnitt.facing", json!({ "id": front.0, "seam": 0, "width": 4 }));
    assert!(made["bounds"].is_array(), "{made}");
    let long = |t: &mut Sheet, id: NodeId, long: f64| {
        let seams = t.run("schnitt.measure", json!({ "id": id.0 }))["seams"].clone();
        seams.as_array().unwrap().iter().position(|s| (s["length"].as_f64().unwrap() - long).abs() < 0.8).unwrap()
    };
    let (f, b) = (long(&mut t, front, 35.0), long(&mut t, back, 7.7));
    let made = t.run("schnitt.lapel", json!({ "front": front.0, "frontSeam": f, "back": back.0, "backSeam": b, "at": 18 }));
    let told: Vec<f64> = made["bounds"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    let new: Vec<_> = outlines(&t.doc(), None).into_iter().filter(|o| !old.contains(o)).collect();
    assert_eq!(new.len(), 4);
    for id in new {
        assert!(t.doc().artboards[own].rect.contains_rect(on(&t, id)) && on(&t, id).intersect(next).area() < 1e-9, "{:?}", on(&t, id));
    }
    assert!(told[0] <= on(&t, front).x0 && told[3] >= on(&t, front).y1, "{told:?}");
}
