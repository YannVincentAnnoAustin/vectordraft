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
    assert_eq!(state(&panel, |d| labels(&d.blocks)).unwrap(), ["Probe  (block.sm2d)"]);
    assert_eq!(state(&panel, |d| labels(&d.tables)).unwrap(), ["Masse/leer.smis", "Masse/probe.smis"]);
    assert_eq!(panel.app().ui.schnitt_macro.block_folder, Some(dir.clone()));
    drop(panel);
    std::fs::remove_dir_all(&dir).unwrap();
}
