use super::*;
use crate::tests::panel_harness::Panel;
use craft::ui::contract::Role;
use vectorcraft_tools::{Mods, Overlay, PointerEvent, PointerKind};

mod steps;

/// The test piece with a cut from its armhole to the dart's tip.
fn app() -> VectorcraftApp {
    let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
    app.run("schnitt.testPiece", json!({})).unwrap();
    app.run("tool.select", json!({ "tool": turn::ID })).unwrap();
    let piece = schnitt_kern::sample::front().0;
    let armhole = piece.outline.nearest((24.0, 14.0).into()).unwrap().p;
    let view = vectorcraft_engine::ViewInfo { smart_guides: false, ..Default::default() };
    let pt = |p: craft_geom::Point| (p + (5.0, 5.0)).to_vec2() * (72.0 / 2.54);
    let (a, b) = (pt(armhole), pt(schnitt_kern::sample::TIP));
    for (kind, p) in [(PointerKind::Down, a), (PointerKind::Drag, b), (PointerKind::Up, b)] {
        app.session.pointer(&PointerEvent::new(kind, p.x, p.y).with_mods(Mods::default()), view).unwrap();
    }
    assert_eq!(app.session.tool_options()["cut"], true);
    app
}

fn undo_steps(app: &VectorcraftApp) -> usize {
    app.session.active().unwrap().history.undo.len()
}

#[test]
fn the_buttons_turn_the_part_and_keep_it_as_one_step() {
    let mut panel = Panel::new(app(), body);
    let before = undo_steps(&panel.app());
    panel.click_role("Close Completely", Role::BUTTON);
    assert_eq!(panel.app().session.tool_options()["closed"], true);
    panel.click_role("Other Side", Role::BUTTON);
    assert_eq!(panel.app().session.tool_options()["side"], "large");
    panel.click_role("Done", Role::BUTTON);
    assert_eq!(panel.app().session.tool_options()["cut"], false);
    assert_eq!(undo_steps(&panel.app()), before + 1);
}

#[test]
fn typed_centimetres_open_the_new_dart() {
    let mut panel = Panel::new(app(), body);
    let doc = panel.app().session.active().unwrap().doc.clone();
    panel.click_role("Opening (cm)", Role::SPIN_BUTTON);
    panel.key(egui::Key::A, egui::Modifiers::COMMAND);
    panel.type_text(&crate::tests::regional_text("2.5"));
    panel.key(egui::Key::Enter, egui::Modifiers::NONE);
    panel.frame();
    assert!((panel.app().session.tool_options()["opening"].as_f64().unwrap() - 2.5).abs() < 1e-9);
    panel.click_role("Cancel", Role::BUTTON);
    assert_eq!(panel.app().session.active().unwrap().doc, doc);
}

#[test]
fn the_menu_chooses_the_tool_and_shows_the_panel() {
    let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
    app.run("schnitt.testPiece", json!({})).unwrap();
    app.run(COMMAND, json!({ "tool": turn::ID })).unwrap();
    assert_eq!(app.session.tool_id(), turn::ID);
    assert!(app.run(COMMAND, json!({ "tool": "pen" })).is_err());
}

#[test]
fn every_text_has_a_german_translation() {
    let de = include_str!("../i18n/de.tsv");
    let source = concat!(
        include_str!("../schnitt.rs"),
        include_str!("book.rs"),
        include_str!("cloth.rs"),
        include_str!("label.rs"),
        include_str!("lapel.rs"),
        include_str!("layout.rs"),
        include_str!("smooth.rs"),
        include_str!("points.rs"),
        include_str!("profiles.rs"),
        include_str!("dxf.rs"),
        include_str!("step_marks.rs"),
        include_str!("steps_panel.rs"),
        include_str!("mappe.rs")
    );
    // Every text of the panel, in `tl!(…)` or in a list of buttons, and every tool's and menu item's name.
    let mut texts: Vec<&str> = source.split("tl!(\"").skip(1).filter_map(|s| s.split('"').next()).collect();
    texts.extend(source.split("(\"").skip(1).filter(|s| s.contains(", json!") || s.contains(", width(")).filter_map(|s| s.split('"').next()));
    texts.extend(source.split("(ui, \"").skip(1).filter_map(|s| s.split('"').next()));
    texts.extend(label::NAMES.iter().chain(&label::MATERIALS).copied().chain(label::CUTS.map(|c| c.0)).chain(smooth::WAY_NAMES));
    texts.extend(SLEEVES.map(|(_, name)| name));
    texts.extend(super::lapel::SHAPES.iter().map(|(_, name)| *name).chain(super::lapel::FIELDS.iter().map(|(name, _)| *name)));
    texts.retain(|t| t.contains(' ') || t.starts_with(char::is_uppercase));
    texts.extend(TOOLS.iter().map(|t| t.label));
    texts.extend([
        "Insert Test Piece",
        "Insert Basic Block…",
        "Choose Basic Block",
        "New Step",
        "Pattern Cutting Panel",
        "Pattern Cutting",
        "Pattern Steps Panel",
        steps_panel::NAME,
        steps_panel::SHOW_COLORS,
        steps_panel::EVERY_CHANGE,
        "Changed by hand",
        "Pieces of the Basic Block",
        "Only lines",
        "Export Pattern Pieces as DXF…",
        "Main Line",
        "Construction Line",
        "Cutting Line",
        "Save as New Line Profile…",
        "Manage Line Profiles…",
    ]);
    for group in schnitt_kern::book::groups() {
        texts.push(group.label);
        for k in &group.kinds {
            texts.extend([k.chapter, k.label, k.about].into_iter().chain(k.asks.iter().map(|a| a.label)).chain(k.fields.iter().map(|f| f.label)));
            for f in &k.fields {
                if let schnitt_kern::book::Entry::Choice(all) = f.entry {
                    texts.extend(all.iter().map(|(_, name)| *name));
                }
            }
        }
    }
    assert!(texts.len() > 40, "{texts:?}");
    let missing: std::collections::BTreeSet<&str> = texts.into_iter().filter(|text| !de.contains(&format!("\t{text}\t"))).collect();
    assert!(missing.is_empty(), "{missing:#?}");
}

