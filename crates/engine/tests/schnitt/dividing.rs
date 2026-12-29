use super::*;
use vectorcraft_tools::schnitt::bridge::{is_notch, line_of, outlines, piece_of};

const TOOL: &str = "schnittSplit";

/// A closed path or an open line through `points` (cm on the artboard).
fn path(t: &mut Sheet, points: &[(f64, f64)], closed: bool) -> u64 {
    let d: Vec<String> = points.iter().map(|(x, y)| format!("{} {}", cm(*x, *y).x, cm(*x, *y).y)).collect();
    t.run("path.create", json!({"d": format!("M{}{}", d.join("L"), if closed { "Z" } else { "" })}))["id"].as_u64().unwrap()
}

/// The outline of a piece in a group with `lines`.
fn piece(t: &mut Sheet, outline: &[(f64, f64)], lines: &[(&[(f64, f64)], bool)]) -> NodeId {
    let id = path(t, outline, true);
    let mut ids = vec![id];
    ids.extend(lines.iter().map(|(l, closed)| path(t, l, *closed)));
    t.run("object.group", json!({"ids": ids}));
    t.run("select.none", json!({}));
    NodeId(id)
}

const FRONT: [(f64, f64); 7] = [(0.0, 0.0), (12.0, 0.0), (14.0, 12.0), (17.0, 0.0), (28.0, 0.0), (28.0, 46.0), (0.0, 46.0)];
/// A waist dart 3 cm wide, 3 cm below the tip of the open one.
const WAIST: [(f64, f64); 4] = [(14.0, 15.0), (12.5, 25.0), (14.0, 38.0), (15.5, 25.0)];

/// A dress front with an open dart, a waist line and a waist dart, on a sheet without anything else.
fn front(t: &mut Sheet) -> NodeId {
    t.run("edit.undo", json!({}));
    piece(t, &FRONT, &[(&WAIST, true), (&[(0.0, 25.0), (28.0, 25.0)], false)])
}

fn legs() -> f64 {
    let far = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).hypot(a.1 - b.1);
    3.0 + far(WAIST[0], WAIST[1]) + far(WAIST[1], WAIST[2]) + 8.0
}

fn bounds(t: &Sheet, id: NodeId) -> craft_geom::Rect {
    t.doc().node(id).unwrap().geometric_bounds().unwrap()
}

fn sewn(t: &Sheet) -> Vec<Value> {
    t.s.tool_options()["sewn"].as_array().unwrap().clone()
}

fn lengths(t: &Sheet) -> Vec<f64> {
    sewn(t).iter().map(|s| s["length"].as_f64().unwrap()).collect()
}

fn pieces(t: &Sheet) -> Vec<NodeId> {
    outlines(&t.doc(), None)
}

/// No two pieces lie on each other or nearer than `gap`, allowances included, and all are on the artboard.
pub(super) fn lie_apart(t: &Sheet, gap: f64) {
    let d = t.doc();
    let skin = |id: NodeId| {
        let f = piece_of(&d, id).unwrap();
        f.cutting.map_or(f.piece.outline, |c| line_of(&d.node(c).unwrap().path_data().unwrap().subpaths[0]))
    };
    let all: Vec<_> = pieces(t).into_iter().map(skin).collect();
    let places = |l: &schnitt_kern::Line| -> Vec<Point> {
        use craft_geom::kurbo::ParamCurve;
        l.iter_segments().flat_map(|s| (0..40).map(move |k| s.eval(f64::from(k) / 40.0))).collect()
    };
    for (i, a) in all.iter().enumerate() {
        for b in all.iter().skip(i + 1) {
            for (x, y) in [(a, b), (b, a)] {
                let region = y.to_path();
                for p in places(x) {
                    assert!(!schnitt_kern::meet::inside(&region, p) && y.nearest(p).unwrap().distance > gap, "{p:?}");
                }
            }
        }
        use craft_geom::kurbo::Shape;
        let own = craft_geom::Rect::from_points(
            to_pt(a.to_path().bounding_box().origin()),
            to_pt(Point::new(a.to_path().bounding_box().x1, a.to_path().bounding_box().y1)),
        );
        assert!(d.artboards.iter().any(|b| b.rect.contains_rect(own)), "{own:?} is off the artboards");
    }
}

