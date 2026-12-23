use super::*;
use crate::VectorcraftApp;
use crate::state::UiState;
use crate::tests::panel_harness::Panel;
use serde_json::{Value, json};

fn app() -> VectorcraftApp {
    VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default())
}

/// The ids of the buttons the Tools panel shows, one list per button.
fn buttons(app: &VectorcraftApp) -> Vec<Vec<&'static str>> {
    crate::toolbar::slots(app).into_iter().map(|(_, slot)| slot).collect()
}

/// The panels the layout in use shows, from the window's end edge, and whether a column is collapsed to icons.
fn panels(ui: &UiState) -> (Vec<String>, bool) {
    let layout = crate::panel_docking::layout_of(ui);
    let shown = layout.panels().into_iter().filter(|p| !["canvas", "tools"].contains(&p.as_str())).cloned().collect();
    (shown, serde_json::to_string(layout).unwrap().contains(r#""iconic":true"#))
}

#[test]
fn each_area_shows_its_own_tools_one_to_a_button() {
    let mut app = app();
    let mut seen = Vec::new();
    for (area, own) in [
        (Area::Drafting, &[turn::ID, sleeve::ID, crate::schnitt::CHOOSE_BLOCK, STEP, "pen"][..]),
        (Area::Pieces, &[allowance::ID, marks::ID][..]),
        (Area::Layout, &[LAY_OUT, SAVE_PDF, PRINT][..]),
    ] {
        app.run("window.workspace", json!({ "name": area.name() })).unwrap();
        let shown = buttons(&app);
        assert!(shown.iter().all(|slot| slot.len() == 1), "{area:?}: {shown:?}");
        let shown = shown.concat();
        assert!(own.iter().all(|id| shown.contains(id)), "{area:?}: {shown:?}");
        assert!(["selection", "type", "measure", "hand", "zoom"].iter().all(|id| shown.contains(id)), "{area:?}: {shown:?}");
        // Nothing for illustration.
        for id in ["paintbrush", "blobBrush", "gradient", "mesh", "symbolSprayer", "columnGraph", "eyedropper", "shapeBuilder"] {
            assert!(tool_info(id).is_some() && !shown.contains(&id), "{area:?} has {id}");
        }
        assert_eq!(panels(&app.ui), (vec!["schnitt".to_owned(), "properties".into(), "layers".into()], false), "{area:?}");
        seen.push(shown);
    }
    assert!(!seen[1].contains(&turn::ID) && !seen[2].contains(&allowance::ID), "an area leaves the tools of the others out");
}

/// A tool named before it exists is left out; every other id of the lists is a tool or a command.
#[test]
fn every_id_of_the_lists_is_known_but_the_label_tool_while_it_is_missing() {
    for (_, ids) in Area::ALL.iter().flat_map(|a| a.groups()) {
        for id in *ids {
            assert!(button(id).is_some() || *id == "schnittLabel", "{id}");
        }
    }
    assert_eq!(button("noSuchTool"), None);
}

/// A command's button has an icon that exists, and it does not share a slot number with a tool or another command.
#[test]
fn a_commands_button_has_an_icon_and_a_slot_of_its_own() {
    let mut slots: Vec<_> = vectorcraft_tools::catalog::all_tools().map(|t| crate::toolbar::slot_id(t.id)).collect();
    for (id, icon) in COMMANDS {
        assert!(command_button(id).is_some());
        slots.push(crate::toolbar::slot_id(id));
        let own = crate::icon_data::ICONS.iter().any(|(name, _)| *name == icon);
        assert!(own || icon == "printer", "{icon}");
    }
    let all = slots.len();
    slots.sort_unstable();
    slots.dedup();
    assert_eq!(slots.len(), all);
}

/// A state saved by the version before the areas: the workspace Essentials, with panels moved about, and one of the
/// user's own.
fn old_state(current: &str) -> UiState {
    let mut app = app();
    crate::workspaces::switch(&mut app, "Essentials").unwrap();
    app.run("window.panel", json!({ "panel": "color" })).unwrap();
    crate::workspaces::save_as(&mut app.ui, "Meine Anordnung").unwrap();
    crate::workspaces::switch(&mut app, "Essentials").unwrap();
    crate::workspaces::switch(&mut app, current).unwrap();
    app.ui.view.rulers = true;
    let mut state = serde_json::to_value(&app.ui).unwrap();
    state["workspaces"].as_object_mut().unwrap().remove("version");
    state.as_object_mut().unwrap().remove("toolbar_area");
    serde_json::from_value::<UiState>(state).unwrap().sanitized()
}

#[test]
fn a_profile_from_before_the_areas_opens_in_drafting() {
    let ui = old_state("Essentials");
    let fresh = UiState::default();
    assert_eq!(crate::workspaces::current_name(&ui), Area::Drafting.name());
    assert_eq!((ui.toolbar_area, ui.toolbar_advanced), (Some(Area::Drafting), false));
    assert_eq!(panels(&ui), panels(&fresh));
    assert!(ui.view.rulers, "what the user turned on stays on");
    assert!(crate::workspaces::names(&ui).iter().any(|n| n == "Meine Anordnung"), "a workspace of the user's own stays");
    // Saved again, it opens where it was left.
    let mut app = app();
    app.ui = ui;
    crate::workspaces::switch(&mut app, Area::Layout.name()).unwrap();
    let again = serde_json::from_value::<UiState>(serde_json::to_value(&app.ui).unwrap()).unwrap().sanitized();
    assert_eq!((crate::workspaces::current_name(&again), again.toolbar_area), (Area::Layout.name(), Some(Area::Layout)));
}

#[test]
fn a_workspace_of_the_users_own_stays_the_current_one() {
    let ui = old_state("Meine Anordnung");
    assert_eq!(crate::workspaces::current_name(&ui), "Meine Anordnung");
    assert_ne!(panels(&ui), panels(&UiState::default()));
}

#[test]
fn choosing_an_area_leaves_the_document_alone() {
    let mut app = app();
    app.run("schnitt.testPiece", json!({})).unwrap();
    let before = (app.session.active().unwrap().doc.clone(), app.session.active().unwrap().history.undo.len());
    for area in Area::ALL {
        app.run("window.workspace", json!({ "name": area.name() })).unwrap();
        let now = app.session.active().unwrap();
        assert!(now.doc == before.0 && now.history.undo.len() == before.1, "{area:?}");
    }
}

/// A tool the area entered has no button for is put down; one that both areas have stays.
#[test]
fn an_area_puts_down_the_tools_it_does_not_have() {
    let mut app = app();
    app.run("file.new", json!({})).unwrap();
    crate::workspaces::switch(&mut app, Area::Pieces.name()).unwrap();
    app.select_tool(allowance::ID);
    crate::workspaces::switch(&mut app, Area::Layout.name()).unwrap();
    assert_eq!(app.session.tool_id(), "selection");
    app.select_tool("measure");
    crate::workspaces::switch(&mut app, Area::Drafting.name()).unwrap();
    assert_eq!(app.session.tool_id(), "measure");
}

/// The three segments of the switch pick the areas by mouse and with the arrow keys, and say which is current.
#[test]
fn the_switch_picks_an_area_by_mouse_and_by_keyboard() {
    let mut panel = Panel::new(app(), crate::workspaces::switcher);
    let current = |panel: &Panel| crate::workspaces::current_name(&panel.app().ui).to_owned();
    assert_eq!(current(&panel), "Drafting");
    panel.click("Pattern Pieces");
    assert_eq!(current(&panel), "Pattern Pieces");
    panel.click("Layout");
    panel.focus("Layout");
    panel.key(egui::Key::ArrowLeft, egui::Modifiers::NONE);
    panel.key(egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(current(&panel), "Pattern Pieces");
    let read = panel.read_out().join("\n");
    assert!(["Drafting", "Pattern Pieces", "Layout"].iter().all(|name| read.contains(name)), "{read}");
}

/// The switch in the window's title bar, whose bar has keys of its own: the arrow keys and Space work there too, and
/// an area picked shows the panels that Tab hid.
#[test]
fn the_switch_works_in_the_title_bar_and_brings_hidden_panels_back() {
    let mut window = Panel::new(crate::testing::windowed(app()), |app, ui| app.ui(ui));
    window.room(egui::vec2(1440.0, 840.0));
    window.app().run("file.new", json!({})).unwrap();
    window.frame();
    window.frame();
    let current = |window: &Panel| crate::workspaces::current_name(&window.app().ui).to_owned();
    window.focus("Drafting");
    window.key(egui::Key::ArrowRight, egui::Modifiers::NONE);
    window.key(egui::Key::Space, egui::Modifiers::NONE);
    assert_eq!(current(&window), "Pattern Pieces");
    window.key(egui::Key::ArrowRight, egui::Modifiers::NONE);
    window.key(egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(current(&window), "Layout");

    let ctx = window.ctx().clone();
    // Another area, then the one already chosen.
    for area in ["Drafting", "Drafting"] {
        craft::ui::runtime::frame::request_chrome_toggle(&ctx, egui::ViewportId::ROOT, craft::ui::runtime::frame::ChromeToggle::Panels);
        window.frame();
        window.frame();
        assert!(!window.shows("Layers"), "Tab hides the panels");
        window.click(area);
        window.frame();
        window.frame();
        assert!(window.shows("Layers"), "the area's panels show");
    }
}

/// What the panel shows without a tool chosen follows the area.
#[test]
fn the_panel_shows_what_comes_next_in_the_area() {
    let mut panel = Panel::new(app(), crate::schnitt::body);
    panel.frame();
    assert!(panel.shows("Insert Basic Block…") && panel.shows("New Step") && !panel.shows("Lay Out Pieces"));
    crate::workspaces::switch(&mut panel.app(), Area::Layout.name()).unwrap();
    panel.frame();
    assert!(!panel.shows("Insert Basic Block…") && panel.shows("Lay Out Pieces"));
    crate::workspaces::switch(&mut panel.app(), Area::Pieces.name()).unwrap();
    panel.frame();
    assert!(!panel.shows("Insert Basic Block…") && !panel.shows("Lay Out Pieces"));
    panel.app().run("schnitt.testPiece", json!({})).unwrap();
    panel.app().run("tool.select", json!({ "tool": allowance::ID })).unwrap();
    panel.frame();
    assert!(panel.shows("Seam Allowance Tool"), "the chosen tool heads the panel");
}

/// Edit Toolbar changes one area's toolbar, commands included, and Reset brings it back.
#[test]
fn an_areas_toolbar_is_edited_on_its_own() {
    let mut app = app();
    let shipped = buttons(&app);
    app.run("toolbar.removeTool", json!({ "tool": STEP })).unwrap();
    app.run("toolbar.addTool", json!({ "tool": "polygon", "slot": 0 })).unwrap();
    let edited = buttons(&app).concat();
    assert!(!edited.contains(&STEP) && edited[0] == "polygon");
    app.run("window.workspace", json!({ "name": "Layout" })).unwrap();
    assert!(!buttons(&app).concat().contains(&"polygon"));
    app.run("window.workspace", json!({ "name": "Drafting" })).unwrap();
    let saved: UiState = serde_json::from_value::<UiState>(serde_json::to_value(&app.ui).unwrap()).unwrap().sanitized();
    app.ui = saved;
    assert_eq!(buttons(&app).concat(), edited);
    app.run("toolbar.reset", Value::Null).unwrap();
    assert_eq!(buttons(&app), shipped);
}
