//! The steps of a pattern in the window, with real clicks: the view that goes along, the tags on the canvas, the list
//! and the Steps tool.

use craft_geom::Point;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, vec2};
use vectorcraft_doc::{Document, NodeId};
use vectorcraft_tools::schnitt::{step::ID as STEPS_TOOL, steps};

use super::*;
use crate::i18n::LangExt as _;

/// The whole window in Pattern Pieces with a pattern of two steps: the test piece, and what became of it when a corner
/// was rounded.
struct Desk {
    app: VectorcraftApp,
    ctx: egui::Context,
    time: f64,
    mods: Modifiers,
    /// What the last frame painted.
    shapes: Vec<egui::Shape>,
}

impl Desk {
    fn new() -> Self {
        let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), Default::default());
        crate::workspaces::switch(&mut app, areas::Area::Pieces.name()).unwrap();
        app.run("schnitt.testPiece", json!({})).unwrap();
        app.ui.view.smart_guides = false;
        app.ui.view.snap_to_point = false;
        let mut desk = Self { app, ctx: crate::testing::ui_context(), time: 0.0, mods: Modifiers::NONE, shapes: vec![] };
        desk.rest();
        desk
    }

    fn with_step() -> Self {
        let mut desk = Self::new();
        desk.round(0);
        desk
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.1;
        let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 900.0)));
        let raw = egui::RawInput { events, time: Some(self.time), screen_rect, ..Default::default() };
        self.shapes = crate::testing::app_frame(&mut self.app, &self.ctx, raw).shapes.into_iter().map(|s| s.shape).collect();
        assert!(!self.app.ui.status.starts_with("Internal error:"), "{}", self.app.ui.status);
    }

    /// Long enough that the next press is no double click.
    fn rest(&mut self) {
        for _ in 0..8 {
            self.frame(vec![]);
        }
    }

    fn doc(&self) -> std::sync::Arc<Document> {
        self.app.session.active().unwrap().doc.clone()
    }

    /// A corner of the first piece on the artboard `index` becomes round, as the panel does it.
    fn round(&mut self, index: usize) {
        let id = self.piece(index);
        let p = vectorcraft_tools::schnitt::bridge::piece_of(&self.doc(), id).unwrap().piece.outline.nodes[0].p;
        let p = p.to_vec2() * (72.0 / 2.54);
        self.app.run("schnitt.round", json!({ "id": id.0, "corners": [[p.x, p.y]], "reach": 2.0 })).unwrap();
        self.rest();
    }

    fn pieces(&self, index: usize) -> Vec<NodeId> {
        let doc = self.doc();
        let on = |n: &&vectorcraft_doc::Node| steps::board_of(&doc, n) == Some(index);
        steps::objects(&doc).into_iter().filter(on).flat_map(|n| steps::pieces_in(&doc, n)).collect()
    }

    fn piece(&self, index: usize) -> NodeId {
        self.pieces(index)[0]
    }

    fn middle(&self, id: NodeId) -> Point {
        self.doc().node(id).unwrap().geometric_bounds().unwrap().center()
    }

    fn center(&self) -> Point {
        self.app.view().unwrap().center
    }

    fn shown(&self) -> usize {
        self.app.view().unwrap().artboard
    }

    fn screen(&self, p: Point) -> Pos2 {
        self.app.canvas_view().unwrap().to_screen(p)
    }

    /// The number in the tag of the step on the artboard `index`.
    fn tag(&self, index: usize) -> Pos2 {
        self.screen(self.doc().artboards[index].rect.origin()) + vec2(12.0, -14.0)
    }

    fn painted(&self, is: impl Fn(&egui::Shape) -> bool) -> bool {
        let mut left: Vec<&egui::Shape> = self.shapes.iter().collect();
        while let Some(shape) = left.pop() {
            match shape {
                egui::Shape::Vec(more) => left.extend(more),
                shape if is(shape) => return true,
                _ => {}
            }
        }
        false
    }

    /// Whether the artboard `index` has its tag on the canvas.
    fn has_tag(&self, index: usize) -> bool {
        let (name, at) = (self.doc().artboards[index].name.clone(), self.tag(index));
        self.painted(|s| matches!(s, egui::Shape::Text(t) if t.galley.text() == name && (t.pos - at).length() < 30.0))
    }

    /// Whether a piece is tinted in the colour of the step on the artboard `index`.
    fn is_tinted(&self, index: usize) -> bool {
        let [r, g, b] = steps::color_of(self.doc().artboards[index].role.step().unwrap());
        let tint = egui::Color32::from_rgba_unmultiplied(r, g, b, crate::schnitt::step_marks::TINT);
        self.painted(|s| matches!(s, egui::Shape::Mesh(mesh) if mesh.vertices.iter().any(|v| v.color == tint)))
    }

    fn go_to(&mut self, area: areas::Area) {
        crate::workspaces::switch(&mut self.app, area.name()).unwrap();
        self.overview();
    }

    /// Everything is in view.
    fn overview(&mut self) {
        self.app.run("view.fitAll", json!({})).unwrap();
        self.rest();
        self.app.view_mut().unwrap().zoom *= 0.8;
        self.rest();
    }

    fn button(&mut self, pos: Pos2, pressed: bool) {
        let event = Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: self.mods };
        self.frame(vec![event]);
    }

    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.frame(vec![Event::PointerMoved(from)]);
        self.frame(vec![]);
        self.button(from, true);
        self.frame(vec![Event::PointerMoved(from.lerp(to, 0.5))]);
        self.frame(vec![Event::PointerMoved(to)]);
        self.button(to, false);
        self.rest();
    }

    fn click(&mut self, at: Pos2) {
        self.frame(vec![Event::ModifiersChanged(self.mods), Event::PointerMoved(at)]);
        self.frame(vec![]);
        self.button(at, true);
        self.button(at, false);
        self.rest();
    }

    fn click_piece(&mut self, id: NodeId) {
        let at = self.screen(self.middle(id));
        self.click(at);
    }

    fn key(&mut self, key: Key) {
        let events = [true, false].map(|pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: self.mods });
        self.frame(events.to_vec());
        self.rest();
    }

    fn steps_tool(&mut self) {
        self.app.run("tool.select", json!({ "tool": STEPS_TOOL })).unwrap();
        self.rest();
    }

    fn chosen(&self) -> Option<usize> {
        let id = self.app.session.tool_options()["step"].as_u64()?;
        self.doc().artboards.iter().position(|a| u64::from(a.id) == id)
    }
}

