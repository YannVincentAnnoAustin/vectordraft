//! Line profiles: what lines look like and what they are for. The shapes are invented.

use vectorcraft_doc::{Dash, LineCap, LineJoin};
use vectorcraft_tools::schnitt::profile::{Role, role_of};

use super::*;

/// The colour, width and dashes of line `id`.
fn look(t: &Sheet, id: NodeId) -> (String, f64, Vec<f64>) {
    let d = t.doc();
    let s = d.node(id).unwrap().appearance.stroke().unwrap().clone();
    (s.paint.color().unwrap().to_hex(), s.width, s.dash.map(|d| d.pattern).unwrap_or_default())
}

fn role(t: &Sheet, id: NodeId) -> Role {
    role_of(t.doc().node(id).unwrap())
}

fn select(t: &mut Sheet, ids: &[NodeId]) {
    t.run("select.set", json!({ "ids": ids.iter().map(|i| i.0).collect::<Vec<_>>() }));
}

/// Give `ids` the profile `name`.
fn give(t: &mut Sheet, ids: &[NodeId], name: &str) -> Value {
    t.run("schnitt.profile", json!({ "name": name, "ids": ids.iter().map(|i| i.0).collect::<Vec<_>>() }))
}

fn why(t: &mut Sheet, id: &str, p: Value) -> String {
    t.s.execute(id, &p).unwrap_err().to_string()
}

fn profile(t: &mut Sheet, name: &str) -> Value {
    let all = t.run("schnitt.profiles", json!({}));
    all["profiles"].as_array().unwrap().iter().find(|p| p["name"] == name).cloned().unwrap_or_default()
}

fn current(t: &mut Sheet) -> Value {
    t.run("schnitt.profiles", json!({}))["current"].clone()
}

/// An empty page.
fn page() -> Sheet {
    let mut t = sheet();
    t.run("edit.undo", json!({}));
    t
}

/// A box of 20 × 30 cm of four lines, and a fifth across its middle.
fn boxed(t: &mut Sheet) -> ([NodeId; 4], NodeId) {
    let c = [cm(0.0, 0.0), cm(20.0, 0.0), cm(20.0, 30.0), cm(0.0, 30.0)];
    let sides = [0, 1, 2, 3].map(|i| drawn_line(t, c[i], c[(i + 1) % 4]));
    (sides, drawn_line(t, cm(0.0, 15.0), cm(20.0, 15.0)))
}

/// The pieces of the draft taken at `at`: how large the first is (cm²), and what the command says.
fn taken(t: &mut Sheet, at: Point) -> (f64, Value) {
    let r = t.run("schnitt.take", json!({ "at": [at.x, at.y] }));
    let area = t.area_of(&r["pieces"][0]["outline"]);
    (area, r)
}

#[test]
fn a_profile_changes_how_lines_look_in_one_step_and_nothing_else() {
    let mut t = page();
    let (sides, middle) = boxed(&mut t);
    let group = NodeId(t.run("object.group", json!({ "ids": [sides[0].0, sides[1].0] }))["id"].as_u64().unwrap());
    let shape = |t: &Sheet, id: NodeId| t.doc().node(id).unwrap().geometric_bounds();
    let (before, steps) = (sides.map(|id| shape(&t, id)), t.undo_steps());
    let doc = t.doc();
    select(&mut t, &[group, middle]);
    let r = t.run("schnitt.profile", json!({ "name": "Construction Line" }));
    assert_eq!((r["ids"].as_array().unwrap().len(), r["warning"].is_null(), t.undo_steps()), (3, true, steps + 1), "{r}");
    assert_eq!(sides.map(|id| shape(&t, id)), before);
    let (_, width, dash) = look(&t, sides[0]);
    assert!(width < look(&t, sides[2]).1 && !dash.is_empty(), "{width} {dash:?}");
    assert_eq!((role(&t, middle), role(&t, sides[2]), current(&mut t)), (Role::Construction, Role::Main, json!("Construction Line")));

    // Chosen again it changes nothing. With an unlike line in the selection no profile is the current one.
    t.run("schnitt.profile", json!({ "name": "hilfslinie" }));
    assert_eq!(t.undo_steps(), steps + 1);
    select(&mut t, &[group, sides[2]]);
    assert_eq!(current(&mut t), Value::Null);
    t.run("edit.undo", json!({}));
    assert_eq!(t.doc().node(middle), doc.node(middle));
}

#[test]
fn a_profile_says_which_lines_bound_a_piece_whatever_their_dashes() {
    let mut t = page();
    let (sides, middle) = boxed(&mut t);
    let on = cm(5.0, 5.0);
    let half = taken(&mut t, on).0;
    for name in ["Construction Line", "Cutting Line"] {
        give(&mut t, &[middle], name);
        // Solid or not: it bounds nothing.
        t.run("stroke.set", json!({ "ids": [middle.0], "dash": [] }));
        assert!(look(&t, middle).2.is_empty());
        near(taken(&mut t, on).0, 2.0 * half, 1e-6);
    }
    // A dashed main line does.
    t.run("schnitt.profileSet", json!({ "name": "Main Line", "dash": [6, 3] }));
    give(&mut t, &[sides[0], sides[1], sides[2], sides[3], middle], "Main Line");
    assert!(!look(&t, middle).2.is_empty());
    near(taken(&mut t, on).0, half, 1e-6);
    // Without a profile a dashed line stays a construction line.
    let mut t = page();
    let (_, middle) = boxed(&mut t);
    dashed(&mut t, middle);
    near(taken(&mut t, on).0, 2.0 * half, 1e-6);
}