/// Every tool's part of the panel is headed by its name and shows no other tool, nor what belongs to no tool.
#[test]
fn every_tool_has_its_part_of_the_panel() {
    for t in TOOLS {
        let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
        app.run("schnitt.testPiece", json!({})).unwrap();
        app.run("tool.select", json!({ "tool": t.id })).unwrap();
        let mut panel = Panel::new(app, body);
        panel.frame();
        assert!(panel.shows(t.label), "{}", t.id);
        assert!(TOOLS.iter().all(|other| other.id == t.id || !panel.shows(other.label)), "{}", t.id);
        assert!(!panel.shows("New Step") && !panel.shows("Insert Basic Block…"), "{}", t.id);
    }
}

/// A kind of sleeve shows the fields that matter for it, and no others.
#[test]
fn a_kind_of_sleeve_shows_its_own_fields() {
    let fields = ["Hem Width (cm)", "Elbow Dart", "Hem Width Comes Out by Itself", "Back Seam Bends Out by (cm)", "Cuff Height (cm)", "Slit (cm)"];
    let kinds: Vec<&str> = schnitt_kern::sleeve::Kind::ALL.map(schnitt_kern::sleeve::Kind::key).to_vec();
    assert_eq!(kinds, SLEEVES.map(|(key, _)| key));
    for (kind, shown) in SLEEVES.into_iter().zip([
        [true, true, false, false, false, false],
        [true, false, false, false, false, false],
        [true, false, false, true, false, false],
        [false, false, true, false, true, true],
        [false, false, true, false, false, false],
        [false, false, true, false, false, false],
    ]) {
        let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
        app.run("schnitt.testPiece", json!({})).unwrap();
        app.run("tool.select", json!({ "tool": sleeve::ID })).unwrap();
        app.run("tool.setOption", json!({ "tool": sleeve::ID, "values": { "kind": kind.0 } })).unwrap();
        let mut panel = Panel::new(app, body);
        panel.frame();
        assert!(panel.shows("Sleeve Length (cm)"), "{kind:?}");
        assert_eq!(panel.value_role("Kind of Sleeve", Role::COMBO_BOX).as_deref(), Some(kind.1));
        assert_eq!(fields.map(|f| panel.shows(f)), shown, "{kind:?}");
    }
}

#[test]
fn the_list_of_sleeves_chooses_the_kind() {
    let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
    app.run("schnitt.testPiece", json!({})).unwrap();
    app.run("tool.select", json!({ "tool": sleeve::ID })).unwrap();
    let mut panel = Panel::new(app, body);
    panel.click_role("Kind of Sleeve", Role::COMBO_BOX);
    panel.click("Wide with a Cuff");
    panel.frame();
    assert_eq!(panel.app().session.tool_options()["kind"], "cuff");
    assert!(panel.shows("Cuff Height (cm)"));
}

#[test]
fn a_hem_that_comes_out_by_itself_can_be_typed_after_a_click() {
    let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
    app.run("schnitt.testPiece", json!({})).unwrap();
    app.run("tool.select", json!({ "tool": sleeve::ID })).unwrap();
    app.run("tool.setOption", json!({ "tool": sleeve::ID, "values": { "kind": "short" } })).unwrap();
    let mut panel = Panel::new(app, body);
    panel.click_role("Hem Width Comes Out by Itself", Role::CHECK_BOX);
    panel.frame();
    assert!(panel.shows("Hem Width (cm)"));
    assert_eq!(panel.app().session.tool_options()["freeHem"], false);
}