fn near(a: Point, b: Point) -> bool {
    a.distance(b) < 1e-6
}

/// A change to a piece goes on in a new step beside it. The piece stays under the pointer, and undo and redo take the
/// view with them.
#[test]
fn the_view_goes_along_with_a_new_step_and_back_with_undo() {
    let mut desk = Desk::new();
    let id = desk.piece(0);
    let (was, center) = (desk.middle(id), desk.center());
    let on_screen = desk.screen(was);
    desk.round(0);
    assert_eq!(desk.pieces(1), [id], "the piece worked on lies in the new step");
    let by = desk.center() - center;
    assert!(by.x > 100.0, "{by:?}");
    let corner = |desk: &Desk| desk.screen(desk.doc().artboards[desk.shown()].rect.origin());
    let there = corner(&desk);
    assert_eq!(desk.shown(), 1);
    let moved = desk.screen(desk.middle(id));
    assert!(moved.distance(on_screen) < 40.0, "only the corner changed: {on_screen:?} {moved:?}");
    desk.app.run("edit.undo", json!({})).unwrap();
    desk.rest();
    assert!(near(desk.center(), center) && desk.shown() == 0, "{:?} {center:?}", desk.center());
    desk.app.run("edit.redo", json!({})).unwrap();
    desk.rest();
    assert!(near(desk.center(), center + by) && desk.shown() == 1);
    assert_eq!(corner(&desk), there);
    // Two changes, and both back.
    desk.round(1);
    let far = desk.center() - center;
    assert!(far.x > by.x + 100.0);
    for _ in 0..2 {
        desk.app.run("edit.undo", json!({})).unwrap();
    }
    desk.rest();
    assert!(near(desk.center(), center) && desk.shown() == 0);
}

