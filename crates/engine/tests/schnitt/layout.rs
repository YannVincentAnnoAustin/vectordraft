//! What laying out says before it lays out and after: finished pieces on other artboards that stay
//! where they are, and pieces without seam allowance. The pieces are invented.

use std::sync::Arc;

use craft_geom::Point;
use vectorcraft_doc::NodeId;

use super::*;

/// A blank document with no pattern piece in it: [`sheet`] puts one on the first artboard.
fn fresh() -> Sheet {
    let mut s = Session::new();
    s.execute("file.new", &json!({"width": 300, "height": 300})).unwrap();
    Sheet { s, outline: NodeId(0), tip: Point::ZERO, armhole: Point::ZERO }
}

/// An artboard at `x` (pt) from the top, `size` pt square. It becomes the active one.
fn board(t: &mut Sheet, x: f64, size: f64) -> u32 {
    t.run("artboard.new", json!({"x": x, "y": 0, "width": size, "height": size}));
    let id = t.doc().artboards.last().unwrap().id;
    t.s.doc_mut().unwrap().active_artboard = Some(id);
    id
}

/// A square piece of 5 cm on the artboard whose corner is at `x` (pt).
fn square(t: &mut Sheet, x: f64, at: (f64, f64)) -> NodeId {
    let p = |dx: f64, dy: f64| format!("{} {}", x + (at.0 + dx) * PT_PER_CM, (at.1 + dy) * PT_PER_CM);
    let d = format!("M{}L{}L{}L{}Z", p(0.0, 0.0), p(5.0, 0.0), p(5.0, 5.0), p(0.0, 5.0));
    let r = t.run("path.create", json!({ "d": d }));
    // A new path is selected; a layout takes the selection first, so the test starts without one.
    t.run("select.none", json!({}));
    NodeId(r["id"].as_u64().or_else(|| r["ids"][0].as_u64()).unwrap())
}

/// Gives a piece its name, as a pattern piece has it.
fn name(t: &mut Sheet, id: NodeId, to: &str) {
    let st = t.s.doc_mut().unwrap();
    Arc::make_mut(&mut st.doc).node_mut(id).unwrap().name = Some(to.into());
}

/// Gives a piece seam allowances of 1.5 cm on its first seam, so that it has some.
fn allow(t: &mut Sheet, id: NodeId) {
    t.run("schnitt.allowance", json!({"id": id.0, "seams": [{"seam": 0, "width": 1.5}]}));
}

/// The pairs of name and artboard name that `schnitt.sheets` reports as elsewhere.
fn elsewhere(t: &mut Sheet) -> Vec<(String, String)> {
    let r = t.run("schnitt.sheets", json!({}));
    r["elsewhere"].as_array().unwrap().iter().map(|e| (e["name"].as_str().unwrap().to_owned(), e["artboard"].as_str().unwrap().to_owned())).collect()
}

fn without(t: &mut Sheet) -> Vec<String> {
    let r = t.run("schnitt.sheets", json!({}));
    r["without_allowance"].as_array().unwrap().iter().map(|n| n.as_str().unwrap().to_owned()).collect()
}

fn board_name(t: &Sheet, id: u32) -> String {
    t.doc().artboards.iter().find(|a| a.id == id).unwrap().name.clone()
}

#[test]
fn a_piece_on_another_artboard_and_one_without_allowance_are_both_said() {
    let mut t = fresh();
    let first = board(&mut t, 5000.0, 1200.0);
    let beleg = square(&mut t, 5000.0, (1.0, 1.0));
    name(&mut t, beleg, "Beleg");
    let vorder = square(&mut t, 5000.0, (10.0, 1.0));
    name(&mut t, vorder, "Vorderteil");
    allow(&mut t, vorder);
    let second = board(&mut t, 10000.0, 1200.0);
    let armel = square(&mut t, 10000.0, (1.0, 1.0));
    name(&mut t, armel, "Ärmel");
    allow(&mut t, armel);
    t.s.doc_mut().unwrap().active_artboard = Some(first);

    // Before laying out: the same notes as the layout will give.
    assert_eq!(elsewhere(&mut t), vec![("Ärmel".to_owned(), board_name(&t, second))]);
    assert_eq!(without(&mut t), vec!["Beleg".to_owned()]);

    let r = t.run("schnitt.layout", json!({}));
    assert_eq!(r["elsewhere"], json!([{"name": "Ärmel", "artboard": board_name(&t, second)}]));
    assert_eq!(r["without_allowance"], json!(["Beleg"]));
    let said = r["notices"].as_array().unwrap();
    assert!(said[0].as_str().unwrap().contains("1 piece on another page is not laid out: Ärmel"), "{r}");
    assert!(said[1].as_str().unwrap().contains("Without seam allowance: Beleg"), "{r}");
    // Laid out anyway: the two pieces of the active artboard are on a sheet.
    assert_eq!(r["pieces"], json!(2));
}