#[test]
fn new_step_copies_the_artboard() {
    let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
    app.run("schnitt.testPiece", json!({})).unwrap();
    crate::workspaces::switch(&mut app, areas::Area::Pieces.name()).unwrap();
    let mut panel = Panel::new(app, body);
    panel.click_role("New Step", Role::BUTTON);
    assert_eq!(panel.app().session.active().unwrap().doc.artboards.len(), 2);
}

/// The list of blocks shows although a tool was chosen and another area was in use.
#[test]
fn choosing_a_file_shows_its_blocks_in_drafting() {
    let dir = std::env::temp_dir().join(format!("schnitt-areas-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("rock.sm2d");
    std::fs::write(&path, PATTERN).unwrap();
    let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
    app.run("window.workspace", json!({ "name": "Layout" })).unwrap();
    app.run("tool.select", json!({ "tool": turn::ID })).unwrap();
    let mut panel = Panel::new(app, body);
    panel.app().run(CHOOSE_BLOCK, json!({ "path": path.to_string_lossy() })).unwrap();
    panel.frame();
    assert!(panel.shows("Hinten"));
    assert_eq!(crate::workspaces::current_name(&panel.app().ui), "Drafting");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Two independent draft blocks and one that still hangs on a formula.
const PATTERN: &str = r#"<pattern><unit>cm</unit><draftBlock name="Vorne"><calculation>
<point id="1" name="A" type="single" x="0" y="0"/><point id="2" name="B" type="single" x="10" y="0"/><line id="3" firstPoint="1" secondPoint="2"/>
</calculation></draftBlock><draftBlock name="Hinten"><calculation>
<point id="4" name="C" type="single" x="0" y="0"/><point id="5" name="D" type="single" x="0" y="20"/><line id="6" firstPoint="4" secondPoint="5"/>
</calculation></draftBlock><draftBlock name="Formel"><calculation>
<point id="7" name="E" type="single" x="0" y="0"/><point id="8" name="F" type="endLine" basePoint="7" angle="0" length="@h/4"/>
</calculation></draftBlock></pattern>"#;

#[test]
fn a_file_with_several_blocks_lists_them_and_a_click_inserts_one() {
    let dir = std::env::temp_dir().join(format!("schnitt-blocks-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = |name: &str, text: &str| {
        let path = dir.join(name);
        std::fs::write(&path, text).unwrap();
        json!({ "path": path.to_string_lossy() })
    };
    let several = file("rock.sm2d", PATTERN);
    let one = file("one.sm2d", &format!("{}</pattern>", PATTERN.split_once("<draftBlock name=\"Hinten\"").unwrap().0));
    let wrong = file("wrong.sm2d", "<svg/>");

    let mut panel = Panel::new(VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default()), body);
    let run = |panel: &Panel, p: &Value| crate::menus::run_ui_command(&mut panel.app(), CHOOSE_BLOCK, p).unwrap();
    let boards = |panel: &Panel| -> Vec<String> {
        panel.app().session.active().map(|d| d.doc.artboards.iter().map(|a| a.name.clone()).collect()).unwrap_or_default()
    };
    run(&panel, &several).unwrap();
    panel.frame();
    assert!(boards(&panel).is_empty(), "nothing is inserted before a click");
    assert!(panel.enabled("Vorne") && !panel.enabled("Formel"));
    panel.app().status("A message of the step before");
    panel.click_role("Hinten", Role::BUTTON);
    assert_eq!(panel.app().ui.status, "");
    panel.click_role("Vorne", Role::BUTTON);
    assert_eq!(boards(&panel), ["Hinten", "Vorne"]);

    // A file with one block needs no list; a wrong file changes nothing.
    assert!(run(&panel, &wrong).is_err());
    run(&panel, &one).unwrap();
    panel.frame();
    assert_eq!(boards(&panel), ["Hinten", "Vorne", "Vorne"]);
    assert!(!panel.shows("Hinten"));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A click of the active tool on the test piece, at a place in centimetres from its neck point.
fn click(app: &mut VectorcraftApp, x: f64, y: f64) {
    let p = craft_geom::Point::new(x + 5.0, y + 5.0).to_vec2() * (72.0 / 2.54);
    for kind in [PointerKind::Down, PointerKind::Up] {
        app.session.pointer(&PointerEvent::new(kind, p.x, p.y), Default::default()).unwrap();
    }
}

/// Why a click did nothing stands in the panel until the tool does something.
#[test]
fn a_refusal_stands_in_the_panel_until_the_next_success() {
    let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
    app.run("schnitt.testPiece", json!({})).unwrap();
    app.run("tool.select", json!({ "tool": facing::ID })).unwrap();
    let mut panel = Panel::new(app, body);
    assert!(!panel.shows(facing::NO_SEAM));
    click(&mut panel.app(), 12.0, 30.0);
    // Another message in the status bar does not take it away.
    panel.app().status("Saved");
    panel.frame();
    assert!(panel.shows(facing::NO_SEAM));
    let steps = undo_steps(&panel.app());
    click(&mut panel.app(), 12.0, 43.0);
    panel.frame();
    assert_eq!(undo_steps(&panel.app()), steps + 1);
    assert!(!panel.shows(facing::NO_SEAM));
}

#[test]
fn the_label_section_writes_on_the_piece() {
    const TOOL: &str = vectorcraft_tools::schnitt::label::ID;
    let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
    app.run("schnitt.testPiece", json!({})).unwrap();
    app.run("tool.select", json!({ "tool": TOOL })).unwrap();
    let mut panel = Panel::new(app, body);
    panel.click_role("Front Piece", Role::BUTTON);
    let steps = undo_steps(&panel.app());
    click(&mut panel.app(), 12.0, 30.0);
    panel.frame();
    assert_eq!(undo_steps(&panel.app()), steps + 1);
    panel.click_role("2x Mirrored", Role::BUTTON);
    // A name typed letter by letter is one more step, once Enter is pressed.
    panel.click_role("Name of the Piece", Role::TEXT_INPUT);
    panel.key(egui::Key::A, egui::Modifiers::COMMAND);
    panel.type_text("Bodice");
    assert_eq!(undo_steps(&panel.app()), steps + 2);
    panel.key(egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(undo_steps(&panel.app()), steps + 3);
    panel.frame();
    let o = panel.app().session.tool_options();
    assert_eq!((o["name"].clone(), o["count"].clone(), o["cut"].clone()), (json!("Bodice"), json!(2), json!("mirrored")));
    panel.click_role("Remove Label", Role::BUTTON);
    assert!(!panel.enabled("Remove Label"));
}

#[test]
fn the_sheets_are_laid_out_counted_and_saved() {
    let write: crate::services::WriteFn = Box::new(|p: &str, data: &[u8]| std::fs::write(p, data).map_err(|e| e.to_string()));
    let services = crate::Services { write: Some(write), ..Default::default() };
    let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), services);
    app.run("schnitt.testPiece", json!({})).unwrap();
    crate::workspaces::switch(&mut app, areas::Area::Layout.name()).unwrap();
    assert!(app.run(layout::SAVE_PDF, json!({})).is_err() && app.run(layout::PRINT, json!({})).is_err(), "there are no sheets");
    let mut panel = Panel::new(app, body);
    panel.frame();
    assert!(!panel.enabled("Save Sheets as PDF…"));
    panel.click_role("Landscape", Role::BUTTON);
    panel.click_role("Lay Out Pieces", Role::BUTTON);
    panel.frame();
    assert!(panel.shows("1 sheet, 118.9 cm wide and 84.1 cm long"));
    panel.click_role("Portrait", Role::BUTTON);
    panel.click_role("Lay Out Pieces", Role::BUTTON);
    panel.frame();
    assert!(panel.shows("1 sheet, 84.1 cm wide and 118.9 cm long"), "in place of the first one");
    let path = std::env::temp_dir().join(format!("schnitt-sheets-{}.pdf", std::process::id()));
    panel.app().run(layout::SAVE_PDF, json!({ "path": path.to_string_lossy() })).unwrap();
    let mut again = vectorcraft_engine::Session::new();
    again.execute("document.open", &json!({ "path": path.to_string_lossy() })).unwrap();
    std::fs::remove_file(&path).unwrap();
    let boards: Vec<f64> = again.active().unwrap().doc.artboards.iter().map(|a| a.rect.height() * 2.54 / 72.0).collect();
    assert!(boards.len() == 1 && (boards[0] - 118.9).abs() < 0.01, "{boards:?}");
}

#[test]
fn all_steps_are_saved_into_one_file_from_the_interface() {
    let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
    app.run("file.new", json!({ "width": 100, "height": 100 })).unwrap();
    let e = app.run(export::SAVE_FOLDER, json!({})).unwrap_err();
    assert!(e.contains("no step to export"), "said before a place is asked for: {e}");
    let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
    app.run("schnitt.testPiece", json!({})).unwrap();
    app.run("schnitt.step", json!({})).unwrap();
    for (id, name) in [(export::SAVE_COLLECTION, "steps.svg"), (export::SAVE_FOLDER, "steps.ai")] {
        let path = std::env::temp_dir().join(format!("schnitt-{}-{name}", std::process::id()));
        let done = app.run(id, json!({ "path": path.to_string_lossy() })).unwrap();
        assert_eq!(done["steps"].as_array().map(Vec::len), Some(2), "{done}");
        assert!(std::fs::metadata(&path).unwrap().len() > 0);
        std::fs::remove_file(&path).unwrap();
    }
}

/// A loose draft of lines: a panel of 20 × 30 cm with a dart in its waist, 5 cm in from the corner of
/// the artboard, and the Cut and Turn tool.
fn loose_draft() -> VectorcraftApp {
    let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
    app.run("file.new", json!({ "width": "50 cm", "height": "50 cm", "units": "Centimeters" })).unwrap();
    for line in [&[(5.0, 5.0), (5.0, 35.0), (25.0, 35.0), (25.0, 5.0), (17.0, 5.0), (15.0, 15.0)][..], &[(15.0, 15.0), (13.0, 5.0), (5.0, 5.0)]] {
        let points: Vec<String> = line.iter().map(|(x, y)| format!("{} {}", x * 72.0 / 2.54, y * 72.0 / 2.54)).collect();
        app.run("path.create", json!({ "d": format!("M{}", points.join(" L")) })).unwrap();
    }
    app.run("tool.select", json!({ "tool": turn::ID })).unwrap();
    app.sync_views();
    app
}

fn at(x: f64, y: f64) -> craft_geom::Point {
    craft_geom::Point::new(x * 72.0 / 2.54, y * 72.0 / 2.54)
}

fn send(app: &mut VectorcraftApp, kind: PointerKind, p: craft_geom::Point) {
    let view = vectorcraft_engine::ViewInfo { smart_guides: false, ..app.view_info() };
    crate::canvas::dispatch(app, &PointerEvent::new(kind, p.x, p.y).with_mods(Mods::default()), view);
}

#[test]
fn a_press_on_a_loose_draft_goes_on_on_a_copy_of_its_pieces() {
    let mut app = loose_draft();
    let before = app.session.active().unwrap().doc.clone();
    let center = app.view().unwrap().center;
    // Hovering shows what will be taken, and changes nothing.
    app.hover_doc = Some(at(6.0, 20.0));
    let view = app.view_info();
    assert_eq!(draft::overlays(&mut app, view).len(), 1);
    // Beside the draft there is nothing to take.
    app.hover_doc = Some(at(40.0, 20.0));
    assert!(draft::overlays(&mut app, view).is_empty());
    assert_eq!(app.session.active().unwrap().doc.artboards.len(), 1);

    // A cut from the left side to the dart's tip, begun on the draft.
    send(&mut app, PointerKind::Down, at(5.0, 15.0));
    let by = app.view().unwrap().center - center;
    let boards = &app.session.active().unwrap().doc.artboards;
    assert_eq!(boards.len(), 2);
    // The view went exactly as far as the copy is from the draft.
    assert!((by - (boards[1].rect.origin() - boards[0].rect.origin())).hypot() < 1e-9 && by.x > 0.0);
    assert_eq!(app.view().unwrap().artboard, 1);
    send(&mut app, PointerKind::Drag, at(15.0, 15.0) + by);
    send(&mut app, PointerKind::Up, at(15.0, 15.0) + by);
    assert_eq!(app.session.tool_options()["cut"], true, "{}", app.ui.status);
    assert!(app.ui.status.contains("taken from the draft"), "{}", app.ui.status);
    // The next press belongs to the tool, and the draft stayed as it was.
    let doc = app.session.active().unwrap().doc.clone();
    before.walk(|n| assert!(n.path_data().is_none() || doc.node(n.id).unwrap().path_data() == n.path_data()));
    send(&mut app, PointerKind::Down, at(40.0, 40.0) + by);
    assert_eq!(app.session.active().unwrap().doc.artboards.len(), 2);
    send(&mut app, PointerKind::Up, at(40.0, 40.0) + by);

    // Undone, the view is back at the draft.
    app.run("tool.select", json!({ "tool": "selection" })).unwrap();
    while app.session.active().unwrap().doc.artboards.len() > 1 {
        app.run("edit.undo", json!({})).unwrap();
    }
    let view = app.view().unwrap();
    assert!((view.center - center).hypot() < 1e-9 && view.artboard == 0);
}

#[test]
fn the_undo_of_new_pieces_brings_the_view_back() {
    let mut app = loose_draft();
    let was = app.view().unwrap().center;
    let draw = |app: &mut VectorcraftApp| app.run("path.create", json!({ "d": "M0 0 L50 50" })).unwrap();
    draw(&mut app);
    reveal(&mut app, craft_geom::Rect::new(9e3, 9e3, 9.5e3, 9.5e3));
    let there = was + craft_geom::Vec2::new(9e3, 9e3);
    app.view_mut().unwrap().center = there;
    // A later step is undone where it is.
    draw(&mut app);
    app.run("edit.undo", json!({})).unwrap();
    assert_eq!(app.view().unwrap().center, there);
    app.run("edit.undo", json!({})).unwrap();
    assert_eq!(app.view().unwrap().center, was);
}

#[test]
fn a_click_on_a_line_drawn_across_a_loose_draft_takes_one_piece_and_cuts_along_it() {
    let mut app = loose_draft();
    let (from, tip) = (at(5.0, 25.0), at(15.0, 15.0));
    app.run("path.create", json!({ "d": format!("M{} {} L{} {}", from.x, from.y, tip.x, tip.y) })).unwrap();
    app.run("tool.select", json!({ "tool": turn::ID })).unwrap();
    app.sync_views();
    let (center, on) = (app.view().unwrap().center, from.lerp(tip, 0.5));
    // Hovering shows the cut on top of what will be taken.
    app.hover_doc = Some(on);
    let view = app.view_info();
    let shown = draft::overlays(&mut app, view);
    assert!(matches!(shown.last(), Some(Overlay::Path { width, .. }) if *width > 2.0), "{shown:?}");

    send(&mut app, PointerKind::Down, on);
    let by = app.view().unwrap().center - center;
    send(&mut app, PointerKind::Up, on + by);
    let o = app.session.tool_options();
    assert_eq!(o["cut"], true, "{}", app.ui.status);
    assert!((o["cutLength"].as_f64().unwrap() * 72.0 / 2.54 - from.distance(tip)).abs() < 1e-6, "{o}");
    assert!(!o["dart"].is_null());
}

/// Divided through its waist dart, a piece shows both new seams, their corners become round with a
/// button, and one more takes both seams in Match Seams.
#[test]
fn the_new_seams_of_a_divided_piece_go_on_to_match_seams() {
    let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
    app.run("schnitt.testPiece", json!({})).unwrap();
    app.run("edit.undo", json!({})).unwrap();
    let mut path = |points: &[(f64, f64)]| {
        let at: Vec<String> = points.iter().map(|(x, y)| format!("{} {}", x * 72.0 / 2.54, y * 72.0 / 2.54)).collect();
        app.run("path.create", json!({ "d": format!("M{}Z", at.join("L")) })).unwrap()["id"].as_u64().unwrap()
    };
    let ids = [path(&[(5.0, 5.0), (25.0, 5.0), (25.0, 45.0), (5.0, 45.0)]), path(&[(15.0, 10.0), (13.0, 20.0), (15.0, 35.0), (17.0, 20.0)])];
    app.run("object.group", json!({ "ids": ids })).unwrap();
    app.run("tool.select", json!({ "tool": split::ID })).unwrap();
    let view = vectorcraft_engine::ViewInfo { smart_guides: false, ..Default::default() };
    let p = |y: f64| craft_geom::Point::new(15.0, y).to_vec2() * (72.0 / 2.54);
    for (kind, p) in [(PointerKind::Down, p(5.0)), (PointerKind::Drag, p(45.0)), (PointerKind::Up, p(45.0))] {
        app.session.pointer(&PointerEvent::new(kind, p.x, p.y), view).unwrap();
    }
    let mut panel = Panel::new(app, body);
    panel.frame();
    // Down to the dart, along its leg, down to the hem.
    let length = 5.0 + 2_f64.hypot(10.0) + 2_f64.hypot(15.0) + 10.0;
    let shown = |n: f64| crate::tests::regional_text(&format!("{n:.2}"));
    assert!(panel.shows(&format!("Part 1: {} cm", shown(length))), "{}", panel.app().session.tool_options());
    assert!(panel.shows(&format!("Difference: {} cm", shown(0.0))));
    panel.click_role("Round Part 1", Role::BUTTON);
    let _ = panel.app().session.overlays(view);
    panel.frame();
    assert!(!panel.enabled("Round Part 1") && panel.enabled("Round Part 2"));
    let made = panel.app().session.tool_options()["sewn"].clone();
    let lengths: Vec<f64> = (0..2).filter_map(|i| made[i]["length"].as_f64()).collect();
    assert!(lengths[0] < length && (lengths[1] - length).abs() < 1e-6);
    panel.click_role("Go On to Match Seams", Role::BUTTON);
    assert_eq!(panel.app().session.tool_id(), seams::ID);
    let o = panel.app().session.tool_options();
    let taken: Vec<f64> = o["lengths"].as_array().unwrap().iter().filter_map(Value::as_f64).collect();
    assert!(taken.len() == 2 && taken.iter().zip(&lengths).all(|(a, b)| (a - b).abs() < 1e-6), "{o} {lengths:?}");
}

#[test]
fn the_panel_shapes_the_corner_that_was_clicked() {
    let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
    app.run("schnitt.testPiece", json!({})).unwrap();
    app.run("tool.select", json!({ "tool": allowance::ID })).unwrap();
    click(&mut app, 12.0, 30.0);
    // A corner of the piece that has more than one shape.
    let outline = schnitt_kern::sample::front().0.outline;
    let lowest = |a: &&schnitt_kern::measure::Seam, b: &&schnitt_kern::measure::Seam| (a.end.y + a.end.x).total_cmp(&(b.end.y + b.end.x));
    let at = schnitt_kern::measure::seams(&outline).iter().max_by(lowest).unwrap().end;
    click(&mut app, at.x, at.y);
    assert_eq!(app.session.tool_options()["corners"], 1, "{}", app.session.tool_options());
    let mut panel = Panel::new(app, body);
    let steps = undo_steps(&panel.app());
    panel.click_role("Blunt Corner", Role::BUTTON);
    assert_eq!(panel.app().session.tool_options()["corner"], "blunt");
    assert_eq!(undo_steps(&panel.app()), steps + 1);
    panel.click_role("Squared", Role::BUTTON);
    assert_eq!(panel.app().session.tool_options()["corner"], "square");
    panel.click_role("Other Seam First", Role::BUTTON);
    assert_eq!(undo_steps(&panel.app()), steps + 3);
}

#[test]
fn the_layout_panel_says_a_piece_without_seam_allowance_before_and_after_laying_out() {
    let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
    app.run("file.new", json!({ "width": 300, "height": 300 })).unwrap();
    // A plain square: a piece that was never given seam allowances. Drawing it leaves it selected.
    app.run("path.create", json!({ "d": "M100 100L300 100L300 300L100 300Z" })).unwrap();
    app.run("select.none", json!({})).unwrap();
    crate::workspaces::switch(&mut app, areas::Area::Layout.name()).unwrap();
    let mut panel = Panel::new(app, body);
    panel.frame();
    assert!(panel.shows("Without seam allowance: Schnittteil"));
    panel.click_role("Lay Out Pieces", Role::BUTTON);
    panel.frame();
    assert!(panel.shows("Without seam allowance: Schnittteil"), "it is laid out anyway, and still said");
}

#[test]
fn what_is_left_on_other_pages_follows_the_active_artboard() {
    let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), crate::Services::default());
    // Pages that are no steps: with steps the newest state of every piece is laid out, wherever it is.
    app.session.steps_by_default = false;
    app.run("schnitt.testPiece", json!({})).unwrap();
    app.run("schnitt.step", json!({})).unwrap();
    crate::workspaces::switch(&mut app, areas::Area::Layout.name()).unwrap();
    let names: Vec<String> = app.session.doc().unwrap().doc.artboards.iter().map(|a| a.name.clone()).collect();
    let mut panel = Panel::new(app, body);
    for (active, other) in [(0, 1), (1, 0), (0, 1)] {
        show_board(&mut panel.app(), active);
        panel.frame();
        let said = layout::notice_lines(&panel.app().session.execute("schnitt.sheets", &json!({})).unwrap()).join(" ");
        assert!(said.contains(&format!("({})", names[other])) && !said.contains(&format!("({})", names[active])), "{said}");
        assert!(said.is_empty() || said.split(" Without").next().is_some_and(|line| panel.shows(line)), "the panel says it, too: {said}");
    }
}

#[test]
fn with_steps_the_panel_lays_out_each_piece_once() {
    let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), crate::Services::default());
    app.session.steps_by_default = true;
    app.run("schnitt.testPiece", json!({})).unwrap();
    app.run("schnitt.step", json!({})).unwrap();
    app.run("select.none", json!({})).unwrap();
    crate::workspaces::switch(&mut app, areas::Area::Layout.name()).unwrap();
    let mut panel = Panel::new(app, body);
    panel.frame();
    assert!(panel.shows("Takes the pieces you selected, or the newest state of every piece. They are copied onto new sheets."));
    panel.click_role("Lay Out Pieces", Role::BUTTON);
    panel.frame();
    assert_eq!(panel.app().session.execute("schnitt.sheets", &json!({})).unwrap()["pieces"], 1, "not the old state too");
}

