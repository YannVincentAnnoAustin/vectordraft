//! The window for the booklet on the test piece with a changed corner.

use craft::ui::contract::Role;
use egui::{Key, Modifiers, vec2};
use serde_json::json;

use super::super::export::SAVE_FOLDER;
use super::*;
use crate::tests::panel_harness::Panel;

/// The test piece in two steps, the second of them with a round corner.
fn app() -> VectorcraftApp {
    let mut app = crate::testing::windowed(VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default()));
    app.session.steps_by_default = true;
    let outline = app.run("schnitt.testPiece", json!({})).unwrap()["outline"].as_u64().unwrap();
    let doc = app.session.active().unwrap().doc.clone();
    let corner = doc.node(vectorcraft_doc::NodeId(outline)).unwrap().path_data().unwrap().subpaths[0].anchors[0].p;
    app.run("schnitt.round", json!({ "id": outline, "corners": [[corner.x, corner.y]], "reach": 2.0 })).unwrap();
    app
}

fn window() -> (Panel, crate::tests::picks::Picker) {
    let mut app = app();
    let picker = crate::tests::picks::scripted(&mut app);
    let mut panel = Panel::new(app, crate::tests::picks::dialogs);
    panel.room(vec2(1280.0, 800.0));
    (panel, picker)
}

fn open_window(panel: &mut Panel) {
    let said = crate::menus::run_ui_command(&mut panel.app(), SAVE_FOLDER, &json!({})).unwrap().unwrap();
    assert_eq!(said["dialog"], KIND);
    for _ in 0..4 {
        panel.frame();
    }
}

fn is_open(panel: &Panel) -> bool {
    panel.app().dialogs().unwrap().with(|host| host.get_by_id::<FolderDialog>(dialog_id(KIND)).is_some())
}

fn step_names(panel: &Panel) -> Vec<String> {
    panel.app().session.active().unwrap().doc.artboards.iter().map(|a| a.name.clone()).collect()
}

#[test]
fn the_window_lists_the_steps_and_writes_the_chosen_ones() {
    let (mut panel, picker) = window();
    open_window(&mut panel);
    assert!(panel.shows("Pattern Step 1") && panel.shows("Pattern Step 2"));
    assert!(panel.shows("All steps fit at 1:4."));
    // The text of a step is changed here, and is the step's from then on.
    panel.click_role("Text of step 2", Role::TEXT_INPUT);
    panel.key(Key::A, Modifiers::COMMAND);
    panel.type_text("Ecke am Hals rund");
    panel.key(Key::Tab, Modifiers::NONE);
    panel.frame();
    assert_eq!(step_names(&panel)[1], "Ecke am Hals rund");
    panel.click_role("Pattern Step 1", Role::CHECK_BOX);
    panel.click_role("Export…", Role::BUTTON);
    panel.frame();
    assert_eq!(picker.requests().len(), 1);
    let path = std::env::temp_dir().join(format!("schnitt-{}-mappe.ai", std::process::id()));
    picker.answer_saved(&path.to_string_lossy(), None);
    let ctx = panel.app().ui_ctx.clone().unwrap();
    crate::tests::picks::poll(&mut panel.app(), &ctx);
    for _ in 0..4 {
        panel.frame();
    }
    let mut again = vectorcraft_engine::Session::new();
    again.execute("document.open", &json!({ "path": path.to_string_lossy() })).unwrap();
    std::fs::remove_file(&path).unwrap();
    let names: Vec<String> = again.active().unwrap().doc.artboards.iter().map(|a| a.name.clone()).collect();
    assert_eq!(names, ["Ecke am Hals rund"]);
    assert!(!is_open(&panel));
}

#[test]
fn without_a_chosen_step_nothing_can_be_written() {
    let (mut panel, picker) = window();
    open_window(&mut panel);
    for step in ["Pattern Step 1", "Pattern Step 2"] {
        panel.click_role(step, Role::CHECK_BOX);
    }
    panel.click_role("Export…", Role::BUTTON);
    panel.frame();
    assert!(is_open(&panel) && picker.requests().is_empty());
}

#[test]
fn the_advice_names_the_steps_that_do_not_fit() {
    let row = |number: u64, scale: Option<u64>| Row {
        index: number - 1,
        number,
        name: String::new(),
        was: String::new(),
        size: (40.0, 60.0),
        scale,
        chosen: true,
    };
    let said = |rows: &[Row]| advice(rows).into_iter().map(|(line, _)| line).collect::<Vec<_>>();
    let mut rows = vec![row(1, Some(3)), row(2, Some(5)), row(3, None)];
    let both = said(&rows);
    assert!(both.len() == 2 && both[0].contains("Step 3") && both[1].contains("Step 2") && both[1].contains("1:5"), "{both:?}");
    // What is not chosen counts for nothing.
    rows[1].chosen = false;
    rows[2].chosen = false;
    let fine = said(&rows);
    assert!(fine.len() == 2 && fine[0].contains("1:4") && fine[1].contains("1:3"), "{fine:?}");
}