#[test]
fn a_drag_through_the_waist_dart_takes_its_cloth_away_and_measures_both_seams() {
    let mut t = sheet();
    let id = front(&mut t);
    t.run("schnitt.allowance", json!({"id": id.0, "all": 1.5}));
    let whole = t.area_of(&json!(id.0));
    t.s.select_tool(TOOL, ViewInfo::default()).unwrap();
    let steps = t.undo_steps();
    // From the open dart's tip, a little beside the lower tip of the waist dart.
    t.drag(&[cm(14.0, 12.0), cm(14.0, 30.0), cm(13.8, 46.0)], Mods::default());
    assert_eq!(t.undo_steps(), steps + 1);
    let now = lengths(&t);
    assert_eq!(now.len(), 2);
    now.iter().for_each(|l| near(*l, legs(), 0.01));
    let sum: f64 = pieces(&t).iter().map(|p| t.area_of(&json!(p.0))).sum();
    near(sum, whole - 0.5 * 3.0 * 23.0, 1e-6);
    // Nothing of the dart is left, and the waist line ends at the seams.
    let d = t.doc();
    let lines: Vec<f64> = pieces(&t).iter().flat_map(|p| piece_of(&d, *p).unwrap().piece.inner).map(|l| schnitt_kern::measure::length(&l)).collect();
    assert_eq!(lines.len(), 2);
    near(lines.iter().sum(), 25.0, 1e-6);
    lie_apart(&t, 0.4);
    t.run("edit.undo", json!({}));
    t.overlays();
    assert_eq!(t.s.tool_options()["sewn"], json!([]));
    t.run("edit.redo", json!({}));
    t.overlays();
    assert_eq!(lengths(&t).len(), 2);
}

#[test]
fn a_line_goes_on_from_click_to_click() {
    let mut t = sheet();
    let id = front(&mut t);
    t.s.select_tool(TOOL, ViewInfo::default()).unwrap();
    let steps = t.undo_steps();
    // Let go near the upper tip, which catches; then the lower one, and the hem.
    t.drag(&[cm(14.0, 12.0), cm(14.0, 13.5), cm(14.1, 15.1)], Mods::default());
    assert_eq!((t.undo_steps(), t.s.tool_options()["points"].clone()), (steps, json!(2)));
    t.click(cm(20.0, 30.0));
    t.key(ToolKey::Backspace);
    assert_eq!(t.s.tool_options()["points"], 2);
    t.click(cm(14.1, 38.1));
    assert_eq!(t.s.tool_options()["points"], 3);
    // Enter with the pointer at the hem ends the line; inside the piece it does not.
    t.event(PointerKind::Move, cm(16.0, 42.0), Mods::default());
    t.key(ToolKey::Enter);
    assert_eq!(t.undo_steps(), steps);
    t.event(PointerKind::Move, cm(18.0, 46.0), Mods::default());
    t.key(ToolKey::Enter);
    assert_eq!(t.undo_steps(), steps + 1);
    let last = (4.0f64).hypot(8.0);
    lengths(&t).iter().for_each(|l| near(*l, legs() - 8.0 + last, 0.01));
    // Escape drops a line that was begun.
    t.drag(&[cm(0.0, 10.0), cm(4.0, 12.0), cm(6.0, 14.0)], Mods::default());
    assert_eq!(t.s.tool_options()["points"], 2);
    t.key(ToolKey::Escape);
    assert_eq!((t.undo_steps(), t.s.tool_options()["points"].clone()), (steps + 1, json!(0)));
    assert!(t.doc().node(id).is_some());
}

#[test]
fn shift_keeps_the_line_upright_to_the_edge() {
    let mut t = sheet();
    t.run("edit.undo", json!({}));
    let id = piece(&mut t, &FRONT, &[]);
    t.s.select_tool(TOOL, ViewInfo::default()).unwrap();
    let shift = Mods { shift: true, ..Mods::default() };
    t.drag(&[cm(14.0, 12.0), cm(14.6, 30.0), cm(14.9, 45.9)], shift);
    let d = t.doc();
    let ends = piece_of(&d, id).unwrap().piece.outline.nodes.iter().filter(|n| (n.p.x - 19.0).abs() < 1e-9).count();
    assert_eq!(ends, 2, "the tip and the place right below it");
}