/// Two parts of an armhole that bends where they meet: the panel shows the lengths while the roundness is
/// changed, and its button puts the new line there.
#[test]
fn the_panel_rounds_two_lines() {
    use vectorcraft_tools::schnitt::smooth::ID;
    let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
    app.run("file.new", json!({ "width": "50 cm", "height": "50 cm", "units": "Centimeters" })).unwrap();
    for (a, b, c, d) in [((20.0, 5.0), (18.5, 9.0), (18.0, 12.0), (18.0, 15.0)), ((18.0, 15.0), (19.5, 19.0), (22.0, 22.0), (26.0, 23.0))] {
        let p = |(x, y): (f64, f64)| format!("{} {}", at(x, y).x, at(x, y).y);
        app.run("path.create", json!({ "d": format!("M{}C{} {} {}", p(a), p(b), p(c), p(d)) })).unwrap();
    }
    app.run("tool.select", json!({ "tool": ID })).unwrap();
    app.sync_views();
    let mut panel = Panel::new(app, body);
    panel.frame();
    assert!(panel.shows("Click two lines. One rounded line takes their place.") && !panel.enabled("Done"));
    send(&mut panel.app(), PointerKind::Down, at(18.4375, 10.375));
    panel.frame();
    assert!(panel.shows("Now click the second line."));
    send(&mut panel.app(), PointerKind::Down, at(21.0625, 20.125));
    panel.frame();
    let after = panel.app().session.tool_options()["after"].as_f64().expect("a line");
    let steps = undo_steps(&panel.app());
    panel.app().run("tool.setOption", json!({ "tool": ID, "values": { "roundness": 100 } })).unwrap();
    panel.frame();
    assert!((panel.app().session.tool_options()["after"].as_f64().unwrap() - after).abs() > 1e-3);
    assert_eq!(undo_steps(&panel.app()), steps);
    panel.click_role("Done", Role::BUTTON);
    assert_eq!(undo_steps(&panel.app()), steps + 1);
    panel.frame();
    assert!(!panel.enabled("Done"));
}

