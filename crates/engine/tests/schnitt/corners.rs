//! The shape of the corners: chosen by command and by mouse, and kept while the piece changes.

use schnitt_kern::allowance::Corner;
use vectorcraft_tools::schnitt::bridge::{given_of, piece_of};

use super::*;

const TOOL: &str = "schnittAllowance";

/// A closed piece through `points` (cm on the page).
fn piece(t: &mut Sheet, points: &[(f64, f64)]) -> NodeId {
    let d: Vec<String> = points.iter().map(|(x, y)| format!("{} {}", cm(*x, *y).x, cm(*x, *y).y)).collect();
    let r = t.run("path.create", json!({"d": format!("M{}Z", d.join("L"))}));
    NodeId(r["id"].as_u64().or_else(|| r["ids"][0].as_u64()).unwrap())
}

/// The corners of the piece that have a chosen shape, with their places (cm on the piece).
fn chosen(t: &Sheet, id: NodeId) -> Vec<(Point, Corner)> {
    let f = piece_of(&t.doc(), id).unwrap();
    let seams = schnitt_kern::measure::seams(&f.piece.outline);
    let given = f.given.unwrap();
    seams.iter().zip(&given).filter_map(|(s, g)| g.corner.map(|c| (Point::new(s.end.x, s.end.y), c))).collect()
}

/// The number of the corner at `(x, y)` (cm on the page).
fn corner_at(t: &mut Sheet, id: NodeId, x: f64, y: f64) -> u64 {
    let r = t.run("schnitt.allowance", json!({"id": id.0}));
    let p = cm(x, y);
    let here = |c: &&Value| Point::new(c["at"][0].as_f64().unwrap(), c["at"][1].as_f64().unwrap()).distance(p) < 0.1;
    r["corners"].as_array().unwrap().iter().find(here).unwrap()["corner"].as_u64().unwrap()
}

/// The cutting line has a point at `(x, y)` (cm on the page).
fn cuts_through(t: &Sheet, id: NodeId, x: f64, y: f64) -> bool {
    let d = t.doc();
    let line = piece_of(&d, id).unwrap().cutting.unwrap();
    d.node(line).unwrap().path_data().unwrap().subpaths[0].anchors.iter().any(|a| a.p.distance(cm(x, y)) < 0.01)
}

/// A half piece with its fold on the left, and 75° of cloth at the bottom right.
const HALF: [(f64, f64); 4] = [(30.0, 0.0), (40.0, 0.0), (48.0, 30.0), (30.0, 30.0)];