/// Dash line `id` by hand.
fn dashed(t: &mut Sheet, id: NodeId) {
    t.s.edit("Dash", |d, _| {
        d.node_mut(id).unwrap().appearance.stroke_mut().unwrap().dash = Some(Dash { pattern: vec![5.0, 3.0], ..Dash::default() });
        Ok(())
    })
    .unwrap();
}

#[test]
fn lines_taken_out_of_a_draft_keep_look_and_profile() {
    let mut t = page();
    let (sides, middle) = boxed(&mut t);
    t.run("schnitt.profileSet", json!({ "name": "Main Line", "color": "#aa2200", "width": 2 }));
    give(&mut t, &sides, "Main Line");
    give(&mut t, &[middle], "Cutting Line");
    let (_, r) = taken(&mut t, cm(5.0, 5.0));
    let outline = NodeId(r["pieces"][0]["outline"].as_u64().unwrap());
    assert_eq!((look(&t, outline), role(&t, outline)), (look(&t, sides[0]), Role::Main));
    let doc = t.doc();
    let piece = vectorcraft_tools::schnitt::bridge::piece_of(&doc, outline).unwrap();
    let copies: Vec<NodeId> = piece.lines.iter().map(|l| l.0).collect();
    assert_eq!(copies.len(), 1);
    assert_eq!((look(&t, copies[0]), role(&t, copies[0])), (look(&t, middle), Role::Cut));
}

#[test]
fn marks_and_cutting_lines_keep_their_look_and_an_outline_that_is_none_is_told() {
    let mut t = sheet();
    let piece = t.outline;
    t.run("schnitt.allowance", json!({ "id": piece.0, "all": 1 }));
    t.run("schnitt.mark", json!({ "id": piece.0, "kind": "grain", "at": [cm(8.0, 25.0).x, cm(8.0, 25.0).y] }));
    // The cutting line and the grain line.
    let others = |t: &Sheet| {
        use vectorcraft_tools::schnitt::bridge::{is_cutting_line, is_mark};
        let d = t.doc();
        let group = d.node(d.parent_of(piece).unwrap()).unwrap();
        group.children().unwrap().iter().filter(|n| is_cutting_line(n) || is_mark(n)).map(|n| (**n).clone()).collect::<Vec<_>>()
    };
    let before = others(&t);
    assert_eq!(before.len(), 2);
    let group = t.doc().parent_of(piece).unwrap();
    let ok = give(&mut t, &[group], "Main Line");
    assert!(ok["warning"].is_null() && others(&t) == before, "{ok}");
    let marks: Vec<NodeId> = before.iter().map(|n| n.id).collect();
    let said = why(&mut t, "schnitt.profile", json!({ "name": "Main Line", "ids": [marks[0].0] }));
    assert!(said.contains("Only lines take a line profile"), "{said}");

    let r = give(&mut t, &[piece], "Cutting Line");
    assert!(r["warning"].as_str().unwrap().contains("no pattern piece any more"), "{r}");
    assert!(t.s.execute("schnitt.measure", &json!({ "id": piece.0 })).is_err());
    give(&mut t, &[piece], "Main Line");
    t.run("schnitt.measure", json!({ "id": piece.0 }));
}

#[test]
fn a_saved_profile_has_the_look_and_the_role_of_its_line() {
    let mut t = page();
    let (sides, middle) = boxed(&mut t);
    t.s.edit("Look", |d, _| {
        let s = d.node_mut(middle).unwrap().appearance.stroke_mut().unwrap();
        (s.width, s.cap, s.join) = (3.0, LineCap::Round, LineJoin::Bevel);
        s.dash = Some(Dash { pattern: vec![9.0, 4.0], ..Dash::default() });
        Ok(())
    })
    .unwrap();
    let doc = t.doc();
    let r = t.run("schnitt.profileSave", json!({ "name": "  Saum   innen ", "id": middle.0 }));
    assert_eq!((r["name"].as_str(), r["role"].as_str()), (Some("Saum innen"), Some("construction")), "{r}");
    assert_eq!(t.doc(), doc, "the line stays as it is");
    give(&mut t, &[sides[0]], "saum innen");
    assert_eq!((look(&t, sides[0]), role(&t, sides[0])), (look(&t, middle), Role::Construction));

    // Changed and renamed, it is still the profile of its line, which looks as before until it is chosen again.
    let was = look(&t, sides[0]);
    t.run("schnitt.profileSet", json!({ "name": "Saum innen", "newName": "Saum", "width": 4 }));
    select(&mut t, &[sides[0]]);
    assert_eq!((look(&t, sides[0]), current(&mut t)), (was, json!("Saum")));
    t.run("schnitt.profile", json!({ "name": "Saum" }));
    near(look(&t, sides[0]).1, 4.0, 1e-9);

    // Another document has it as well, and so has the program when it starts again.
    t.run("file.new", json!({}));
    assert_eq!(profile(&mut t, "Saum")["width"], 4.0);
    let kept: Prefs = serde_json::from_value(serde_json::to_value(&t.s.prefs).unwrap()).unwrap();
    assert_eq!(kept.line_profiles, t.s.prefs.line_profiles);
    t.run("schnitt.profileDelete", json!({ "name": "Saum" }));
    assert_eq!(profile(&mut t, "Saum"), Value::Null);
}