/// What a tool writes on the canvas is said in the interface language, with its numbers.
#[test]
fn lengths_before_and_after_are_read_as_such() {
    let number = |n: &str| Some(n.replace('.', ","));
    assert_eq!(smooth::length_text("Before: 22.70 cm", number).as_deref(), Some("Before: 22,70 cm"));
    assert_eq!(smooth::length_text("After: 21.00 cm", number).as_deref(), Some("After: 21,00 cm"));
    assert_eq!(smooth::length_text("Name: 3 cm", number), None);
}

/// The Copy Out panel says what comes next while lines are picked, and switches to whole pieces.
#[test]
fn a_piece_is_picked_by_its_lines_or_as_a_whole() {
    let mut app = loose_draft();
    app.run("tool.select", json!({ "tool": copy::ID })).unwrap();
    let view = app.view_info();
    app.session.tool_secondary(at(5.0, 20.0), Mods::default(), view).unwrap().unwrap();
    let mut panel = Panel::new(app, body);
    panel.frame();
    assert!(panel.shows("Right-click every further line. A right-click on a picked line takes it off again."));
    panel.click_role("Whole Piece", Role::BUTTON);
    panel.frame();
    assert_eq!(panel.app().session.tool_options()["pick"], "whole");
    assert_eq!(panel.app().session.tool_options()["picked"], 0);
    assert!(!panel.shows("Right-click every further line. A right-click on a picked line takes it off again."));
}