/// The steps show in Pattern Pieces while they are turned on. In the other areas a change still makes one, and the view
/// goes along. The tag of a sheet shows everywhere.
#[test]
fn the_steps_show_in_pattern_pieces_only_and_can_be_turned_off() {
    use areas::Area;
    let mut desk = Desk::with_step();
    desk.app.run("schnitt.stepSet", json!({ "step": 0, "name": "Eins" })).unwrap();
    desk.app.run("schnitt.stepSet", json!({ "step": 1, "name": "Zwei" })).unwrap();
    desk.app.run(layout::LAY_OUT, json!({})).unwrap();
    let sheet = desk.doc().artboards.iter().position(|a| a.role == vectorcraft_doc::BoardRole::Sheet).unwrap();
    let see = |desk: &Desk| (desk.has_tag(0) && desk.has_tag(1), desk.is_tinted(0) && desk.is_tinted(1));
    let none = |desk: &Desk| !desk.has_tag(0) && !desk.has_tag(1) && !desk.is_tinted(0) && !desk.is_tinted(1);
    desk.go_to(Area::Pieces);
    assert_eq!(see(&desk), (true, true));
    assert!(desk.has_tag(sheet));
    desk.app.run(steps_panel::COLORS, json!({ "on": false })).unwrap();
    desk.rest();
    assert!(none(&desk) && desk.has_tag(sheet), "turned off");
    // Where a tag was, a click is for the tool.
    let shown = desk.shown();
    let other = usize::from(shown == 0);
    desk.steps_tool();
    desk.click(desk.tag(other));
    assert_eq!((desk.shown(), desk.chosen()), (shown, None));
    desk.app.run(steps_panel::COLORS, json!({ "on": true })).unwrap();
    for area in [Area::Drafting, Area::Layout] {
        desk.go_to(area);
        assert!(none(&desk) && desk.has_tag(sheet), "{area:?}");
    }

    desk.go_to(Area::Drafting);
    let (count, center) = (steps::steps(&desk.doc()).count(), desk.center());
    desk.round(1);
    assert_eq!(steps::steps(&desk.doc()).count(), count + 1);
    assert!(!near(desk.center(), center), "the view went along");
    desk.go_to(Area::Pieces);
    assert_eq!(see(&desk), (true, true));

    // With every step hidden by its eye the sheet keeps its tag.
    for step in 0..steps::steps(&desk.doc()).count() {
        let (index, _) = steps::steps(&desk.doc()).nth(step).unwrap();
        desk.app.run("schnitt.stepSet", json!({ "step": index, "hidden": true })).unwrap();
    }
    desk.overview();
    let sheet = desk.doc().artboards.iter().position(|a| a.role == vectorcraft_doc::BoardRole::Sheet).unwrap();
    assert!(none(&desk) && desk.has_tag(sheet), "every step hidden");
}

/// The settings of the Steps tool begin with the switch that shows the steps.
#[test]
fn the_steps_tool_has_the_switch_that_shows_the_steps() {
    let mut desk = Desk::with_step();
    desk.steps_tool();
    let mut panel = Panel::new(desk.app, body);
    panel.click(steps_panel::SHOW_COLORS);
    assert!(!panel.app().ui.view.step_colors);
    panel.click(steps_panel::SHOW_COLORS);
    assert!(panel.app().ui.view.step_colors);
}

