//! The Macro window on an invented block: a rectangle of a quarter of the bust measure by the back
//! length.

use craft::ui::contract::Role;
use egui::{Key, Modifiers, vec2};
use serde_json::json;

use super::*;
use crate::tests::panel_harness::Panel;
use crate::tests::regional_text;

const BLOCK: &str = r#"<pattern><unit>cm</unit><measurements>Masse/probe.smis</measurements><draftBlock name="Probe"><calculation>
<point id="1" name="A" type="single" x="0" y="0"/>
<point id="2" name="B" type="endLine" basePoint="1" angle="0" length="@Bu/4"/>
<point id="3" name="C" type="endLine" basePoint="1" angle="270" length="@Rl"/>
<point id="4" name="D" type="endLine" basePoint="2" angle="270" length="@Rl"/>
<line id="11" firstPoint="1" secondPoint="2"/><line id="12" firstPoint="2" secondPoint="4"/>
<line id="13" firstPoint="4" secondPoint="3"/><line id="14" firstPoint="3" secondPoint="1"/>
</calculation><modeling><point id="31" idObject="1" type="modeling"/><point id="32" idObject="2" type="modeling"/>
<point id="33" idObject="4" type="modeling"/><point id="34" idObject="3" type="modeling"/></modeling>
<pieces><piece id="40" name="Vorne"><nodes><node type="NodePoint" idObject="31"/><node type="NodePoint" idObject="32"/>
<node type="NodePoint" idObject="33"/><node type="NodePoint" idObject="34"/></nodes></piece></pieces></draftBlock></pattern>"#;

/// A folder with the block, the measure file it names and another table without the bust measure.
fn files(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("schnitt-macro-{name}-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("Masse")).unwrap();
    std::fs::write(dir.join("block.sm2d"), BLOCK).unwrap();
    let table = |bu: &str| {
        format!(
            r#"<smis><unit>cm</unit><body-measurements><m name="@Bu" value="{bu}" full_name="Brustumfang"/><m name="@Rl" value="40" full_name="Rückenlänge"/></body-measurements></smis>"#
        )
    };
    std::fs::write(dir.join("Masse/probe.smis"), table("90")).unwrap();
    std::fs::write(dir.join("Masse/leer.smis"), table("")).unwrap();
    std::fs::write(dir.join("Masse/~$probe.xlsx"), "lock").unwrap();
    dir
}

/// The window with a file service whose pickers answer when the test says so.
fn window_and_picker() -> (Panel, crate::tests::picks::Picker) {
    let mut app = crate::testing::windowed(VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default()));
    let picker = crate::tests::picks::scripted(&mut app);
    let mut panel = Panel::new(app, crate::tests::picks::dialogs);
    panel.room(vec2(1280.0, 800.0));
    (panel, picker)
}

fn window() -> Panel {
    window_and_picker().0
}

fn open_window(panel: &mut Panel, p: Value) {
    crate::menus::run_ui_command(&mut panel.app(), OPEN, &p).unwrap().unwrap();
    for _ in 0..4 {
        panel.frame();
    }
}

fn state<R>(panel: &Panel, f: impl FnOnce(&MacroDialog) -> R) -> Option<R> {
    panel.app().dialogs().unwrap().with(|host| host.get_by_id::<MacroDialog>(dialog_id(KIND)).map(f))
}

/// The width and height of the pieces the window shows (cm).
fn shown_size(panel: &Panel) -> (f64, f64) {
    state(panel, |d| {
        let out = d.preview.as_ref().unwrap().as_ref().unwrap();
        (out["width"].as_f64().unwrap(), out["height"].as_f64().unwrap())
    })
    .unwrap()
}