/// The part clicked last is what the export, the layout and the cloth look at.
#[test]
fn a_press_on_a_piece_makes_its_artboard_the_active_one() {
    let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
    app.run("file.new", json!({ "width": "50 cm", "height": "50 cm", "units": "Centimeters" })).unwrap();
    app.run("schnitt.testPiece", json!({})).unwrap();
    app.run("schnitt.testPiece", json!({})).unwrap();
    app.run("tool.select", json!({ "tool": "schnittCollar" })).unwrap();
    app.sync_views();
    let rect = app.session.active().unwrap().doc.artboards[1].rect;
    app.view_mut().unwrap().artboard = 0;
    send(&mut app, PointerKind::Down, rect.center());
    assert_eq!(app.view().unwrap().artboard, 1);
}

/// Another shape of a collar brings its measures: what nobody changed shows and counts as the new shape starts, what
/// somebody typed stays, and what was typed and taken back goes along again.
#[test]
fn a_choice_brings_the_values_that_follow_it() {
    const TOOL: &str = "schnittCollar";
    let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
    app.run("schnitt.testPiece", json!({})).unwrap();
    app.run("tool.select", json!({ "tool": TOOL })).unwrap();
    app.run("tool.setOption", json!({ "tool": TOOL, "values": { "kind": "shirtStand" } })).unwrap();
    let kind = schnitt_kern::book::Group::of("collar").unwrap().kind("shirtStand").unwrap();
    let start = |key: &str, shape: usize| kind.field(key).unwrap().starts.unwrap().1[shape];
    let label = |key: &str| format!("{} (cm)", kind.field(key).unwrap().label);
    let mut panel = Panel::new(app, body);
    panel.room(egui::vec2(320.0, 1400.0));
    let option = |panel: &Panel, key: &str| panel.app().session.tool_options()[key].as_f64().unwrap();
    let type_in = |panel: &mut Panel, key: &str, value: &str, end: egui::Key| {
        panel.click_role(&label(key), Role::SPIN_BUTTON);
        panel.key(egui::Key::A, egui::Modifiers::COMMAND);
        panel.type_text(&crate::tests::regional_text(value));
        panel.key(end, egui::Modifiers::NONE);
        panel.frame();
    };
    type_in(&mut panel, "fall", "6.25", egui::Key::Enter);
    assert!(panel.ctx().memory(|m| m.focused()).is_none(), "Enter leaves the field, so that the next one draws");
    type_in(&mut panel, "front", "9.75", egui::Key::Escape);
    type_in(&mut panel, "stand", &format!("{:.1}", start("stand", 0)), egui::Key::Enter);
    assert_eq!((option(&panel, "fall"), option(&panel, "front")), (6.25, start("front", 0)));
    panel.click_role("Shape", Role::COMBO_BOX);
    panel.click("High Stand with Two Buttons");
    for _ in 0..3 {
        panel.frame();
    }
    let high = 5;
    assert_ne!(start("stand", 0), start("stand", high));
    for key in ["stand", "front"] {
        assert_eq!(option(&panel, key), start(key, high), "{key}");
        let shown = panel.value_role(&label(key), Role::SPIN_BUTTON).unwrap();
        assert_eq!(shown, crate::tests::regional_text(&format!("{:.2}", start(key, high))), "{key}");
    }
    assert_eq!(option(&panel, "fall"), 6.25);
}