/// Who looks at something else when a change is undone stays there.
#[test]
fn an_undo_out_of_sight_leaves_the_view_where_it_is() {
    let mut desk = Desk::with_step();
    let far = Point::new(-90_000.0, 0.0);
    desk.app.view_mut().unwrap().center = far;
    desk.app.run("edit.undo", json!({})).unwrap();
    assert!(near(desk.center(), far));
}

#[test]
fn a_change_with_a_tool_takes_the_view_along() {
    let mut app = app();
    let center = app.view().unwrap().center;
    let id = steps::newest(&app.session.active().unwrap().doc, None)[0];
    let middle = |app: &VectorcraftApp| app.session.active().unwrap().doc.node(id).unwrap().geometric_bounds().unwrap().center();
    let was = middle(&app);
    app.run("tool.select", json!({ "tool": facing::ID })).unwrap();
    app.sync_views();
    for kind in [PointerKind::Down, PointerKind::Up] {
        send(&mut app, kind, at(17.0, 48.0));
    }
    let doc = &app.session.active().unwrap().doc;
    let count = steps::steps(doc).count();
    let by = app.view().unwrap().center - center;
    if count == 2 {
        assert!((middle(&app) - was - by).hypot() < 60.0, "{by:?}");
    }
    assert_eq!(count, 2, "{}", app.ui.status);
}

/// Dragged by its tag a step goes with all that is in it, in one undo step. A click only makes it the active one.
#[test]
fn a_step_is_moved_by_its_tag() {
    let mut desk = Desk::with_step();
    desk.overview();
    assert_eq!(desk.shown(), 1);
    let undo = undo_steps(&desk.app);
    let at = desk.tag(0);
    desk.click(at);
    assert_eq!((desk.shown(), undo_steps(&desk.app)), (0, undo));

    let (first, second) = (desk.piece(0), desk.piece(1));
    let (was, other, board) = (desk.middle(first), desk.middle(second), desk.doc().artboards[1].rect);
    let (from, by) = (desk.tag(1), vec2(60.0, 40.0));
    desk.drag(from, from + by);
    let zoom = desk.app.canvas_view().unwrap().zoom;
    let moved = desk.middle(second) - other;
    assert!((moved.x * zoom - 60.0).abs() < 1.0 && (moved.y * zoom - 40.0).abs() < 1.0, "{moved:?}");
    assert!(near(desk.doc().artboards[1].rect.origin(), board.origin() + moved));
    assert!(near(desk.middle(first), was), "the other step stays");
    assert_eq!(undo_steps(&desk.app), undo + 1);
    assert_eq!(steps::steps(&desk.doc()).count(), 2, "moving is no change of the pattern");
    desk.app.run("edit.undo", json!({})).unwrap();
    assert!(near(desk.middle(second), other) && desk.doc().artboards[1].rect == board);
}

/// Where a tag lies on a piece, the press is for the tool.
#[test]
fn a_tag_leaves_a_press_on_a_piece_to_the_tool() {
    let mut desk = Desk::with_step();
    desk.overview();
    // The second step lies so far down that its tag is on the piece of the first one.
    let doc = desk.doc();
    let (piece, tag) = (desk.middle(desk.piece(0)), doc.artboards[1].rect.origin());
    let by = piece - tag;
    desk.app.run("schnitt.stepMove", json!({ "step": 1, "by": [by.x, by.y] })).unwrap();
    desk.steps_tool();
    let undo = undo_steps(&desk.app);
    desk.click(desk.tag(1));
    assert_eq!(desk.chosen(), Some(0), "the piece was clicked, not the tag on it");
    assert_eq!(undo_steps(&desk.app), undo);
}

