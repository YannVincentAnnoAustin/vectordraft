//! The Macro menu and the places of File for pattern cutting, on invented blocks.

use serde_json::json;

use super::*;
use crate::menus::{MenuEntry, menu_entries};

/// A pattern file whose one draft block is called `name` and holds a single line.
fn block(name: &str) -> String {
    format!(
        r#"<pattern><unit>cm</unit><draftBlock name="{name}"><calculation><point id="1" name="A" type="single" x="0" y="0"/>
<point id="2" name="B" type="endLine" basePoint="1" angle="0" length="10"/><line id="3" firstPoint="1" secondPoint="2"/>
</calculation><modeling/><pieces/></draftBlock></pattern>"#
    )
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("schnitt-menu-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The labels and commands of the rows of the menu `top`, a submenu's after its name.
fn rows(app: &VectorcraftApp, top: &str) -> Vec<(String, String)> {
    menu_entries(app)
        .into_iter()
        .filter(|e| e.path.first().is_some_and(|p| p == top))
        .map(|e: MenuEntry| {
            let under = e.path[1..].iter().map(|p| format!("{p} › ")).collect::<String>();
            (format!("{under}{}", e.label), e.command.unwrap_or_default())
        })
        .collect()
}

fn labels(app: &VectorcraftApp) -> Vec<String> {
    rows(app, NAME).into_iter().map(|r| r.0).collect()
}

const FIXED: [&str; 2] = ["Macro…", "Folder of Basic Blocks…"];

#[test]
fn the_menu_lists_the_blocks_of_the_folder_and_new_files_show_up() {
    let dir = folder("list");
    let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
    let ctx = crate::testing::ui_context();
    // No folder, and an empty one: only what opens the window and what chooses the folder.
    assert_eq!(labels(&app), FIXED);
    app.run(FOLDER, json!({ "path": dir.to_string_lossy() })).unwrap();
    assert_eq!(labels(&app), FIXED);

    std::fs::write(dir.join("b.sm2d"), block("Rock")).unwrap();
    std::fs::write(dir.join("Hose_weit.sm2d"), block("")).unwrap();
    crate::menus::model::refresh(&mut app, &ctx);
    let generation = app.menus.catalog_generation();
    // As when a menu opens, or the window becomes the active one.
    let focused = egui::RawInput { events: vec![egui::Event::WindowFocused(true)], ..Default::default() };
    let mut out = ctx.run_ui(focused, |ui| poll(&mut app, ui.ctx()));
    out.textures_delta.clear();
    assert_eq!(labels(&app), ["Hose weit", "Rock", "Macro…", "Folder of Basic Blocks…"]);
    crate::menus::model::refresh(&mut app, &ctx);
    assert_ne!(app.menus.catalog_generation(), generation, "the menu bar is built again");
    let bar: Vec<String> = app.menus.laid.menus.iter().find(|m| m.title == NAME).unwrap().children.iter().filter_map(title).collect();
    assert_eq!(bar, ["Hose weit", "Rock", "Macro…", "Folder of Basic Blocks…"]);

    // A frame without any of that reads nothing.
    std::fs::write(dir.join("c.sm2d"), block("Rock")).unwrap();
    let mut out = ctx.run_ui(Default::default(), |ui| poll(&mut app, ui.ctx()));
    out.textures_delta.clear();
    assert_eq!(labels(&app).len(), 4);
    refresh(&mut app);
    // Two of one name are told apart by their files.
    assert_eq!(labels(&app)[1..3], ["Rock  (b.sm2d)", "Rock  (c.sm2d)"]);
    std::fs::remove_dir_all(&dir).unwrap();
}

fn title(node: &Node) -> Option<String> {
    match node {
        Node::Item(item) => Some(item.label.clone()),
        _ => None,
    }
}

/// Subfolders are submenus, the shapes of a block one item that opens the one it starts with, and what was
/// put away is left out.
#[test]
fn subfolders_are_submenus_and_shapes_one_item() {
    let dir = folder("groups");
    for (file, name) in [
        ("rock.sm2d", "Rock"),
        ("Damen/a.sm2d", "Jacke – lose"),
        ("Damen/b.sm2d", "Jacke – Standard"),
        ("Damen/mehr/c.sm2d", "Mantel – lose"),
        ("Herren/d.sm2d", "Hemd"),
        ("ALT/e.sm2d", "Früher"),
        ("Herren/Archiv/f.sm2d", "Hemd"),
    ] {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, block(name)).unwrap();
    }
    let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
    app.run(FOLDER, json!({ "path": dir.to_string_lossy() })).unwrap();
    assert_eq!(labels(&app), ["Rock", "Damen › Jacke", "Damen › Mantel – lose", "Herren › Hemd", "Macro…", "Folder of Basic Blocks…"]);
    let jacket = menu_entries(&app).into_iter().find(|e| e.label == "Jacke").unwrap();
    assert_eq!(jacket.params["path"], dir.join("Damen/b.sm2d").to_string_lossy().as_ref());
    // The folder of what was put away can be chosen itself.
    app.run(FOLDER, json!({ "path": dir.join("ALT").to_string_lossy() })).unwrap();
    assert_eq!(labels(&app)[0], "Früher");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The menu of functions leaves a group out that has none yet, and so does the toolbar.
#[test]
fn a_group_without_functions_is_in_no_menu_and_has_no_button() {
    let app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
    let shown = rows(&app, super::super::book::NAME);
    let buttons: Vec<&str> = crate::schnitt::areas::Area::Drafting.slots().into_iter().flat_map(|(_, ids)| ids).collect();
    for (tool, key) in vectorcraft_tools::schnitt::book::TOOLS {
        let group = schnitt_kern::book::Group::of(key).unwrap();
        let items = shown.iter().filter(|(label, _)| label.starts_with(&format!("{} › ", group.label))).count();
        assert_eq!(items, group.kinds.len(), "{key}");
        assert_eq!(buttons.contains(&tool), !group.kinds.is_empty(), "{key}");
    }
}

#[test]
fn a_block_in_the_menu_opens_the_window_with_it() {
    let dir = folder("open");
    std::fs::write(dir.join("a.sm2d"), block("Erste")).unwrap();
    std::fs::write(dir.join("z.sm2d"), block("Zweite")).unwrap();
    let mut app = crate::testing::windowed(VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default()));
    crate::tests::picks::scripted(&mut app);
    app.run(FOLDER, json!({ "path": dir.to_string_lossy() })).unwrap();
    let entry = menu_entries(&app).into_iter().find(|e| e.label == "Zweite").unwrap();
    assert_eq!(entry.command.as_deref(), Some(BLOCK));
    let mut panel = crate::tests::panel_harness::Panel::new(app, crate::tests::picks::dialogs);
    panel.room(egui::vec2(1280.0, 800.0));
    crate::menus::run_ui_command(&mut panel.app(), BLOCK, &entry.params).unwrap().unwrap();
    for _ in 0..4 {
        panel.frame();
    }
    assert_eq!(panel.app().ui.schnitt_macro.block, Some(dir.join("z.sm2d")));
    assert!(panel.texts().iter().any(|(text, _)| text == "Zweite"), "{:?}", panel.texts());
    drop(panel);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn what_brings_in_and_writes_out_stands_under_file() {
    let app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
    let file = rows(&app, "File");
    let at = |command: &str| file.iter().position(|r| r.1 == command).unwrap_or_else(|| panic!("{command} is not under File"));
    let import = at(super::super::CHOOSE_BLOCK);
    assert_eq!(file[import].0, "Import › Insert Basic Block…");
    let export = file.iter().position(|r| r.0.starts_with("Export › ")).unwrap();
    assert!(at("file.place") < import && import < export);
    assert_eq!(file[at(super::super::export::SAVE_COLLECTION)].0, "Export › Export as SVG Collection…");
    assert_eq!(file[at(super::super::export::SAVE_FOLDER)].0, "Export › Export for the Booklet…");
    // Nothing stands twice.
    let cutting = rows(&app, super::super::NAME);
    for id in [super::super::CHOOSE_BLOCK, macro_window::OPEN, super::super::export::SAVE_COLLECTION, super::super::export::SAVE_FOLDER] {
        assert!(cutting.iter().all(|r| r.1 != id), "{id}");
    }
    let de = include_str!("../../i18n/de.tsv");
    for text in ["Macro", "Import", "Export as SVG Collection…", "Export for the Booklet…", "Insert Basic Block…", "Folder of Basic Blocks…"]
    {
        assert!(de.contains(&format!("\t{text}\t")), "{text}");
    }
}