#[test]
fn a_chosen_corner_is_drawn_saved_and_taken_back_and_old_notes_stay_as_they_were() {
    let mut t = sheet();
    // 45° of cloth at (50, 0); the long side gets 1.5 cm.
    let id = piece(&mut t, &[(30.0, 0.0), (50.0, 0.0), (30.0, 20.0)]);
    t.run("schnitt.allowance", json!({"id": id.0, "seams": [{"seam": 1, "width": 1.5}]}));
    let note = |t: &Sheet| given_of(t.doc().node(id).unwrap()).unwrap();
    let text = |t: &Sheet| vectorcraft_tools::schnitt::bridge::given_text(&note(t));
    // Without a choice the note is as documents have it that know nothing of corners.
    assert!(text(&t).split(';').all(|seam| seam.split(' ').count() == 3), "{}", text(&t));
    let corner = corner_at(&mut t, id, 50.0, 0.0);
    let squared = (50.0 + 1.5 * 2f64.sqrt(), -1.0);
    assert!(!cuts_through(&t, id, squared.0, squared.1));
    let steps = t.undo_steps();
    let r = t.run("schnitt.allowance", json!({"id": id.0, "corners": [{"corner": corner, "kind": "squareFirst"}]}));
    assert_eq!(t.undo_steps(), steps + 1);
    let of = r["corners"].as_array().unwrap().iter().find(|c| c["corner"] == corner).unwrap();
    assert_eq!((of["kind"].as_str(), of["chosen"].as_bool()), (Some("squareFirst"), Some(true)));
    assert!(cuts_through(&t, id, squared.0, squared.1), "squared on the cutting line");
    // Another width keeps the choice.
    t.run("schnitt.allowance", json!({"id": id.0, "all": 2}));
    assert_eq!(chosen(&t, id).len(), 1);
    assert!(cuts_through(&t, id, 50.0 + 2.0 * 2f64.sqrt(), -2.0));
    t.run("edit.undo", json!({}));
    t.run("edit.undo", json!({}));
    assert!(chosen(&t, id).is_empty() && !cuts_through(&t, id, squared.0, squared.1));
    t.run("edit.redo", json!({}));
    let saved = t.run("document.export", json!({"format": "vectorcraft"}))["dataBase64"].clone();
    let was = chosen(&t, id);
    t.s = Session::new();
    t.run("document.open", json!({"name": "probe.vectorcraft", "dataBase64": saved}));
    assert_eq!(chosen(&t, id), was);
    assert!(cuts_through(&t, id, squared.0, squared.1));
    // The copy laid out on paper has it too.
    let noted = |t: &Sheet| {
        let mut all = 0;
        t.doc().walk(|n| all += usize::from(given_of(n).is_some_and(|g| g.iter().any(|g| g.corner == Some(Corner::SquareToFirst)))));
        all
    };
    t.run("schnitt.layout", json!({"sheet": "A2"}));
    assert_eq!(noted(&t), 2);
    t.run("edit.undo", json!({}));
    // Back to the usual one.
    t.run("schnitt.allowance", json!({"id": id.0, "corners": [{"corner": corner, "kind": "auto"}]}));
    assert!(chosen(&t, id).is_empty() && !cuts_through(&t, id, squared.0, squared.1));
    assert!(t.s.execute("schnitt.allowance", &json!({"id": id.0, "corners": [{"corner": 9, "kind": "blunt"}]})).is_err());
    assert!(t.s.execute("schnitt.allowance", &json!({"id": id.0, "corners": [{"corner": 0, "kind": "round"}]})).is_err());
}

#[test]
fn an_inner_corner_says_that_it_cannot_be_squared() {
    let mut t = sheet();
    let id = piece(&mut t, &[(30.0, 0.0), (40.0, 6.0), (50.0, 0.0), (40.0, 25.0)]);
    let corner = corner_at(&mut t, id, 40.0, 6.0);
    let before = t.doc();
    let r = t.run("schnitt.allowance", json!({"id": id.0, "corners": [{"corner": corner, "kind": "squareFirst"}]}));
    assert!(r["warning"].as_str().unwrap().contains("cannot be made"), "{r}");
    let line = |d: &vectorcraft_doc::Document| d.node(piece_of(d, id).unwrap().cutting.unwrap()).unwrap().path_data().cloned();
    assert_eq!(line(&t.doc()), line(&before));
}