#[test]
fn a_value_changes_the_preview_and_insert_puts_the_pieces_on_the_page() {
    let dir = files("insert");
    let mut panel = window();
    open_window(&mut panel, json!({ "path": dir.join("block.sm2d").to_string_lossy() }));
    // The file the block names is taken; Excel's lock file is not offered.
    assert_eq!(state(&panel, |d| d.measures.as_ref().map(Source::name)).unwrap(), Some("probe.smis".into()));
    assert_eq!(state(&panel, |d| d.tables.len()).unwrap(), 2);
    for text in ["Bu", "Brustumfang", "Rl", "Rückenlänge"] {
        assert!(panel.shows(text), "{text}");
    }
    let (w, h) = shown_size(&panel);
    assert!((w - 22.5).abs() < 1e-6 && (h - 40.0).abs() < 1e-6);
    assert!(panel.app().session.active().is_none(), "looking changes nothing");

    panel.click_role("Bu Brustumfang (cm)", Role::SPIN_BUTTON);
    panel.key(Key::A, Modifiers::COMMAND);
    panel.type_text(&regional_text("100.0"));
    panel.key(Key::Enter, Modifiers::NONE);
    for _ in 0..3 {
        panel.frame();
    }
    assert!((shown_size(&panel).0 - 25.0).abs() < 1e-6);
    assert!(panel.shows("changed, this time only") && panel.shows("Reset Bu"));

    panel.click_role("Insert", Role::BUTTON);
    panel.frame();
    assert_eq!(state(&panel, |_| ()), None, "the window closed");
    let app = panel.app();
    let done = app.session.active().expect("a document was made");
    assert_eq!(done.doc.artboards.len(), 2);
    assert_eq!(app.ui.schnitt_macro.block.as_deref(), Some(dir.join("block.sm2d").as_path()));
    assert_eq!(app.ui.schnitt_macro.measures.as_deref(), Some(dir.join("Masse/probe.smis").as_path()));
    drop(app);
    let outline = {
        let mut app = panel.app();
        let sheets = app.session.execute("select.all", &json!({}));
        assert!(sheets.is_ok());
        app.session.active().unwrap().doc.artboards[1].rect
    };
    assert!(outline.width() > 0.0);
    drop(panel);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_missing_measure_keeps_insert_off_and_the_window_is_remembered() {
    let dir = files("missing");
    let mut panel = window();
    let p = json!({ "path": dir.join("block.sm2d").to_string_lossy(), "measures": dir.join("Masse/leer.smis").to_string_lossy() });
    open_window(&mut panel, p);
    assert!(panel.shows("missing"));
    assert!(!panel.enabled("Insert"));
    assert!(panel.shows("These measures are missing: Bu (Brustumfang)"));
    panel.click_role("Cancel", Role::BUTTON);
    panel.frame();
    assert_eq!(state(&panel, |_| ()), None);
    assert!(panel.app().session.active().is_none());
    // Opened again without anything named, the last two files are read afresh.
    open_window(&mut panel, json!({}));
    assert_eq!(state(&panel, |d| d.measures.as_ref().map(Source::name)).unwrap(), Some("leer.smis".into()));
    drop(panel);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// “Insert Basic Block” with a file that hangs on formulas opens the window with it.
#[test]
fn choosing_a_pattern_with_formulas_opens_the_window() {
    let dir = files("choose");
    let mut panel = window();
    let path = dir.join("block.sm2d");
    crate::menus::run_ui_command(&mut panel.app(), crate::schnitt::CHOOSE_BLOCK, &json!({ "path": path.to_string_lossy() })).unwrap().unwrap();
    for _ in 0..3 {
        panel.frame();
    }
    assert_eq!(state(&panel, |d| d.block.clone()).unwrap(), Some(Source::File(path)));
    assert!(panel.app().session.active().is_none());
    drop(panel);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A folder chosen once lists its blocks and measure files, Excel's lock files left out.
#[test]
fn a_chosen_folder_offers_its_files() {
    let dir = files("folder");
    let (mut panel, picker) = window_and_picker();
    open_window(&mut panel, json!({}));
    assert!(!panel.enabled("Insert"));
    panel.click_role("Folder of Basic Blocks…", Role::BUTTON);
    picker.answer(&[&dir.to_string_lossy()]);
    // As every frame of the app does.
    crate::file_asks::poll(&mut panel.app());
    for _ in 0..4 {
        panel.frame();
    }
    let labels = |of: &[Offered]| of.iter().map(|o| o.label.replace('\\', "/")).collect::<Vec<_>>();
    assert_eq!(state(&panel, |d| d.blocks.iter().map(Block::full_label).collect::<Vec<_>>()).unwrap(), ["Probe"]);
    assert_eq!(state(&panel, |d| labels(&d.tables)).unwrap(), ["Masse/leer.smis", "Masse/probe.smis"]);
    assert_eq!(panel.app().ui.schnitt_macro.block_folder, Some(dir.clone()));
    drop(panel);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A folder with a block in two shapes, whose piece is wider by an ease of its own, and tables for the
/// block, for its shape “weit” and for another block.
fn shaped(name: &str) -> PathBuf {
    let dir = files(name);
    std::fs::remove_file(dir.join("block.sm2d")).unwrap();
    std::fs::create_dir_all(dir.join("Damen")).unwrap();
    for (file, shape, ease, more) in [("a", "weit", "5", "#Mehr"), ("b", "Standard", "1", "0")] {
        let own = format!(
            r##"<unit>cm</unit><variables><variable name="#Zugabe_Bu" formula="{ease}" description="Zugabe zur Weite"/>
<variable name="#Mehr" formula="0" description="Noch mehr"/></variables>"##
        );
        let block = BLOCK
            .replace("<unit>cm</unit>", &own)
            .replace("Masse/probe.smis", "")
            .replace(r#"name="Probe""#, &format!(r#"name="Jacke – {shape}""#))
            .replace("@Bu/4", &format!("@Bu/4+#Zugabe_Bu+{more}"));
        std::fs::write(dir.join("Damen").join(format!("{file}.sm2d")), block).unwrap();
    }
    let table = std::fs::read_to_string(dir.join("Masse/probe.smis")).unwrap();
    for (file, bu) in [("Jacke_Gr40", "88"), ("Jacke_weit_Gr44", "96"), ("Aermel_Gr40", "84")] {
        std::fs::write(dir.join("Masse").join(format!("{file}.smis")), table.replace("90", bu)).unwrap();
    }
    dir
}

fn type_in(panel: &mut Panel, field: &str, value: &str) {
    panel.click_role(field, Role::SPIN_BUTTON);
    panel.key(Key::A, Modifiers::COMMAND);
    panel.type_text(&regional_text(value));
    panel.key(Key::Enter, Modifiers::NONE);
    for _ in 0..3 {
        panel.frame();
    }
}

fn measures(panel: &Panel) -> Option<String> {
    state(panel, |d| d.measures.as_ref().map(Source::name)).unwrap()
}

/// Another shape keeps the file of measures and what was changed, as far as it asks for it.
#[test]
fn another_shape_keeps_the_measures_and_the_changes() {
    let dir = shaped("shape");
    let mut panel = window();
    panel.app().ui.schnitt_macro.block_folder = Some(dir.clone());
    open_window(&mut panel, json!({ "path": dir.join("Damen/b.sm2d").to_string_lossy() }));
    assert_eq!(measures(&panel).as_deref(), Some("Jacke_Gr40.smis"));
    assert!((shown_size(&panel).0 - 23.0).abs() < 1e-6);
    assert_eq!(panel.value_role("Basic Block", Role::COMBO_BOX).as_deref(), Some("Damen: Jacke"));
    assert_eq!(panel.value_role("Shape", Role::COMBO_BOX).as_deref(), Some("Standard"));
    assert!(!panel.shows("Zugabe zur Weite"), "closed at first");
    panel.click_role("Eases and Values", Role::BUTTON);
    for _ in 0..30 {
        panel.frame();
    }
    type_in(&mut panel, "Zugabe Bu Zugabe zur Weite", "2.5");
    type_in(&mut panel, "Bu Brustumfang (cm)", "92.0");
    assert!((shown_size(&panel).0 - 25.5).abs() < 1e-6);

    panel.click_role("Shape", Role::COMBO_BOX);
    panel.click("weit");
    for _ in 0..4 {
        panel.frame();
    }
    assert_eq!(state(&panel, |d| d.block.clone()).unwrap(), Some(Source::File(dir.join("Damen/a.sm2d"))));
    assert_eq!(measures(&panel).as_deref(), Some("Jacke_Gr40.smis"));
    assert!((shown_size(&panel).0 - 25.5).abs() < 1e-6);
    // Reset goes back to what this shape has.
    panel.click_role("Reset Zugabe Bu", Role::BUTTON);
    for _ in 0..3 {
        panel.frame();
    }
    assert!((shown_size(&panel).0 - 28.0).abs() < 1e-6);
    // This shape uses a number that the other one does not: a change of it stays behind.
    type_in(&mut panel, "Mehr Noch mehr", "3");
    assert!((shown_size(&panel).0 - 31.0).abs() < 1e-6);
    panel.click_role("Shape", Role::COMBO_BOX);
    panel.click("Standard");
    for _ in 0..4 {
        panel.frame();
    }
    assert!((shown_size(&panel).0 - 24.0).abs() < 1e-6);
    assert!(state(&panel, |d| d.numbers.is_empty() && d.changes.len() == 1).unwrap());
    drop(panel);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The file called like the block is taken until somebody chooses another one for it.
#[test]
fn a_chosen_measure_file_stays_with_its_block() {
    let dir = shaped("chosen");
    let mut panel = window();
    panel.app().ui.schnitt_macro.block_folder = Some(dir.clone());
    // The last file was used for another block.
    panel.app().ui.schnitt_macro.measures = Some(dir.join("Masse/Aermel_Gr40.smis"));
    let jacket = json!({ "path": dir.join("Damen/b.sm2d").to_string_lossy() });
    open_window(&mut panel, jacket.clone());
    assert_eq!(measures(&panel).as_deref(), Some("Jacke_Gr40.smis"));
    // For this shape there is a file of its own, which is offered and not taken by itself.
    panel.click_role("Shape", Role::COMBO_BOX);
    panel.click("weit");
    for _ in 0..4 {
        panel.frame();
    }
    assert_eq!(measures(&panel).as_deref(), Some("Jacke_Gr40.smis"));
    assert!(panel.shows("There is a file of measures for this shape: Jacke_weit_Gr44.smis"));
    panel.click_role("Take This File", Role::BUTTON);
    for _ in 0..4 {
        panel.frame();
    }
    assert_eq!(measures(&panel).as_deref(), Some("Jacke_weit_Gr44.smis"));
    assert!(!panel.shows("Take This File"));
    // Somebody chose it, so the block comes with it from now on, in any shape.
    open_window(&mut panel, jacket);
    assert_eq!(measures(&panel).as_deref(), Some("Jacke_weit_Gr44.smis"));
    // It is kept with the preferences.
    let memory = panel.app().ui.schnitt_macro.clone();
    assert_eq!(serde_json::from_value::<Memory>(serde_json::to_value(&memory).unwrap()).unwrap(), memory);
    drop(panel);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Preferences from before the choice was kept: the last file still counts for the last block.
#[test]
fn the_last_files_of_older_preferences_stay_together() {
    let dir = shaped("older");
    let mut panel = window();
    let last = json!({ "blockFolder": dir, "block": dir.join("Damen/b.sm2d"), "measures": dir.join("Masse/Aermel_Gr40.smis") });
    panel.app().ui.schnitt_macro = serde_json::from_value(last).unwrap();
    open_window(&mut panel, json!({}));
    assert_eq!(measures(&panel).as_deref(), Some("Aermel_Gr40.smis"));
    drop(panel);
    std::fs::remove_dir_all(&dir).unwrap();
}