#[test]
fn a_drawn_line_along_a_leg_lies_there_once_and_the_draft_stays() {
    let mut t = sheet();
    t.run("edit.undo", json!({}));
    // The piece lies on its draft, whose waist line goes on to the back.
    let waist = path(&mut t, &[(-3.0, 25.0), (40.0, 25.0)], false);
    let other = path(&mut t, &[(35.0, 20.0), (35.0, 30.0)], false);
    t.run("object.group", json!({"ids": [waist, other]}));
    let id = piece(&mut t, &FRONT, &[(&[(14.0, 12.0), (12.0, 25.0), (13.0, 46.0)], false), (&[(14.0, 12.0), (20.0, 30.0)], false)]);
    t.s.select_tool(TOOL, ViewInfo::default()).unwrap();
    let count = |t: &Sheet| {
        let mut n = 0;
        t.doc().walk(|x| n += usize::from(x.path_data().is_some()));
        n
    };
    let before = count(&t);
    // Along the line drawn on the piece, but by a drag: it is an edge then, and no line any more.
    for (k, p) in [cm(12.0, 25.0), cm(13.0, 46.0)].into_iter().enumerate() {
        if k == 0 {
            t.drag(&[cm(14.0, 12.0), cm(13.0, 20.0), p], Mods::default());
        } else {
            t.click(p);
        }
    }
    assert_eq!(count(&t), before, "one part more, one line less");
    t.run("edit.undo", json!({}));
    // A click on the draft's waist line divides along it, and it stays.
    t.click(cm(5.0, 25.0));
    assert_eq!(pieces(&t).len(), 2);
    assert!(t.doc().node(NodeId(waist)).is_some() && t.doc().node(id).is_some());
}

#[test]
fn new_parts_find_a_free_place_and_the_artboard_grows() {
    let mut t = sheet();
    let id = front(&mut t);
    // Another piece right where the smaller part would go.
    let other = path(&mut t, &[(31.0, 2.0), (40.0, 2.0), (40.0, 40.0), (31.0, 40.0)], true);
    let board = t.doc().artboards[0].rect;
    t.s.select_tool(TOOL, ViewInfo::default()).unwrap();
    t.drag(&[cm(14.0, 12.0), cm(14.0, 30.0), cm(14.0, 46.0)], Mods::default());
    assert_eq!(pieces(&t).len(), 3);
    lie_apart(&t, 0.4);
    assert!(t.doc().artboards[0].rect.width() > board.width() || t.doc().artboards[0].rect.height() > board.height());
    // The pocket's bag and strip, too.
    let a = cm(3.0, 30.0);
    t.run("schnitt.pocket", json!({"id": id.0, "start": [a.x, a.y], "along": [1, 0], "length": 8}));
    assert_eq!(pieces(&t).len(), 5);
    lie_apart(&t, 0.4);
    // Asked to stay where it is, a part stays.
    let (from, to) = (cm(31.0, 20.0), cm(40.0, 20.0));
    let r = t.run("schnitt.split", json!({"id": other, "start": [from.x, from.y], "end": [to.x, to.y], "gap": 0}));
    let ids: Vec<NodeId> = r["ids"].as_array().unwrap().iter().map(|v| NodeId(v.as_u64().unwrap())).collect();
    near(bounds(&t, ids[0]).x0, bounds(&t, ids[1]).x0, 1e-9);
}

#[test]
fn an_unfolded_piece_moves_off_the_step_beside_it() {
    let mut t = sheet();
    t.run("edit.undo", json!({}));
    // At the left edge of the second artboard, so that it would grow over the first one.
    let p = |x: f64, y: f64| cm(x + 48.0, y);
    let d = format!(
        "M{} {}L{} {}L{} {}L{} {}Z",
        p(0.0, 0.0).x,
        p(0.0, 0.0).y,
        p(20.0, 0.0).x,
        p(0.0, 0.0).y,
        p(24.0, 0.0).x,
        p(0.0, 40.0).y,
        p(0.0, 0.0).x,
        p(0.0, 40.0).y
    );
    path(&mut t, &[(10.0, 5.0), (40.0, 5.0), (40.0, 40.0), (10.0, 40.0)], true);
    t.run("schnitt.step", json!({}));
    let old: Vec<NodeId> = pieces(&t).into_iter().filter(|id| bounds(&t, *id).x0 > cm(46.0, 0.0).x).collect();
    t.run("select.set", json!({"ids": old.iter().map(|i| i.0).collect::<Vec<_>>()}));
    t.run("edit.clear", json!({}));
    let id = NodeId(t.run("path.create", json!({"d": d}))["id"].as_u64().unwrap());
    let r = t.run("schnitt.measure", json!({"id": id.0}));
    let fold = r["seams"].as_array().unwrap().iter().position(|s| s["from"][0] == s["to"][0]).unwrap();
    t.run("schnitt.unfold", json!({"id": id.0, "seam": fold}));
    lie_apart(&t, 0.4);
    let boards = t.doc().artboards.clone();
    assert!(boards[0].rect.intersect(boards[1].rect).area() <= 0.0);
    // The fold stays as a line down its middle.
    let f = piece_of(&t.doc(), id).unwrap();
    let middle = 0.5 * (bounds(&t, id).x0 + bounds(&t, id).x1);
    assert!(f.piece.inner.iter().any(|l| l.nodes.len() == 2 && l.nodes.iter().all(|n| (to_pt(n.p).x - middle).abs() < 1e-6)));
}