#[test]
fn chosen_corners_stay_through_unfolding_dividing_and_turning() {
    let mut t = sheet();
    let id = piece(&mut t, &HALF);
    let corner = corner_at(&mut t, id, 48.0, 30.0);
    t.run("schnitt.allowance", json!({"id": id.0, "corners": [{"corner": corner, "kind": "squareFirst"}]}));
    // Mirrored, the other seam comes first.
    let outline = piece_of(&t.doc(), id).unwrap().piece.outline;
    let fold = schnitt_kern::measure::seams(&outline).iter().position(|s| (s.start.x - s.end.x).abs() < 1e-6).unwrap();
    t.run("schnitt.unfold", json!({"id": id.0, "seam": fold}));
    let both = chosen(&t, id);
    assert_eq!(both.len(), 2, "{both:?}");
    // The unfolded piece may have moved: the corner on the right is the one that was chosen.
    let mut sides = both.clone();
    sides.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
    assert_eq!((sides[0].1, sides[1].1), (Corner::SquareToSecond, Corner::SquareToFirst));
    assert!((sides[1].0.x - sides[0].0.x - 36.0).abs() < 1e-6, "{sides:?}");
    // Divided down the middle, each part keeps its own.
    let whole = piece_of(&t.doc(), id).unwrap().piece.outline;
    let xs: Vec<f64> = whole.nodes.iter().map(|n| n.p.x).collect();
    let middle = 0.5 * (xs.iter().copied().fold(f64::MAX, f64::min) + xs.iter().copied().fold(f64::MIN, f64::max));
    let ys: Vec<f64> = whole.nodes.iter().map(|n| n.p.y).collect();
    let (top, bottom) = (ys.iter().copied().fold(f64::MAX, f64::min), ys.iter().copied().fold(f64::MIN, f64::max));
    let (x, a, b) = (middle * PT_PER_CM, top * PT_PER_CM, bottom * PT_PER_CM);
    let r = t.run("schnitt.split", json!({"id": id.0, "points": [[x, a], [x, b]]}));
    let mut kinds: Vec<Corner> = r["ids"].as_array().unwrap().iter().flat_map(|i| chosen(&t, NodeId(i.as_u64().unwrap()))).map(|c| c.1).collect();
    kinds.sort_by_key(|k| k.name());
    assert_eq!(kinds, vec![Corner::SquareToFirst, Corner::SquareToSecond]);
    // Turning the dart of the test piece keeps a corner that it does not touch.
    let all = t.run("schnitt.allowance", json!({"id": t.outline.0}));
    let cloth = |c: &&Value| c["inner"] == false && c["angle"].as_f64().unwrap() < 100.0;
    let lowest = |a: &&Value, b: &&Value| a["at"][1].as_f64().unwrap().total_cmp(&b["at"][1].as_f64().unwrap());
    let corner = all["corners"].as_array().unwrap().iter().filter(cloth).max_by(lowest).unwrap()["corner"].clone();
    t.run("schnitt.allowance", json!({"id": t.outline.0, "corners": [{"corner": corner, "kind": "blunt"}]}));
    let was = chosen(&t, t.outline);
    t.turn("percent", 100.0);
    let now = chosen(&t, t.outline);
    assert_eq!(now.len(), 1, "{was:?} {now:?}");
    assert_eq!((now[0].1, now[0].0.distance(was[0].0) < 1e-3), (Corner::Blunt, true), "{was:?} {now:?}");
}

#[test]
fn a_corner_is_clicked_and_shaped_with_the_mouse() {
    let mut t = sheet();
    let id = piece(&mut t, &[(30.0, 0.0), (50.0, 0.0), (30.0, 20.0)]);
    t.s.select_tool(TOOL, ViewInfo::default()).unwrap();
    t.click(cm(38.0, 3.0));
    let o = t.s.tool_options();
    assert_eq!((o["piece"].clone(), o["corners"].clone()), (json!(true), json!(0)));
    // Close to the corner, but not on its square, the seam is taken.
    t.click(cm(48.6, 0.0));
    assert_eq!((t.s.tool_options()["seams"].clone(), t.s.tool_options()["corners"].clone()), (json!(1), json!(0)));
    t.click(cm(50.0, 0.0));
    let o = t.s.tool_options();
    assert_eq!((o["seams"].clone(), o["corners"].clone(), o["corner"].clone()), (json!(0), json!(1), json!("extend")));
    assert!(o["possible"].as_array().unwrap().iter().any(|k| k == "square"), "{o}");
    t.option(TOOL, "corner", json!("square"));
    let squared = chosen(&t, id);
    assert_eq!(squared.len(), 1);
    t.overlays();
    let o = t.s.tool_options();
    assert_eq!((o["corners"].clone(), o["corner"].clone(), o["swap"].clone()), (json!(1), json!("square"), json!(true)), "{o}");
    t.option(TOOL, "do", json!("swapCorner"));
    assert_eq!(chosen(&t, id)[0].1, squared[0].1.swapped());
    // Both other corners at once, with Shift.
    t.click(cm(30.0, 0.0));
    let shift = Mods { shift: true, ..Mods::default() };
    t.event(PointerKind::Down, cm(30.0, 20.0), shift);
    t.event(PointerKind::Up, cm(30.0, 20.0), shift);
    assert_eq!(t.s.tool_options()["corners"], 2);
    t.option(TOOL, "corner", json!("blunt"));
    assert_eq!(chosen(&t, id).iter().filter(|c| c.1 == Corner::Blunt).count(), 2);
    t.overlays();
    assert_eq!(t.s.tool_options()["sharp"], true);
    t.option(TOOL, "do", json!("squareSharp"));
    let all = chosen(&t, id);
    assert!(all.iter().filter(|c| matches!(c.1, Corner::SquareToFirst | Corner::SquareToSecond)).count() == 2, "{all:?}");
    t.overlays();
    assert_eq!(t.s.tool_options()["sharp"], false);
}