#[test]
fn names_and_looks_that_cannot_be_are_refused() {
    let mut t = page();
    let (sides, middle) = boxed(&mut t);
    let save = |t: &mut Sheet, name: &str| why(t, "schnitt.profileSave", json!({ "name": name, "id": middle.0 }));
    t.run("schnitt.profileSave", json!({ "name": "Naht", "id": middle.0 }));
    assert!(save(&mut t, "  ").contains("Give the line profile a name"));
    assert!(save(&mut t, &"x".repeat(200)).contains("too long"));
    for name in ["NAHT", "main line", "Schnittlinie"] {
        assert!(save(&mut t, name).contains("already a line profile"), "{name}");
    }
    give(&mut t, &[sides[0]], "Cutting Line");
    let ids = json!([sides[0].0, middle.0]);
    t.run("select.set", json!({ "ids": ids }));
    assert!(why(&mut t, "schnitt.profileSave", json!({ "name": "Beide" })).contains("look different"));
    assert!(why(&mut t, "schnitt.profileSet", json!({ "name": "Naht", "width": 0 })).contains("The width must"));
    assert!(why(&mut t, "schnitt.profileSet", json!({ "name": "Naht", "dash": [0, 0] })).contains("The dashes must"));
    assert!(why(&mut t, "schnitt.profileSet", json!({ "name": "Main Line", "newName": "X" })).contains("keeps its name"));
    assert!(why(&mut t, "schnitt.profileDelete", json!({ "name": "Main Line" })).contains("stays"));
    assert!(why(&mut t, "schnitt.profile", json!({ "name": "Nirgends" })).contains("no line profile called Nirgends"));

    // A changed built-in one goes back to its first look.
    let first = profile(&mut t, "Main Line");
    t.run("schnitt.profileSet", json!({ "name": "Main Line", "width": 7 }));
    assert_ne!(profile(&mut t, "Main Line"), first);
    t.run("schnitt.profileSet", json!({ "name": "Main Line", "reset": true }));
    assert_eq!(profile(&mut t, "Main Line"), first);

    // There is an end to how many there can be.
    let refused = (0..1000).find_map(|i| t.s.execute("schnitt.profileSave", &json!({ "name": format!("P{i}"), "id": middle.0 })).err());
    assert!(refused.unwrap().to_string().contains("Delete one first"));
}

#[test]
fn without_a_line_to_change_it_is_said_why() {
    let mut t = page();
    let (sides, middle) = boxed(&mut t);
    t.run("select.none", json!({}));
    assert!(why(&mut t, "schnitt.profile", json!({ "name": "Main Line" })).contains("Select one or more lines"));
    assert!(t.s.takes_line_profile().is_err());
    t.s.edit("Lock", |d, _| {
        d.node_mut(middle).unwrap().locked = true;
        Ok(())
    })
    .unwrap();
    assert!(why(&mut t, "schnitt.profile", json!({ "name": "Main Line", "ids": [middle.0] })).contains("locked"));
    let before = look(&t, middle);
    let r = give(&mut t, &[middle, sides[0]], "Cutting Line");
    assert!(r["warning"].as_str().unwrap().contains("stayed as they are"), "{r}");
    assert_eq!(look(&t, middle), before);
}

#[test]
fn stored_profiles_that_cannot_be_read_leave_the_built_in_ones() {
    let good = {
        let mut t = page();
        let id = boxed(&mut t).1;
        t.run("schnitt.profileSave", json!({ "name": "Naht", "id": id.0 }));
        serde_json::to_value(&t.s.prefs.line_profiles).unwrap()["saved"][0].clone()
    };
    let mut wide = good.clone();
    (wide["name"], wide["look"]["width"]) = (json!("Breit"), json!(-5));
    let mut main = good.clone();
    main["name"] = json!("Main Line");
    for (stored, saved) in [
        (json!("rubbish"), 0),
        (json!({ "changed": [["main", 5], 3], "saved": 7 }), 0),
        (json!({ "saved": [good, good, wide, main, null, { "name": "Leer" }] }), 1),
    ] {
        let prefs: Prefs = serde_json::from_value(json!({ "lineProfiles": stored })).unwrap();
        let mut s = Session::new();
        s.prefs = prefs;
        assert_eq!(s.line_profiles().iter().filter(|p| p.built_in && !p.changed).count(), 3, "{stored}");
        assert_eq!(s.line_profiles().len(), 3 + saved, "{stored}");
    }
}