/// The Steps tool: the step is chosen by its tag or by one of its pieces, and then a click puts a piece into it.
#[test]
fn the_steps_tool_puts_a_piece_into_the_chosen_step() {
    let mut desk = Desk::with_step();
    desk.overview();
    desk.steps_tool();
    assert_eq!(desk.chosen(), None);
    let (first, second) = (desk.piece(0), desk.piece(1));
    // A click on a piece without a choice chooses, and changes nothing.
    let undo = undo_steps(&desk.app);
    desk.click_piece(first);
    assert_eq!((desk.chosen(), undo_steps(&desk.app)), (Some(0), undo));
    // Escape lets go of it.
    desk.key(Key::Escape);
    assert_eq!((desk.chosen(), desk.app.session.tool_id()), (None, STEPS_TOOL));
    let at = desk.tag(1);
    desk.click(at);
    assert_eq!(desk.chosen(), Some(1));

    // With Alt a copy goes there, and the piece stays.
    desk.mods = Modifiers::ALT;
    desk.click_piece(first);
    desk.mods = Modifiers::NONE;
    desk.frame(vec![Event::ModifiersChanged(Modifiers::NONE)]);
    assert_eq!((desk.pieces(0), desk.pieces(1).len(), undo_steps(&desk.app)), (vec![first], 2, undo + 1), "{}", desk.app.ui.status);
    // Without it the piece itself.
    desk.click_piece(first);
    assert!(desk.pieces(1).contains(&first) && desk.pieces(1).contains(&second), "{}", desk.app.ui.status);
    assert_eq!(undo_steps(&desk.app), undo + 2);
    assert_eq!(desk.chosen(), Some(1), "the choice stays for the next piece");
}

/// A frame puts all the pieces that it touches into the step.
#[test]
fn a_frame_puts_several_pieces_into_the_chosen_step() {
    let mut desk = Desk::with_step();
    let first = desk.piece(0);
    desk.app.run("schnitt.toStep", json!({ "ids": [first.0], "step": 0, "copy": true })).unwrap();
    desk.overview();
    assert_eq!(desk.pieces(0).len(), 2);
    desk.steps_tool();
    desk.click(desk.tag(1));
    let (undo, moving) = (undo_steps(&desk.app), desk.pieces(0));
    let around = moving.iter().filter_map(|id| desk.doc().node(*id)?.geometric_bounds()).reduce(|a, b| a.union(b)).unwrap();
    // From beside the pieces, clear of the tag above them, to their middle.
    let from = desk.screen(Point::new(around.x0, around.center().y)) - vec2(4.0, 0.0);
    let to = desk.screen(Point::new(around.x1, around.y1)) + vec2(-2.0, 4.0);
    desk.drag(from, to);
    assert!(moving.iter().all(|id| desk.pieces(1).contains(id)), "{:?} {}", desk.pieces(1), desk.app.ui.status);
    assert_eq!(undo_steps(&desk.app), undo + 1);
}

/// The list: a click goes to a step, its name, its place, its eye and whether it is there at all change here.
#[test]
fn the_list_shows_and_arranges_the_steps() {
    let mut desk = Desk::with_step();
    desk.round(1);
    let names = ["Eins", "Zwei", "Drei"];
    for (i, name) in names.iter().enumerate() {
        desk.app.run("schnitt.stepSet", json!({ "step": i, "name": name })).unwrap();
    }
    let mut panel = Panel::new(desk.app, steps_panel::show);
    let named = |panel: &Panel| {
        let app = panel.app();
        let doc = app.session.active().unwrap().doc.clone();
        steps::steps(&doc).map(|(i, _)| doc.artboards[i].name.clone()).collect::<Vec<_>>()
    };
    assert_eq!(named(&panel), names);
    let shown = |panel: &Panel| panel.app().view().unwrap().artboard;
    assert_eq!(shown(&panel), 2);

    let first = panel.painted(names[0])[0];
    panel.click_at(first.center());
    panel.advance(1.0);
    assert_eq!(shown(&panel), 0);

    // Its place, with the button.
    panel.click_role("Move Step Down", Role::BUTTON);
    assert_eq!(named(&panel), [names[1], names[0], names[2]]);
    panel.click_role("Move Step Up", Role::BUTTON);
    assert_eq!(named(&panel), names);
    assert!(!panel.enabled_role("Move Step Up", Role::BUTTON), "it is the first one");

    // A double click renames it.
    panel.advance(1.0);
    panel.double_click_at(first.center());
    panel.key(egui::Key::A, Modifiers::COMMAND);
    panel.type_text("Grundform");
    panel.key(egui::Key::Enter, Modifiers::NONE);
    panel.frame();
    assert_eq!(named(&panel)[0], "Grundform");

    // Merged with the one before.
    panel.advance(1.0);
    assert!(!panel.enabled("Merge with Step Before"));
    let last = panel.painted(names[2])[0].center();
    panel.click_at(last);
    panel.advance(1.0);
    assert_eq!(shown(&panel), 2);
    panel.click("Merge with Step Before");
    assert_eq!(named(&panel).len(), 2, "{}", panel.app().ui.status);

    // The switches.
    panel.click(steps_panel::SHOW_COLORS);
    assert!(!panel.app().ui.view.step_colors);
    panel.click(steps_panel::EVERY_CHANGE);
    assert!(!panel.app().session.makes_steps());
}

