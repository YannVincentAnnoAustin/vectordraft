//! Line profiles: the submenu, the dialog that saves one, and the list that changes them.

use craft::ui::dialog::dialog_id;
use serde_json::{Value, json};
use vectorcraft_engine::Session;

use super::preset_manager::{ManagerAction, ManagerEvent, PresetManager};
use super::tests_export::{cancel, confirm, fields, frame, kind, set, try_confirm};
use crate::VectorcraftApp;
use crate::menus;
use crate::schnitt::profiles::{APPLY, MANAGE, NAME, SAVE};

/// An app with two lines, the first of them selected.
fn app() -> (VectorcraftApp, [u64; 2]) {
    let mut app = crate::testing::windowed(VectorcraftApp::new(Session::new(), Default::default()));
    app.run("file.new", json!({ "width": 400, "height": 300 })).unwrap();
    let ids = ["M20 20L200 20", "M20 90L200 120"].map(|d| app.run("path.create", json!({ "d": d })).unwrap()["id"].as_u64().unwrap());
    select(&mut app, &ids[..1]);
    (app, ids)
}

fn select(app: &mut VectorcraftApp, ids: &[u64]) {
    app.run("select.set", json!({ "ids": ids })).unwrap();
}

/// The rows of the canvas menu's submenu: the label, and whether it is ticked.
fn rows(app: &VectorcraftApp) -> Vec<(String, bool)> {
    let all = menus::context_entries(app).into_iter().filter(|e| e.path == [NAME]);
    all.map(|e| (e.label.clone(), e.command.is_some_and(|id| menus::checked(app, &id, &e.params) == Some(true)))).collect()
}

/// Choose the row `label` of the canvas menu's submenu.
fn choose(app: &mut VectorcraftApp, label: &str) {
    let row = menus::context_entries(app).into_iter().find(|e| e.path == [NAME] && e.label == label).expect("the row is there");
    menus::invoke(app, row.command.as_deref().unwrap(), row.params);
    frame(app);
}

fn ticked(app: &VectorcraftApp) -> Vec<String> {
    rows(app).into_iter().filter(|r| r.1).map(|r| r.0).collect()
}

fn undo_steps(app: &VectorcraftApp) -> usize {
    app.session.active().unwrap().history.undo.len()
}

#[test]
fn a_right_click_gives_the_selected_lines_a_profile_and_ticks_it() {
    let (mut app, ids) = app();
    assert!(rows(&app).len() >= 5 && ticked(&app).is_empty(), "{:?}", rows(&app));
    select(&mut app, &ids);
    let steps = undo_steps(&app);
    choose(&mut app, "Construction Line");
    assert_eq!((ticked(&app), undo_steps(&app)), (vec!["Construction Line".to_owned()], steps + 1));
    // With another profile on one of them, none is ticked.
    select(&mut app, &ids[..1]);
    choose(&mut app, "Cutting Line");
    assert_eq!(ticked(&app), ["Cutting Line"]);
    select(&mut app, &ids);
    assert!(ticked(&app).is_empty());

    // The menu bar has the same, greyed out without a line.
    let in_bar = |app: &VectorcraftApp| {
        let all = menus::menu_entries(app).into_iter().filter(|e| e.path.last().is_some_and(|p| p == NAME));
        all.map(|e| (e.command.unwrap_or_default(), e.enabled)).collect::<Vec<_>>()
    };
    assert!(in_bar(&app).iter().filter(|e| e.0 == APPLY).count() == 3 && in_bar(&app).iter().all(|e| e.1), "{:?}", in_bar(&app));
    app.run("select.none", json!({})).unwrap();
    assert!(rows(&app).is_empty());
    assert!(in_bar(&app).iter().all(|e| e.1 == (e.0 == MANAGE)), "{:?}", in_bar(&app));
}

