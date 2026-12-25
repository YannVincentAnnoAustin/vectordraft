//! Unfolding at one straight stretch of an edge that bends, and halves that lie on each other.

use super::*;
use vectorcraft_tools::Overlay;
use vectorcraft_tools::schnitt::bridge::{doubled, piece_of};

/// A front whose centre front slants above 12 cm by `out` cm beyond the straight line below.
fn front(t: &mut Sheet, out: f64) -> NodeId {
    t.run("edit.undo", json!({}));
    let p = |x: f64, y: f64| format!("{} {}", cm(x, y).x, cm(x, y).y);
    let d = [(0.0, 40.0), (0.0, 12.0), (-out, 0.0), (9.0, 1.0), (22.0, 6.0), (24.0, 40.0)].map(|(x, y)| p(x, y)).join("L");
    NodeId(t.run("path.create", json!({ "d": format!("M{d}Z") }))["id"].as_u64().unwrap())
}

fn lengths(t: &Sheet, id: NodeId) -> Vec<f64> {
    let outline = piece_of(&t.doc(), id).unwrap().piece.outline;
    (0..outline.segments()).map(|i| schnitt_kern::measure::segment_length(&outline, i)).collect()
}

/// 0.4 cm is no corner to the seams: the edge is one seam that bends.
#[test]
fn a_click_takes_the_straight_stretch_under_it_and_shows_it_before() {
    for (at, fold) in [((0.0, 25.0), 28.0), ((-0.2, 6.0), 12.0_f64.hypot(0.4))] {
        let mut t = sheet();
        let id = front(&mut t, 0.4);
        let old = lengths(&t, id);
        t.s.select_tool("schnittUnfold", ViewInfo::default()).unwrap();
        t.event(PointerKind::Move, cm(at.0, at.1), Mods::default());
        let view = t.view();
        let thick = t.s.overlays(view).into_iter().find_map(|o| match o {
            Overlay::Path { path, width, .. } if width > 3.0 => Some(path),
            _ => None,
        });
        let long = craft_geom::kurbo::Shape::perimeter(&thick.unwrap(), 1e-6);
        near(long / PT_PER_CM, fold, 1e-6);
        let steps = t.undo_steps();
        t.click(cm(at.0, at.1));
        assert_eq!(t.undo_steps(), steps + 1);
        let new = lengths(&t, id);
        assert_eq!(new.len(), 2 * (old.len() - 1));
        for l in old.iter().filter(|l| (**l - fold).abs() > 1e-6) {
            assert_eq!(new.iter().filter(|n| (**n - l).abs() < 1e-9).count(), 2, "{l}: {new:?}");
        }
    }
}

#[test]
fn halves_on_each_other_are_told_marked_and_get_no_allowance_until_corrected() {
    let mut t = sheet();
    let id = front(&mut t, 1.5);
    t.run("schnitt.allowance", json!({"id": id.0, "all": 1.0}));
    t.s.select_tool("schnittUnfold", ViewInfo::default()).unwrap();
    t.click(cm(0.0, 25.0));
    assert!(t.s.tool_said().unwrap().contains("lie on each other"));
    let found = piece_of(&t.doc(), id).unwrap();
    assert!(found.cutting.is_none(), "no line rather than a wrong one");
    assert!(!doubled(t.doc().node(id).unwrap()).is_empty());
    let e = t.s.execute("schnitt.allowance", &json!({"id": id.0, "all": 1.0})).unwrap_err().to_string();
    assert!(e.contains("crosses itself") && e.contains("Correct"), "{e}");
    // It can still be laid out, and that is said.
    let laid = t.run("schnitt.layout", json!({}));
    assert_eq!(laid["crossed"].as_array().unwrap().len(), 1, "{laid}");
    assert!(laid["notices"].as_array().unwrap().iter().any(|n| n.as_str().unwrap().contains("crosses itself")));
    t.run("edit.undo", json!({}));
    // The two points that stand out go back to the middle.
    let outline = piece_of(&t.doc(), id).unwrap().piece.outline;
    let middle = found.piece.outline.nodes.iter().map(|n| n.p.x).fold(f64::MAX, f64::min) + 24.0;
    let kept = outline.nodes.iter().filter(|n| (n.p.x - middle).abs() > 1.6).map(|n| to_pt(n.p));
    let anchors: Vec<Value> = kept.map(|p| json!({"x": p.x, "y": p.y})).collect();
    t.run("path.setAnchors", json!({"id": id.0, "subpaths": [{"anchors": anchors, "closed": true}]}));
    assert!(doubled(t.doc().node(id).unwrap()).is_empty());
    t.run("schnitt.allowance", json!({"id": id.0, "all": 1.0}));
    assert!(piece_of(&t.doc(), id).unwrap().cutting.is_some());
}

/// The edge stands out beyond the fold and comes back to it: both halves meet at a point there.
#[test]
fn a_crossing_right_at_a_point_gets_no_allowance_either() {
    let mut t = sheet();
    t.run("edit.undo", json!({}));
    let p = |x: f64, y: f64| format!("{} {}", cm(x, y).x, cm(x, y).y);
    let d = [(5.0, 40.0), (5.0, 20.0), (3.0, 10.0), (5.0, 0.0), (22.0, 0.0), (22.0, 40.0)].map(|(x, y)| p(x, y)).join("L");
    let id = t.run("path.create", json!({ "d": format!("M{d}Z") }))["id"].as_u64().unwrap();
    t.run("schnitt.allowance", json!({"id": id, "all": 1.0}));
    let at = cm(5.0, 30.0);
    let r = t.run("schnitt.unfold", json!({"id": id, "at": [at.x, at.y]}));
    assert!(r["warning"].as_str().unwrap().contains("lie on each other"), "{r}");
    let around: Vec<f64> = r["overlap"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap() / PT_PER_CM).collect();
    near(around[2] - around[0], 4.0, 1e-6);
    near(around[3] - around[1], 20.0, 1e-6);
    assert!(piece_of(&t.doc(), NodeId(id)).unwrap().cutting.is_none());
    assert!(t.s.execute("schnitt.allowance", &json!({"id": id, "all": 1.0})).is_err());
}

#[test]
fn a_curved_stretch_is_no_fold() {
    let mut t = sheet();
    let steps = t.undo_steps();
    t.s.select_tool("schnittUnfold", ViewInfo::default()).unwrap();
    let at = t.armhole;
    t.click(at);
    assert_eq!(t.undo_steps(), steps);
    assert!(t.s.tool_said().unwrap().contains("curved here"));
    let steps = t.undo_steps();
    assert!(t.s.execute("schnitt.unfold", &json!({"id": t.outline.0, "at": [at.x, at.y]})).is_err());
    assert_eq!(t.undo_steps(), steps);
}