#[test]
fn a_piece_that_grows_between_two_full_artboards_goes_below_on_its_own() {
    for command in ["schnitt.unfold", "schnitt.placket"] {
        let mut t = sheet();
        t.run("edit.undo", json!({}));
        t.run("schnitt.step", json!({}));
        let own = t.doc().artboards[1].rect;
        let at = |x: f64, y: f64| (to_cm(own.origin()).x - to_cm(cm(0.0, 0.0)).x + x, y);
        let id = path(&mut t, &[at(1.0, 2.0), at(16.0, 2.0), at(17.0, 40.0), at(1.0, 40.0)], true);
        // The rest of the artboard is taken, and the next one lies right beside it.
        let wide = own.width() / to_pt(Point::new(1.0, 0.0)).x;
        path(&mut t, &[at(18.0, 2.0), at(wide - 1.0, 2.0), at(wide - 1.0, 40.0), at(18.0, 40.0)], true);
        t.run("schnitt.step", json!({}));
        let r = t.run("schnitt.measure", json!({"id": id}));
        let centre = r["seams"].as_array().unwrap().iter().position(|s| s["from"][0] == s["to"][0]).unwrap();
        let made = t.run(command, json!({"id": id, "seam": centre}));
        lie_apart(&t, 0.4);
        let (boards, now) = (t.doc().artboards.clone(), bounds(&t, NodeId(id)));
        // The view is told where it went.
        assert!(made["bounds"][1].as_f64().unwrap() <= now.y0 && made["bounds"][3].as_f64().unwrap() >= now.y1, "{command}: {made}");
        assert!(boards[1].rect.contains_rect(now), "{command}: {now:?} on {:?}", boards[1].rect);
        assert!(boards.iter().enumerate().all(|(i, b)| i == 1 || b.rect.intersect(boards[1].rect).area() <= 0.0), "{command}");
    }
}

#[test]
fn corners_of_the_new_seam_become_round_on_each_side() {
    let mut t = sheet();
    let id = front(&mut t);
    t.run("schnitt.allowance", json!({"id": id.0, "all": 1.5, "seams": [{"seam": 0, "width": 4}]}));
    t.s.select_tool(TOOL, ViewInfo::default()).unwrap();
    t.drag(&[cm(14.0, 12.0), cm(14.0, 30.0), cm(14.0, 46.0)], Mods::default());
    let given = |t: &Sheet, id: NodeId| piece_of(&t.doc(), id).unwrap().given.unwrap().iter().map(|g| (10.0 * g.width).round()).collect::<Vec<_>>();
    let ids: Vec<NodeId> = sewn(&t).iter().map(|s| NodeId(s["id"].as_u64().unwrap())).collect();
    let (before, corners, was) = (lengths(&t), sewn(&t)[0]["corners"].as_u64().unwrap(), given(&t, ids[0]));
    // One corner by a click on the piece that stayed: where the seam leaves the waist dart.
    let steps = t.undo_steps();
    let stayed = piece_of(&t.doc(), ids[0]).unwrap().piece.outline;
    let waist = stayed.nodes.iter().find(|n| (n.p.y - 30.0).abs() < 1e-6).unwrap().p;
    t.option(TOOL, "round", json!(2));
    t.click(to_pt(waist));
    assert_eq!(t.undo_steps(), steps + 1);
    t.overlays();
    let now = sewn(&t);
    assert_eq!(now[0]["corners"], corners - 1);
    assert!(lengths(&t)[0] < before[0]);
    near(now[0]["was"].as_f64().unwrap(), before[0], 1e-9);
    // All others of the other side with the button.
    t.option(TOOL, "do", json!("round2"));
    t.overlays();
    assert_eq!(sewn(&t)[1]["corners"], 0);
    assert!(given(&t, ids[0]).iter().all(|w| was.contains(w)) && given(&t, ids[0]).contains(&40.0));
    lie_apart(&t, 0.4);
    t.run("edit.undo", json!({}));
    t.overlays();
    near(lengths(&t)[1], before[1], 1e-9);
}

#[test]
fn a_notch_catches_the_waist() {
    let mut t = sheet();
    let id = front(&mut t);
    t.s.select_tool("schnittMarks", ViewInfo::default()).unwrap();
    t.click(cm(28.0, 25.0) + (2.0, 9.0));
    let d = t.doc();
    let mut at = vec![];
    d.walk(|n| at.extend(is_notch(n).then(|| line_of(&n.path_data().unwrap().subpaths[0]).nodes[0].p)));
    assert_eq!(at.len(), 1);
    assert!(at[0].distance(Point::new(33.0, 30.0)) < 1e-9, "{at:?}");
    assert!(d.node(id).is_some());
}