#[test]
fn nothing_is_said_when_every_piece_is_on_the_artboard_and_has_allowance() {
    let mut t = fresh();
    let first = board(&mut t, 5000.0, 1200.0);
    for (i, at) in [(1.0, 1.0), (10.0, 1.0)].into_iter().enumerate() {
        let id = square(&mut t, 5000.0, at);
        name(&mut t, id, &format!("Teil {}", i + 1));
        allow(&mut t, id);
    }
    t.s.doc_mut().unwrap().active_artboard = Some(first);
    let r = t.run("schnitt.layout", json!({}));
    assert_eq!(r["elsewhere"], json!([]));
    assert_eq!(r["without_allowance"], json!([]));
    assert!(r.get("warning").is_none() && r["notices"] == json!([]), "{r}");
    assert!(elsewhere(&mut t).is_empty() && without(&mut t).is_empty());
}

#[test]
fn a_copy_already_on_the_sheets_under_the_same_name_is_not_missing() {
    let mut t = fresh();
    let first = board(&mut t, 5000.0, 1200.0);
    let vorder = square(&mut t, 5000.0, (1.0, 1.0));
    name(&mut t, vorder, "Vorderteil");
    allow(&mut t, vorder);
    board(&mut t, 10000.0, 1200.0);
    let armel = square(&mut t, 10000.0, (1.0, 1.0));
    name(&mut t, armel, "Ärmel");
    allow(&mut t, armel);

    // The sleeve goes onto a sheet first, so the front, still on its own page, is what is missing.
    t.run("schnitt.layout", json!({}));
    assert_eq!(elsewhere(&mut t), vec![("Vorderteil".to_owned(), board_name(&t, first))]);
    t.s.doc_mut().unwrap().active_artboard = Some(first);
    let r = t.run("schnitt.layout", json!({"add": true}));
    assert_eq!(r["elsewhere"], json!([]), "the sleeve is on a sheet already: {r}");
    assert!(r.get("warning").is_none() && r["notices"] == json!([]), "{r}");
}

#[test]
fn the_sheets_themselves_are_not_other_pages_but_a_piece_on_another_page_still_is() {
    let mut t = fresh();
    let first = board(&mut t, 5000.0, 1200.0);
    let vorder = square(&mut t, 5000.0, (1.0, 1.0));
    name(&mut t, vorder, "Vorderteil");
    allow(&mut t, vorder);
    let second = board(&mut t, 10000.0, 1200.0);
    let armel = square(&mut t, 10000.0, (1.0, 1.0));
    name(&mut t, armel, "Ärmel");
    t.s.doc_mut().unwrap().active_artboard = Some(first);

    let r = t.run("schnitt.layout", json!({}));
    let sheet_boards: Vec<String> = r["artboards"].as_array().unwrap().iter().map(|b| b["name"].as_str().unwrap().to_owned()).collect();
    // Only the sleeve is missing: the copies on the sheets are not pieces of other pages.
    assert_eq!(elsewhere(&mut t), vec![("Ärmel".to_owned(), board_name(&t, second))]);
    assert!(!sheet_boards.is_empty());
    assert!(elsewhere(&mut t).iter().all(|(_, b)| !sheet_boards.contains(b)));
}

#[test]
fn a_piece_given_zero_on_every_side_is_not_said_to_lack_allowance() {
    let mut t = fresh();
    let first = board(&mut t, 5000.0, 1200.0);
    let id = square(&mut t, 5000.0, (1.0, 1.0));
    name(&mut t, id, "Futter");
    t.run("schnitt.allowance", json!({"id": id.0, "all": 0.0}));
    t.s.doc_mut().unwrap().active_artboard = Some(first);
    assert!(without(&mut t).is_empty(), "a width of 0 is a choice, not a missing one");
}