/// Dragged in the list a step gets another place, and its eye hides it.
#[test]
fn a_step_is_dragged_in_the_list_and_hidden_by_its_eye() {
    let mut desk = Desk::with_step();
    desk.app.run("schnitt.stepSet", json!({ "step": 0, "name": "Eins" })).unwrap();
    desk.app.run("schnitt.stepSet", json!({ "step": 1, "name": "Zwei" })).unwrap();
    let mut panel = Panel::new(desk.app, steps_panel::show);
    let (one, two) = (panel.painted("Eins")[0], panel.painted("Zwei")[0]);
    panel.drag_between(two.center(), one.left_top() + vec2(30.0, 2.0), Modifiers::NONE);
    panel.advance(1.0);
    let order = |panel: &Panel| {
        let app = panel.app();
        let doc = app.session.active().unwrap().doc.clone();
        steps::steps(&doc).map(|(i, s)| (doc.artboards[i].name.clone(), s.hidden)).collect::<Vec<_>>()
    };
    assert_eq!(order(&panel), [("Zwei".to_owned(), false), ("Eins".to_owned(), false)]);
    // The eye is at the beginning of the row.
    let row = panel.painted("Eins")[0];
    panel.click_at(egui::pos2(12.0, row.center().y));
    assert_eq!(order(&panel)[1], ("Eins".to_owned(), true), "{:?}", panel.read_out());
}

/// "New Step" takes copies of the chosen pieces.
#[test]
fn a_new_step_takes_copies_of_what_is_selected() {
    let mut desk = Desk::new();
    let group = desk.doc().parent_of(desk.piece(0)).unwrap();
    desk.app.run("select.set", json!({ "ids": [group.0] })).unwrap();
    let mut panel = Panel::new(desk.app, steps_panel::show);
    panel.click_role("New Step", Role::BUTTON);
    let app = panel.app();
    let doc = app.session.active().unwrap().doc.clone();
    assert_eq!(steps::steps(&doc).count(), 2, "{}", app.ui.status);
    assert_eq!(app.view().unwrap().artboard, 1);
    let pieces =
        |i| steps::objects(&doc).into_iter().filter(|n| steps::board_of(&doc, n) == Some(i)).map(|n| steps::pieces_in(&doc, n).len()).sum::<usize>();
    assert_eq!((pieces(0), pieces(1)), (1, 1));
}

/// The names of steps are written in the language of the interface, with its decimal sign.
#[test]
fn steps_are_named_in_the_language_of_the_interface() {
    let words = crate::schnitt::step::words();
    crate::i18n::set_current(crate::i18n::Lang::from_code("de").unwrap());
    let (said, numbers) = ((words.say)("Changed by hand"), [3.0, 2.5].map(words.number));
    crate::i18n::set_current(crate::i18n::Lang::EN);
    assert_eq!(said, "Von Hand geändert");
    assert_eq!(numbers, ["3", "2,5"]);
}