#[test]
fn the_dialog_asks_for_a_name_until_it_is_one() {
    let (mut app, ids) = app();
    app.run("stroke.set", json!({ "ids": ids[..1], "weight": 3 })).unwrap();
    // Lines that look different are told before anything is asked.
    select(&mut app, &ids);
    assert!(app.run(SAVE, json!({})).unwrap_err().contains("look different"));
    assert!(kind(&app).is_none());

    select(&mut app, &ids[..1]);
    choose(&mut app, "Save as New Line Profile…");
    assert!(kind(&app).is_some());
    for (name, why) in [("  ", "a name"), ("Main Line", "already")] {
        set(&mut app, "name", json!(name));
        assert!(try_confirm(&mut app).unwrap_err().contains(why), "{name}");
    }
    // A name may look like a menu item that opens a dialog, or like a word of the interface.
    set(&mut app, "name", json!("Layers…"));
    confirm(&mut app);
    assert!(kind(&app).is_none(), "{}", app.ui.status);
    assert!(rows(&app).iter().any(|r| r.0 == "Layers…"), "{:?}", rows(&app));
    select(&mut app, &ids[1..]);
    choose(&mut app, "Layers…");
    assert_eq!((ticked(&app), kind(&app)), (vec!["Layers…".to_owned()], None));

    // Cancelled, nothing is saved.
    let before = app.session.prefs.line_profiles.clone();
    choose(&mut app, "Save as New Line Profile…");
    set(&mut app, "name", json!("Nie"));
    cancel(&mut app);
    assert_eq!(app.session.prefs.line_profiles, before);
}

fn press(app: &mut VectorcraftApp, action: ManagerAction) {
    let id = dialog_id(kind(app).unwrap());
    app.dialogs().unwrap().with(|h| h.get_mut_by_id::<PresetManager>(id).unwrap().queue(ManagerEvent::Action(action)));
    frame(app);
}

fn edit(app: &mut VectorcraftApp, field: &str, v: Value) {
    set(app, field, v);
    frame(app);
}

#[test]
fn the_list_changes_renames_resets_and_deletes_profiles() {
    let (mut app, _) = app();
    app.run("schnitt.profileSave", json!({ "name": "Naht" })).unwrap();
    choose(&mut app, "Naht");
    let (steps, doc) = (undo_steps(&app), app.session.active().unwrap().doc.clone());
    choose(&mut app, "Manage Line Profiles…");
    // It opens on the profile of the selection.
    assert_eq!((fields(&app)["selected"].clone(), fields(&app)["dashed"].clone()), (json!("Naht"), json!(false)));
    // The ends and corners are as the rows and the command have them.
    let known = |v: &Value, all: &[&str]| v.as_str().is_some_and(|v| all.contains(&v));
    assert!(
        known(&fields(&app)["cap"], &["butt", "round", "square"]) && known(&fields(&app)["join"], &["miter", "round", "bevel"]),
        "{}",
        fields(&app)
    );
    edit(&mut app, "width", json!(2.5));
    edit(&mut app, "dashed", json!(true));
    edit(&mut app, "name", json!("Saum"));
    let saved = |app: &VectorcraftApp, name: &str| app.session.line_profile(name);
    let saum = saved(&app, "Saum").unwrap();
    assert!((saum.look.width - 2.5).abs() < 1e-9 && saum.look.dash.is_some() && saved(&app, "Naht").is_none());
    // The document is as it was.
    assert!(undo_steps(&app) == steps && app.session.active().unwrap().doc == doc);
    press(&mut app, ManagerAction::Delete);
    assert!(saved(&app, "Saum").is_none());

    edit(&mut app, "selected", json!("Main Line"));
    edit(&mut app, "color", json!([0.8, 0.0, 0.0]));
    assert!(saved(&app, "Main Line").unwrap().changed, "{}", app.ui.status);
    press(&mut app, ManagerAction::Reset);
    assert!(!saved(&app, "Main Line").unwrap().changed);
}
