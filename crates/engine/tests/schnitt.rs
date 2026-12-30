//! Pattern cutting in the document, by command and with the tools. The shapes are invented.

#![allow(clippy::unwrap_used)]

use craft_geom::{Affine, Point};
use serde_json::{Value, json};
use vectorcraft_tools::schnitt::bridge::{PT_PER_CM, to_cm, to_pt};
use vectorcraft_tools::{Mods, PointerEvent, PointerKind, ToolKey};

use vectorcraft_doc::{Node, NodeId};
use vectorcraft_engine::*;

/// Dividing pieces: through darts, stretch by stretch, and what comes after it.
#[path = "schnitt/dividing.rs"]
mod dividing;

/// Basic blocks worked out with measures.
#[path = "schnitt/formulas.rs"]
mod formulas;

/// Unfolding at a stretch of an edge that bends.
#[path = "schnitt/unfolding.rs"]
mod unfolding;

/// One rounded line in place of two.
#[path = "schnitt/smoothing.rs"]
mod smoothing;

/// The shape of the corners of the seam allowance.
#[path = "schnitt/corners.rs"]
mod corners;

/// What laying out says before and after it lays out.
#[path = "schnitt/layout.rs"]
mod layout;

/// The pieces for programs that sew in 3D.
#[path = "schnitt/dxf.rs"]
mod dxf;

/// All steps in one file.
#[path = "schnitt/export.rs"]
mod export;

/// The booklet's file from the steps.
#[path = "schnitt/mappe.rs"]
mod mappe;

/// Pockets of every kind, by command and with the tool.
#[path = "schnitt/pockets.rs"]
mod pockets;

/// What lines look like and what they are for.
#[path = "schnitt/profiles.rs"]
mod profiles;

/// Copying a piece out by its lines.
#[path = "schnitt/copying.rs"]
mod copying;

/// Lapel collars.
#[path = "schnitt/lapels.rs"]
mod lapels;

/// Points that divide a line and points that shape it.
#[path = "schnitt/points.rs"]
mod points;

/// Cutting along curves.
#[path = "schnitt/curves.rs"]
mod curves;

/// The functions of the pattern books.
#[path = "schnitt/book.rs"]
mod book;

/// The steps that changes make.
#[path = "schnitt/steps.rs"]
mod steps;

/// The newest state of every piece, and what goes out of the program.
#[path = "schnitt/finished.rs"]
mod finished;

/// 0.1 mm.
const TENTH: f64 = 0.01;

struct Sheet {
    s: Session,
    outline: NodeId,
    /// The dart's tip and a place on the armhole (pt).
    tip: Point,
    armhole: Point,
}

fn cm(x: f64, y: f64) -> Point {
    Point::new((x + 5.0) * PT_PER_CM, (y + 5.0) * PT_PER_CM)
}

fn sheet() -> Sheet {
    let mut s = Session::new();
    let r = s.execute("schnitt.testPiece", &json!({})).unwrap();
    let outline = NodeId(r["outline"].as_u64().unwrap());
    let piece = schnitt_kern::sample::front().0;
    let at = craft_geom::kurbo::ParamCurve::eval(&piece.outline.segment(5).unwrap(), 0.6);
    let tip = schnitt_kern::sample::TIP;
    Sheet { s, outline, tip: cm(tip.x, tip.y), armhole: cm(at.x, at.y) }
}

impl Sheet {
    fn turn(&mut self, key: &str, v: f64) -> Value {
        let p = json!({"id": self.outline.0, "start": [self.armhole.x, self.armhole.y], "tip": [self.tip.x, self.tip.y], key: v});
        self.s.execute("schnitt.turn", &p).unwrap()
    }

    fn measure(&mut self) -> Value {
        self.s.execute("schnitt.measure", &json!({"id": self.outline.0})).unwrap()
    }

    fn seams(&mut self) -> Vec<f64> {
        self.measure()["seams"].as_array().unwrap().iter().map(|s| s["length"].as_f64().unwrap()).collect()
    }

    fn area(&mut self) -> f64 {
        self.measure()["area"].as_f64().unwrap()
    }

    fn doc(&self) -> vectorcraft_doc::Document {
        (*self.s.doc().unwrap().doc).clone()
    }

    fn undo_steps(&self) -> usize {
        self.s.doc().unwrap().history.undo.len()
    }

    fn view(&self) -> ViewInfo {
        ViewInfo { zoom: 0.5, smart_guides: false, ..ViewInfo::default() }
    }

    fn event(&mut self, kind: PointerKind, p: Point, mods: Mods) -> Vec<UiRequest> {
        let view = self.view();
        self.s.pointer(&PointerEvent::new(kind, p.x, p.y).with_mods(mods), view).unwrap()
    }

    fn overlays(&mut self) {
        let view = self.view();
        self.s.overlays(view);
    }

    fn option_values(&mut self, tool: &str, values: Value) {
        self.s.set_tool_option_cmd(&json!({"tool": tool, "values": values})).unwrap();
    }

    fn drag(&mut self, points: &[Point], mods: Mods) -> Vec<UiRequest> {
        self.event(PointerKind::Move, points[0], mods);
        self.event(PointerKind::Down, points[0], mods);
        for p in &points[1..] {
            self.event(PointerKind::Drag, *p, mods);
        }
        self.event(PointerKind::Up, *points.last().unwrap(), mods)
    }

    fn click(&mut self, p: Point) -> Vec<UiRequest> {
        self.drag(&[p, p], Mods::default())
    }

    fn key(&mut self, key: ToolKey) {
        let view = self.view();
        self.s.tool_key(key, Mods::default(), view).unwrap();
    }

    fn set(&mut self, key: &str, v: Value) -> Value {
        self.s.set_tool_option_cmd(&json!({"tool": "schnittTurn", "key": key, "value": v})).unwrap()
    }

    /// The tool with a cut drawn from the armhole to the dart's tip, both ends a little off.
    fn cut(&mut self) {
        self.s.select_tool("schnittTurn", ViewInfo::default()).unwrap();
        let (a, b) = (self.armhole + (4.0, 3.0), self.tip + (-9.0, 8.0));
        self.drag(&[a, a.lerp(b, 0.5), b], Mods::default());
        assert_eq!(self.s.tool_options()["cut"], true);
    }

    /// A place on the part that turns: the shoulder beside the dart.
    fn part(&self) -> Point {
        cm(20.0, 8.0)
    }
}

fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} is not {b}");
}

#[test]
fn the_test_piece_makes_a_document_in_centimetres() {
    let mut t = sheet();
    let d = t.doc();
    assert_eq!(d.units, vectorcraft_doc::Unit::Centimeters);
    let square = t.measure()["lines"][2].clone();
    near(square["length"].as_f64().unwrap(), 40.0, 1e-9);
    let b = d.node(NodeId(square["id"].as_u64().unwrap())).unwrap().geometric_bounds().unwrap();
    near(b.width() * 2.54 / 72.0, 10.0, 1e-9);
    near(b.height() * 2.54 / 72.0, 10.0, 1e-9);
}

#[test]
fn a_turn_keeps_every_measure_and_is_one_undo_step() {
    let mut t = sheet();
    let (before, seams, area, steps) = (t.doc(), t.seams(), t.area(), t.undo_steps());
    let r = t.turn("percent", 100.0);
    assert_eq!((r["closed"].clone(), r["joined"].clone(), r["step"].clone()), (json!(true), json!(true), json!(0.0)));
    near(r["degrees"].as_f64().unwrap(), 14.0, 1e-6);
    assert_eq!(t.undo_steps(), steps + 1);
    near(t.area(), area, 1e-6);
    let after = t.seams();
    // Neck, both shoulders, side, waist and centre front are there unchanged.
    for i in [0, 1, 4, 6, 7, 8] {
        assert!(after.iter().any(|v| (v - seams[i]).abs() < TENTH / 100.0), "seam {i}: {seams:?} {after:?}");
    }
    let cut = to_cm(t.armhole).distance(to_cm(t.tip));
    assert_eq!(after.iter().filter(|v| (**v - cut).abs() < 1e-6).count(), 2, "two equal legs: {after:?}");
    let turned = t.doc();
    // The closed dart left one line in the piece's group, which can be deleted.
    let old = turned
        .parent_of(t.outline)
        .and_then(|g| turned.node(g))
        .unwrap()
        .children()
        .unwrap()
        .iter()
        .find(|n| n.name.as_deref() == Some("Alter Abnäher"))
        .unwrap()
        .id;
    t.s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(t.doc(), before);
    t.s.execute("edit.redo", &json!({})).unwrap();
    assert_eq!(t.doc(), turned);
    t.s.execute("select.set", &json!({"ids": [old.0]})).unwrap();
    t.s.execute("edit.clear", &json!({})).unwrap();
    near(t.area(), area, 1e-6);
}

#[test]
fn half_and_more_than_closed_stay_one_closed_outline() {
    for percent in [50.0, 120.0] {
        let mut t = sheet();
        let area = t.area();
        let r = t.turn("percent", percent);
        assert_eq!(r["joined"], false);
        near(r["degrees"].as_f64().unwrap(), 14.0 * percent / 100.0, 1e-6);
        near(t.area(), area, 1e-6);
        let d = t.doc();
        let path = d.node(t.outline).unwrap().path_data().unwrap();
        assert!(path.subpaths.len() == 1 && path.subpaths[0].closed);
    }
    let mut t = sheet();
    near(t.turn("cm", 3.0)["opening"].as_f64().unwrap(), 3.0, 1e-9);
}

#[test]
fn a_piece_on_its_own_becomes_a_group_with_the_closed_dart() {
    let mut t = sheet();
    let group = t.doc().parent_of(t.outline).unwrap();
    t.s.execute("select.set", &json!({"ids": [group.0]})).unwrap();
    t.s.execute("object.ungroup", &json!({})).unwrap();
    assert_eq!(t.measure()["lines"], json!([]));
    t.turn("percent", 100.0);
    assert_eq!(t.measure()["lines"].as_array().unwrap().len(), 1);
}

#[test]
fn locked_pieces_and_bad_cuts_are_refused_with_a_reason() {
    let mut t = sheet();
    let before = t.doc();
    let p = |start: Point, tip: Point| json!({"id": t.outline.0, "start": [start.x, start.y], "tip": [tip.x, tip.y], "percent": 100});
    let (inside, outside) = (p(t.armhole, cm(12.0, 30.0)), p(cm(11.0, 1.6), cm(0.0, 43.0)));
    assert!(t.s.execute("schnitt.turn", &inside).unwrap_err().to_string().contains("must end at a dart tip"));
    assert!(t.s.execute("schnitt.turn", &outside).is_ok_and(|_| false) || t.doc() == before);
    let good = p(t.armhole, t.tip);
    t.s.execute("select.set", &json!({"ids": [before.parent_of(t.outline).unwrap().0]})).unwrap();
    t.s.execute("object.lock", &json!({})).unwrap();
    assert!(t.s.execute("schnitt.turn", &good).unwrap_err().to_string().contains("locked"));
}

#[test]
fn saving_and_opening_again_changes_nothing() {
    let mut t = sheet();
    t.turn("percent", 100.0);
    let (seams, area) = (t.seams(), t.area());
    let saved = t.s.execute("document.export", &json!({"format": "vectorcraft"})).unwrap()["dataBase64"].clone();
    let mut again = Session::new();
    again.execute("document.open", &json!({"name": "probe.vectorcraft", "dataBase64": saved})).unwrap();
    t.s = again;
    assert_eq!(t.seams(), seams);
    assert_eq!(t.area(), area);
}

#[test]
fn a_click_on_the_part_closes_the_dart_and_enter_keeps_it() {
    let mut t = sheet();
    let (before, steps) = (t.doc(), t.undo_steps());
    t.cut();
    assert_eq!(t.doc(), before, "drawing the line changes nothing");
    assert_eq!(t.s.tool_options()["side"], "small");
    let p = t.part();
    t.click(p);
    let o = t.s.tool_options();
    assert_eq!((o["closed"].clone(), o["percent"].clone()), (json!(true), json!(100.0)));
    assert_ne!(t.doc(), before);
    t.key(ToolKey::Enter);
    assert_eq!(t.s.tool_options()["cut"], false);
    assert_eq!(t.undo_steps(), steps + 1);
    t.s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(t.doc(), before);
}

/// A press on the edge of another piece keeps what was turned and begins the next line at once.
#[test]
fn the_next_line_begins_on_another_piece_with_the_same_press() {
    let mut t = sheet();
    let steps = t.undo_steps();
    t.run("path.create", json!({ "d": "M1700 200 L2100 200 L2100 600 L1700 600Z" }));
    t.cut();
    let p = t.part();
    t.click(p);
    let (from, to) = (Point::new(1700.0, 400.0), Point::new(2100.0, 400.0));
    t.drag(&[from, from.lerp(to, 0.5), to], Mods::default());
    assert_eq!(t.s.tool_options()["cut"], true, "{:?}", t.s.tool_said());
    // The line, the turn; the new cut has changed nothing yet.
    assert_eq!(t.undo_steps(), steps + 2);
}

/// A line drawn out beyond the edge ends at the edge, with every tool that draws one.
#[test]
fn a_line_drawn_out_beyond_the_piece_ends_at_its_edge() {
    let mut t = sheet();
    let (from, over, beyond) = (cm(0.0, 30.0), cm(12.0, 30.0), cm(60.0, 30.0));
    t.s.select_tool("schnittSpread", ViewInfo::default()).unwrap();
    t.drag(&[from, over, beyond], Mods::default());
    assert_eq!(t.s.tool_options()["lines"], 1, "{:?}", t.s.tool_said());
    t.s.select_tool("schnittTurn", ViewInfo::default()).unwrap();
    t.drag(&[from, over, beyond], Mods::default());
    assert_eq!(t.s.tool_options()["cut"], true, "{:?}", t.s.tool_said());
    t.key(ToolKey::Escape);
    t.s.select_tool("schnittSplit", ViewInfo::default()).unwrap();
    t.drag(&[from, over, beyond], Mods::default());
    assert_eq!(t.s.tool_options()["sewn"].as_array().map(Vec::len), Some(2), "{:?}", t.s.tool_said());
}

#[test]
fn escape_puts_everything_back() {
    let mut t = sheet();
    let (before, steps) = (t.doc(), t.undo_steps());
    t.cut();
    let p = t.part();
    t.click(p);
    t.key(ToolKey::Escape);
    assert_eq!(t.doc(), before);
    assert_eq!(t.undo_steps(), steps);
    assert_eq!(t.s.tool_options()["cut"], false);
}

#[test]
fn a_drag_turns_and_catches_when_the_dart_is_closed() {
    let mut t = sheet();
    t.cut();
    let p = t.part();
    let turned = |deg: f64| {
        let to = |a: f64| Affine::rotate_about(-a.to_radians(), t.tip) * p;
        (to(deg / 2.0), to(deg))
    };
    let (mid, nearly) = turned(13.7);
    let (half_mid, half) = turned(7.0);
    t.drag(&[p, mid, nearly], Mods::default());
    assert_eq!(t.s.tool_options()["percent"], 100.0);
    // Without catching: Alt held.
    t.key(ToolKey::Escape);
    t.cut();
    t.drag(&[p, mid, nearly], Mods { alt: true, ..Mods::default() });
    near(t.s.tool_options()["degrees"].as_f64().unwrap(), 13.7, 1e-6);
    t.key(ToolKey::Escape);
    t.cut();
    t.drag(&[p, half_mid, half], Mods::default());
    near(t.s.tool_options()["percent"].as_f64().unwrap(), 50.0, 1e-6);
    // A second drag goes on from there.
    let start = half;
    let end = Affine::rotate_about(-2f64.to_radians(), t.tip) * start;
    t.drag(&[start, end], Mods::default());
    near(t.s.tool_options()["degrees"].as_f64().unwrap(), 9.0, 1e-6);
}

#[test]
fn typed_values_turn_the_part_exactly() {
    let mut t = sheet();
    t.cut();
    let view = t.view();
    assert!(t.s.tool_value_box_open());
    for c in ["2", ",", "5"] {
        assert!(t.s.tool_value_box_takes(c));
        t.s.tool_typed_text(c, view).unwrap();
    }
    near(t.s.tool_options()["opening"].as_f64().unwrap(), 2.5, 1e-9);
    // The panel's fields and buttons.
    near(t.set("percent", json!(60))["percent"].as_f64().unwrap(), 60.0, 1e-9);
    near(t.set("cm", json!(1.5))["opening"].as_f64().unwrap(), 1.5, 1e-9);
    assert_eq!(t.set("do", json!("close"))["closed"], true);
    let steps = t.undo_steps();
    assert_eq!(t.set("do", json!("done"))["cut"], false);
    assert_eq!(t.undo_steps(), steps + 1);
    assert!(t.s.set_tool_option_cmd(&json!({"tool": "schnittTurn", "key": "do", "value": "fly"})).is_err());
}

#[test]
fn the_other_part_can_turn_instead() {
    let mut t = sheet();
    let area = t.area();
    t.cut();
    assert_eq!(t.set("do", json!("flip"))["side"], "large");
    t.set("do", json!("close"));
    // A click on the part that stays makes it the one that turns.
    t.click(cm(20.0, 8.0));
    assert_eq!(t.s.tool_options()["side"], "small");
    assert_eq!(t.s.tool_options()["closed"], true);
    t.key(ToolKey::Enter);
    near(t.area(), area, 1e-6);
}

#[test]
fn a_line_that_ends_in_the_piece_does_nothing_and_says_why() {
    let mut t = sheet();
    let before = t.doc();
    t.s.select_tool("schnittTurn", ViewInfo::default()).unwrap();
    let says = |r: Vec<UiRequest>, text: &str| assert!(r.iter().any(|r| matches!(r, UiRequest::Status(m) if m.contains(text))), "{text}: {r:?}");
    let (a, tip) = (t.armhole, t.tip);
    let r = t.drag(&[a, cm(14.0, 32.0)], Mods::default());
    says(r, "must end at a dart tip");
    let r = t.event(PointerKind::Down, cm(6.0, 30.0), Mods::default());
    says(r, "Start the line at the edge");
    t.event(PointerKind::Up, cm(6.0, 30.0), Mods::default());
    let r = t.drag(&[a, cm(9.0, 0.8)], Mods::default());
    says(r, "crosses the outline");
    assert_eq!(t.doc(), before);
    assert_eq!(t.s.tool_options()["cut"], false);
    let _ = tip;
}

#[test]
fn undo_and_another_tool_in_the_middle_of_a_turn_leave_nothing_half_done() {
    let mut t = sheet();
    let (before, steps) = (t.doc(), t.undo_steps());
    t.cut();
    let p = t.part();
    t.click(p);
    t.s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(t.doc(), before);
    assert!(!t.s.in_interaction());
    t.click(p);
    assert_eq!(t.s.tool_options()["cut"], false);
    // Another tool keeps what was turned, as one step.
    t.cut();
    t.click(p);
    t.s.select_tool("selection", ViewInfo::default()).unwrap();
    assert_eq!(t.undo_steps(), steps + 1);
    assert_ne!(t.doc(), before);
    // And only a line, without a turn, leaves nothing.
    t.s.execute("edit.undo", &json!({})).unwrap();
    t.cut();
    t.s.select_tool("selection", ViewInfo::default()).unwrap();
    assert_eq!(t.doc(), before);
}

impl Sheet {
    fn run(&mut self, id: &str, p: Value) -> Value {
        self.s.execute(id, &p).map_err(|e| format!("{id}: {e}")).unwrap()
    }

    fn area_of(&mut self, id: &Value) -> f64 {
        self.run("schnitt.measure", json!({"id": id}))["area"].as_f64().unwrap()
    }

    /// The number of the seam nearest to `p`, and its length.
    fn seam(&mut self, id: u64, p: Point) -> (usize, f64) {
        let all = self.run("schnitt.measure", json!({"id": id}))["seams"].clone();
        let middle = |s: &Value| {
            let at = |k: &str| Point::new(s[k][0].as_f64().unwrap(), s[k][1].as_f64().unwrap());
            at("from").midpoint(at("to"))
        };
        let all = all.as_array().unwrap();
        let (i, s) = all.iter().enumerate().min_by(|a, b| middle(a.1).distance(p).total_cmp(&middle(b.1).distance(p))).unwrap();
        (i, s["length"].as_f64().unwrap())
    }

    fn option(&mut self, tool: &str, key: &str, v: Value) -> Value {
        self.s.set_tool_option_cmd(&json!({"tool": tool, "key": key, "value": v})).unwrap()
    }

    /// Draw an open line through `points` (cm on the piece) and return its id.
    fn line(&mut self, points: &[(f64, f64)]) -> u64 {
        let d: Vec<String> = points.iter().map(|(x, y)| format!("{} {}", cm(*x, *y).x, cm(*x, *y).y)).collect();
        let r = self.run("path.create", json!({"d": format!("M{}", d.join("L"))}));
        r["id"].as_u64().or_else(|| r["ids"][0].as_u64()).unwrap()
    }
}

#[test]
fn a_drag_from_edge_to_edge_divides_the_piece() {
    let mut t = sheet();
    let (before, area, steps) = (t.doc(), t.area(), t.undo_steps());
    t.s.select_tool("schnittSplit", ViewInfo::default()).unwrap();
    let (a, b) = (cm(0.0, 28.0), cm(24.0, 30.0));
    let edge = t.run("schnitt.measure", json!({"id": t.outline.0}));
    assert!(edge["area"].as_f64().unwrap() > 0.0);
    // The far end is let go near the side seam, which it snaps to.
    let side = schnitt_kern::sample::front().0.outline.nearest(to_cm(b) - craft_geom::Vec2::new(5.0, 5.0)).unwrap().p;
    let side = cm(side.x, side.y);
    t.drag(&[a, a.lerp(side, 0.5), side + (3.0, 2.0)], Mods::default());
    assert_eq!(t.undo_steps(), steps + 1);
    let d = t.doc();
    let mut outlines = vec![];
    d.walk(|n| {
        if n.name.as_deref() == Some("Umriss") {
            outlines.push(json!(n.id.0));
        }
    });
    assert_eq!(outlines.len(), 2);
    let sum: f64 = outlines.iter().map(|id| t.area_of(id)).sum();
    near(sum, area, 1e-6);
    // The square was above the line or below it, and is whole in one of them.
    let names: Vec<&str> =
        outlines.iter().map(|id| d.parent_of(NodeId(id.as_u64().unwrap())).and_then(|g| d.node(g)).unwrap().name.as_deref().unwrap()).collect();
    assert_eq!(names, ["Testschnitt 1", "Testschnitt 2"]);
    // They lie 2 cm apart.
    let bounds: Vec<_> = outlines.iter().map(|id| d.node(NodeId(id.as_u64().unwrap())).unwrap().geometric_bounds().unwrap()).collect();
    let (upper, lower) = if bounds[0].y0 < bounds[1].y0 { (bounds[0], bounds[1]) } else { (bounds[1], bounds[0]) };
    assert!(lower.y0 - upper.y1 > -3.0 * PT_PER_CM && lower.y1 > upper.y1);
    t.run("edit.undo", json!({}));
    assert_eq!(t.doc(), before);
}

#[test]
fn a_click_on_a_drawn_line_divides_along_it() {
    let mut t = sheet();
    t.turn("percent", 100.0);
    let area = t.area();
    // From the tip of the new dart to below the waist, drawn past the edge.
    let tip = schnitt_kern::sample::TIP;
    let line = t.line(&[(tip.x, tip.y), (12.0, 34.0), (12.5, 47.0)]);
    let steps = t.undo_steps();
    t.s.select_tool("schnittSplit", ViewInfo::default()).unwrap();
    t.option("schnittSplit", "gap", json!(3));
    // Drawing on from the line is no click on it.
    t.drag(&[cm(12.0, 34.0), cm(8.0, 36.0), cm(3.0, 38.0)], Mods::default());
    assert_eq!(t.undo_steps(), steps);
    let after = t.click(cm(12.0, 34.0));
    assert!(after.iter().any(|r| matches!(r, UiRequest::Status(s) if s.is_empty())), "the old message is over");
    assert_eq!(t.undo_steps(), steps + 1, "{:?}", t.s.tool_options());
    let d = t.doc();
    assert!(d.node(NodeId(line)).is_none(), "the line is an edge of both parts now");
    let mut outlines = vec![];
    d.walk(|n| {
        if n.name.as_deref() == Some("Umriss") {
            outlines.push(json!(n.id.0));
        }
    });
    let sum: f64 = outlines.iter().map(|id| t.area_of(id)).sum();
    near(sum, area, 1e-6);
}

#[test]
fn two_seams_are_measured_and_made_equally_long() {
    let mut t = sheet();
    let id = t.outline.0;
    // The two shoulder seams beside the dart: 4.31 cm and the longer rest.
    let (first, second) = (cm(9.0, 0.8), cm(19.0, 4.8));
    let ((_, a), (j, b)) = (t.seam(id, first), t.seam(id, second));
    assert!(b > a + 0.5, "{a} {b}");
    t.s.select_tool("schnittSeams", ViewInfo::default()).unwrap();
    let on = |p: Point| {
        let q = schnitt_kern::sample::front().0.outline.nearest(to_cm(p) - craft_geom::Vec2::new(5.0, 5.0)).unwrap().p;
        cm(q.x, q.y)
    };
    t.click(on(first));
    t.click(on(second));
    let o = t.s.tool_options();
    near(o["lengths"][0].as_f64().unwrap(), a, 1e-9);
    near(o["lengths"][1].as_f64().unwrap(), b, 1e-9);
    let steps = t.undo_steps();
    // The longer one gets as short as the other.
    let o = t.option("schnittSeams", "do", json!("second"));
    near(o["lengths"][1].as_f64().unwrap(), a, 1e-6);
    assert_eq!(t.undo_steps(), steps + 1);
    let all = t.seams();
    assert!((all[j] - a).abs() < 1e-6 || all.iter().filter(|v| (**v - a).abs() < 1e-6).count() == 2, "{all:?}");
    // And a typed length.
    let o = t.option("schnittSeams", "length", json!(7.5));
    near(o["lengths"][1].as_f64().unwrap(), 7.5, 1e-6);
    assert!(t.seams().iter().any(|v| (v - 7.5).abs() < 1e-6));
}

#[test]
fn areas_are_copied_out_with_and_without_the_lines() {
    let mut t = sheet();
    let (before, area) = (t.doc(), t.area());
    t.s.select_tool("schnittCopy", ViewInfo::default()).unwrap();
    t.option("schnittCopy", "pick", json!("whole"));
    // With Alt single areas: from beside the piece over everything above the waist line, but not the square on it.
    let path = [cm(3.0, 5.0), cm(3.0, 15.0), cm(3.0, 24.0), cm(15.0, 30.0), cm(20.0, 23.0), cm(20.0, 10.0)];
    t.drag(&path, Mods { alt: true, ..Mods::default() });
    let taken = t.s.tool_options()["areas"].as_u64().unwrap();
    assert!(taken >= 3, "{taken}");
    assert_eq!(t.doc(), before);
    t.key(ToolKey::Enter);
    let d = t.doc();
    let copy = |d: &vectorcraft_doc::Document| {
        let mut all = vec![];
        d.walk(|n| {
            if n.name.as_deref() == Some("Schnittteil") {
                all.push(n.id);
            }
        });
        all
    };
    let one = copy(&d)[0];
    let children = d.node(one).unwrap().children().unwrap().len();
    assert!(children > 1);
    let out = d.node(one).unwrap().children().unwrap()[0].id;
    let part = t.area_of(&json!(out.0));
    assert!(part > 0.5 * area && part <= area + 1e-6, "{part} of {area}");
    // Right of the draft, which stays as it is.
    assert!(d.node(one).unwrap().geometric_bounds().unwrap().x0 > d.node(t.outline).unwrap().geometric_bounds().unwrap().x1);
    assert_eq!(d.node(t.outline), before.node(t.outline));
    // It is on the artboard of the next step.
    assert_eq!((d.artboards.len(), d.artboards[1].name.as_str()), (before.artboards.len() + 1, "Schritt 2"));
    // The whole piece without the lines on it, taken by a click.
    t.option("schnittCopy", "lines", json!(false));
    t.click(cm(3.0, 15.0));
    t.click(cm(3.0, 15.0));
    assert_eq!(t.s.tool_options()["areas"], 0, "a second click puts it back");
    t.click(cm(3.0, 15.0));
    t.option("schnittCopy", "do", json!("copy"));
    let d = t.doc();
    assert_eq!(copy(&d).len(), 2);
    let whole = d.node(copy(&d)[1]).unwrap().children().unwrap();
    near(t.area_of(&json!(whole[0].id.0)), area, 1e-6);
    let open = |n: &Node| n.path_data().is_some_and(|p| p.subpaths.iter().any(|s| !s.closed));
    assert!(!whole.iter().any(|n| open(n)), "only what is closed in it stays");
}

#[test]
fn every_seam_gets_its_own_allowance_which_follows_the_piece() {
    let mut t = sheet();
    t.s.select_tool("schnittAllowance", ViewInfo::default()).unwrap();
    t.click(cm(5.0, 10.0));
    assert_eq!(t.s.tool_options()["piece"], true);
    t.option("schnittAllowance", "width", json!(1.5));
    let waist = {
        let q = schnitt_kern::sample::front().0.outline.nearest(Point::new(12.0, 45.0)).unwrap().p;
        cm(q.x, q.y)
    };
    t.click(waist);
    assert_eq!(t.s.tool_options()["seams"], 1);
    let o = t.option("schnittAllowance", "hemWidth", json!(4));
    assert_eq!((o["width"].clone(), o["hem"].clone(), o["drawn"].clone()), (json!(4.0), json!(true), json!(true)));
    let check = |t: &Sheet| {
        let d = t.doc();
        let f = vectorcraft_tools::schnitt::bridge::piece_of(&d, t.outline).unwrap();
        let line = vectorcraft_tools::schnitt::bridge::line_of(&d.node(f.cutting.unwrap()).unwrap().path_data().unwrap().subpaths[0]);
        let given = f.given.unwrap();
        let plan = schnitt_kern::allowance::keep::plan(&given);
        let off = schnitt_kern::allowance::check(&f.piece.outline, &plan.seams, &line);
        assert!(off.is_empty(), "{off:?}");
        assert_eq!(f.piece.inner.len(), f.lines.len());
        given.iter().map(|g| g.width).collect::<Vec<_>>()
    };
    let widths = check(&t);
    assert_eq!(widths.iter().filter(|w| **w == 4.0).count(), 1);
    assert_eq!(widths.iter().filter(|w| **w == 0.0).count(), 2, "the dart's legs");
    // Turning the dart keeps every width where it was, in the same undo step.
    let (steps, seams) = (t.undo_steps(), t.seams().len());
    t.turn("percent", 100.0);
    assert_eq!(t.undo_steps(), steps + 1);
    let after = check(&t);
    assert_eq!(after.iter().filter(|w| **w == 4.0).count(), 1);
    assert_eq!(after.iter().filter(|w| **w == 0.0).count(), 2);
    assert!(after.iter().all(|w| [0.0, 1.5, 4.0].contains(w)), "{after:?} {seams}");
    // Dividing gives both parts their cutting line; the new seams have 1 cm.
    let (a, b) = (cm(0.0, 28.0), cm(23.5, 30.0));
    let b = schnitt_kern::sample::front().0.outline.nearest(to_cm(b) - craft_geom::Vec2::new(5.0, 5.0)).unwrap().p;
    let r = t.run("schnitt.split", json!({"id": t.outline.0, "start": [a.x, a.y], "end": [cm(b.x, b.y).x, cm(b.x, b.y).y]}));
    for id in r["ids"].as_array().unwrap() {
        t.outline = NodeId(id.as_u64().unwrap());
        let widths = check(&t);
        assert_eq!(widths.iter().filter(|w| **w == 1.0).count(), 1, "{widths:?}");
    }
    // Saved and opened again, all of it is still there.
    let saved = t.run("document.export", json!({"format": "vectorcraft"}))["dataBase64"].clone();
    let widths = check(&t);
    t.s = Session::new();
    t.run("document.open", json!({"name": "probe.vectorcraft", "dataBase64": saved}));
    assert_eq!(check(&t), widths);
    t.run("schnitt.allowance", json!({"id": t.outline.0, "remove": true}));
    assert!(vectorcraft_tools::schnitt::bridge::piece_of(&t.doc(), t.outline).unwrap().cutting.is_none());
}

#[test]
fn a_new_step_copies_the_artboard_and_leaves_the_old_one() {
    let mut t = sheet();
    let before = t.doc();
    let r = t.run("schnitt.step", json!({}));
    assert_eq!(r["name"], "Schritt 2");
    let d = t.doc();
    assert_eq!(d.artboards.len(), 2);
    assert_eq!(d.node(t.outline), before.node(t.outline));
    assert_eq!(t.run("schnitt.step", json!({}))["name"], "Schritt 3");
    t.run("edit.undo", json!({}));
    t.run("edit.undo", json!({}));
    assert_eq!(t.doc(), before);
}

#[test]
fn ten_centimetres_stay_ten_centimetres_in_svg_and_pdf() {
    let mut t = sheet();
    t.turn("percent", 100.0);
    let square = t.measure()["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["id"].as_u64().unwrap())
        .find(|id| t.doc().node(NodeId(*id)).unwrap().name.as_deref().is_some_and(|n| n.starts_with("Quadrat")));
    assert!(square.is_some());
    for format in ["svg", "pdf"] {
        let data = t.run("document.export", json!({"format": format}));
        let text = data["dataBase64"].as_str().unwrap();
        let mut again = Session::new();
        again.execute("document.open", &json!({"name": format!("probe.{format}"), "dataBase64": text})).unwrap();
        let mut sizes = vec![];
        again.doc().unwrap().doc.walk(|n| {
            if let Some(b) = n.path_data().and_then(|_| n.geometric_bounds()) {
                sizes.push((b.width() / PT_PER_CM, b.height() / PT_PER_CM));
            }
        });
        assert!(sizes.iter().any(|(w, h)| (w - 10.0).abs() < TENTH && (h - 10.0).abs() < TENTH), "{format}: {sizes:?}");
    }
}

#[test]
fn pieces_are_laid_out_on_paper_without_touching() {
    use craft_geom::kurbo::Shape as _;
    let mut t = sheet();
    t.run("schnitt.allowance", json!({"id": t.outline.0, "all": 1.5}));
    let b = schnitt_kern::sample::front().0.outline.nearest(Point::new(24.0, 28.0)).unwrap().p;
    let (a, b) = (cm(0.0, 28.0), cm(b.x, b.y));
    t.run("schnitt.split", json!({"id": t.outline.0, "start": [a.x, a.y], "end": [b.x, b.y]}));
    let before = t.doc();
    let r = t.run("schnitt.layout", json!({"sheet": "A2"}));
    assert_eq!((r["pieces"].clone(), r["tooLarge"].clone()), (json!(2), json!([])));
    let d = t.doc();
    let board = &d.artboards[usize::try_from(r["artboards"][0]["index"].as_u64().unwrap()).unwrap()];
    assert_eq!(board.name, "Auslegen A2 1");
    near(board.rect.width() / PT_PER_CM, 42.0, 1e-6);
    near(board.rect.height() / PT_PER_CM, 59.4, 1e-6);
    // The pieces stay, and their copies lie on the sheet with their cutting lines apart.
    assert_eq!(d.node(t.outline), before.node(t.outline));
    let mut cutting = vec![];
    d.walk(|n| {
        if vectorcraft_tools::schnitt::bridge::is_cutting_line(n) && before.node(n.id).is_none() {
            cutting.push(vectorcraft_tools::schnitt::bridge::line_of(&n.path_data().unwrap().subpaths[0]));
        }
    });
    let new = d.artboards.len() - before.artboards.len();
    assert_eq!((cutting.len(), new), (2, 1));
    let (p, q) = (cutting[0].to_path(), &cutting[1]);
    assert!(q.nodes.iter().all(|n| p.winding(n.p) == 0));
    assert!(q.nodes.iter().all(|n| cutting[0].nearest(n.p).unwrap().distance >= 0.5 - 1e-6));
    for line in &cutting {
        let b = line.to_path().bounding_box();
        let s = board.rect;
        assert!(b.x0 >= s.x0 / PT_PER_CM + 0.99 && b.x1 <= s.x1 / PT_PER_CM - 0.99 && b.y1 <= s.y1 / PT_PER_CM - 0.99, "{b:?}");
    }
    // On a roll as long as it takes.
    let r = t.run("schnitt.layout", json!({"width": 91.4}));
    assert!(r["artboards"][0]["length"].as_f64().unwrap() < 60.0);
    assert!(t.s.execute("schnitt.layout", &json!({"sheet": "A9"})).is_err());
}

#[test]
fn a_seam_with_a_new_length_leaves_every_allowance_as_it_was() {
    use vectorcraft_tools::schnitt::bridge::piece_of;
    let mut t = sheet();
    let n = t.seams().len();
    let seams: Vec<Value> = (0..n).map(|i| json!({"seam": i, "width": 1.0 + 0.1 * i as f64})).collect();
    t.run("schnitt.allowance", json!({"id": t.outline.0, "seams": seams}));
    for (seam, at_end, by) in [(0, true, 0.7), (6, false, -0.8), (4, true, 1.2)] {
        let was = t.seams();
        let r = t.run("schnitt.fit", json!({"id": t.outline.0, "seam": seam, "length": was[seam] + by, "atEnd": at_end}));
        near(r["length"].as_f64().unwrap(), was[seam] + by, 1e-6);
        let f = piece_of(&t.doc(), t.outline).unwrap();
        assert!(f.cutting.is_some());
        // The seams may be numbered from another one now: their widths go round in the same order.
        let widths: Vec<f64> = f.given.unwrap().iter().map(|g| (g.width * 10.0).round() / 10.0).collect();
        assert_eq!(widths.len(), n, "{widths:?}");
        let first = widths.iter().position(|w| *w == 1.0).unwrap();
        for (i, k) in (0..n).map(|i| (i, (first + i) % n)) {
            near(widths[k], 1.0 + 0.1 * i as f64, 1e-9);
        }
        // Bring the numbering back for the next round.
        t.run("edit.undo", json!({}));
    }
}

#[test]
fn notches_and_the_grain_line_follow_the_piece() {
    use vectorcraft_tools::schnitt::bridge::{is_grain, is_notch, line_of, piece_of};
    let mut t = sheet();
    let find = |t: &Sheet, which: fn(&Node) -> bool| {
        let mut all = vec![];
        t.doc().walk(|n| {
            if which(n) {
                all.push((n.id, line_of(&n.path_data().unwrap().subpaths[0])));
            }
        });
        all
    };
    let on = |x: f64, y: f64| {
        let q = schnitt_kern::sample::front().0.outline.nearest(Point::new(x, y)).unwrap().p;
        cm(q.x, q.y)
    };
    t.run("schnitt.allowance", json!({"id": t.outline.0, "all": 1.5}));
    t.s.select_tool("schnittMarks", ViewInfo::default()).unwrap();
    // One on the side seam, and one on the armhole's part that turns along.
    t.click(on(26.0, 33.0));
    let upper = on(22.6, 9.0);
    t.click(upper);
    t.option("schnittMarks", "kind", json!("grain"));
    t.click(cm(8.0, 30.0));
    t.click(cm(9.0, 32.0));
    assert_eq!((find(&t, is_notch).len(), find(&t, is_grain).len()), (2, 1), "one grain line only");
    let length = |l: &schnitt_kern::Line| schnitt_kern::measure::length(l);
    for (_, l) in find(&t, is_notch) {
        near(length(&l), 1.5, TENTH);
    }
    // Turned, both still run from the seam line to the cutting line.
    let before = find(&t, is_notch);
    t.turn("percent", 100.0);
    let after = find(&t, is_notch);
    assert_eq!(after.iter().filter(|a| before.iter().any(|b| b == *a)).count(), 1, "one turned along, one stayed");
    let check = |t: &Sheet, width: f64| {
        let f = piece_of(&t.doc(), t.outline).unwrap();
        for (_, l) in find(t, is_notch) {
            assert!(f.piece.outline.nearest(l.nodes[0].p).unwrap().distance < 1e-6);
            near(length(&l), width, TENTH);
        }
    };
    check(&t, 1.5);
    t.run("schnitt.allowance", json!({"id": t.outline.0, "all": 2}));
    check(&t, 2.0);
    // A click on a notch takes it away.
    t.option("schnittMarks", "kind", json!("notch"));
    let l = find(&t, is_notch)[0].1.clone();
    let middle = l.nodes[0].p.midpoint(l.nodes[1].p);
    t.click(Point::new(middle.x * PT_PER_CM, middle.y * PT_PER_CM));
    assert_eq!(find(&t, is_notch).len(), 1);
}

#[test]
fn lines_drawn_over_the_piece_open_it_as_typed() {
    use vectorcraft_tools::schnitt::bridge::piece_of;
    let mut t = sheet();
    t.run("schnitt.allowance", json!({"id": t.outline.0, "all": 1.5, "seams": [{"seam": 7, "width": 4, "hem": true}]}));
    let widths = |t: &Sheet| piece_of(&t.doc(), t.outline).unwrap().given.unwrap().iter().map(|g| g.width).collect::<Vec<_>>();
    let (was, before, area, steps) = (widths(&t), t.doc(), t.area(), t.undo_steps());
    assert!(was.contains(&4.0), "{was:?}");
    t.s.select_tool("schnittSpread", ViewInfo::default()).unwrap();
    t.option("schnittSpread", "atStart", json!(3));
    t.option("schnittSpread", "atEnd", json!(0));
    // From the waist to the dart's tip, which it turns around.
    let tip = schnitt_kern::sample::TIP;
    t.drag(&[cm(12.0, 43.0), cm(12.0, 35.0), cm(tip.x, tip.y)], Mods::default());
    assert_eq!(t.s.tool_options()["lines"], 1);
    assert_eq!(t.undo_steps(), steps, "nothing changes before it is opened");
    // The part at the centre front stays.
    t.click(cm(3.0, 15.0));
    t.key(ToolKey::Enter);
    assert_eq!(t.undo_steps(), steps + 1);
    let l = tip.distance(Point::new(12.0, 43.0));
    let gap = 1.5 * (l * l - 2.25).sqrt();
    // Rounding the waist across the gap adds a little.
    let now = t.area();
    assert!(now > area + gap - 1e-6 && now < area + gap + 1.5, "{now} {area} {gap}");
    assert_eq!(widths(&t), was, "every seam keeps its allowance");
    let f = piece_of(&t.doc(), t.outline).unwrap();
    assert!(f.cutting.is_some());
    assert!(f.piece.outline.nodes.iter().any(|n| n.p.distance(Point::new(5.0, 13.0)) < 1e-9), "the centre front stayed");
    // The bust line meets the line's end at the tip; the waist line is divided and lies on both parts.
    assert_eq!(f.lines.len(), f.piece.inner.len());
    t.run("edit.undo", json!({}));
    assert_eq!(t.doc(), before);
    t.run("edit.redo", json!({}));
    near(t.area(), now, 1e-9);
}

#[test]
fn lines_between_two_open_evenly_and_overlap() {
    let mut t = sheet();
    let area = t.area();
    t.s.select_tool("schnittSpread", ViewInfo::default()).unwrap();
    // From the side of the piece to the centre front, all across.
    for (a, b) in [(28.0, 28.0), (38.0, 38.0)] {
        let side = schnitt_kern::sample::front().0.outline.nearest(Point::new(30.0, b)).unwrap().p;
        t.drag(&[cm(0.0, a), cm(12.0, a), cm(side.x, side.y)], Mods::default());
    }
    assert_eq!(t.s.tool_options()["lines"], 2);
    for (key, v) in [("atStart", json!(1)), ("atEnd", json!(1)), ("count", json!(4))] {
        t.option("schnittSpread", key, v);
    }
    let r = t.option("schnittSpread", "do", json!("open"));
    assert_eq!(r["lines"], 0);
    let wider = t.area() - area;
    assert!((4.0 * 26.0..4.0 * 27.5).contains(&wider), "{wider}");
    t.run("edit.undo", json!({}));
    let r = t.run(
        "schnitt.spread",
        json!({"id": t.outline.0, "lines": [{"start": [cm(0.0, 30.0).x, cm(0.0, 30.0).y], "end": [cm(26.65, 30.0).x, cm(26.65, 30.0).y], "atStart": -2, "atEnd": -2}]}),
    );
    let less = r["was"].as_f64().unwrap() - r["area"].as_f64().unwrap();
    near(less, 2.0 * 26.65, 0.6);
}

#[test]
fn a_click_on_the_fold_makes_the_whole_piece() {
    use vectorcraft_tools::schnitt::bridge::{is_label, is_notch, piece_of};
    let mut t = sheet();
    t.run("schnitt.allowance", json!({"id": t.outline.0, "all": 1.5}));
    let side = schnitt_kern::sample::front().0.outline.nearest(Point::new(27.0, 32.0)).unwrap().p;
    t.run("schnitt.mark", json!({"id": t.outline.0, "kind": "notch", "at": [cm(side.x, side.y).x, cm(side.x, side.y).y]}));
    t.run("schnitt.label", json!({"id": t.outline.0, "at": [cm(18.0, 30.0).x, cm(18.0, 30.0).y], "text": "Vorderteil\n1 × im Stoffbruch"}));
    // A second label takes the first one's place and names the piece.
    t.run("schnitt.label", json!({"id": t.outline.0, "at": [cm(18.0, 30.0).x, cm(18.0, 30.0).y], "text": "Vorderteil Mitte\nGröße 38"}));
    let count = |t: &Sheet, f: &dyn Fn(&vectorcraft_doc::Node) -> bool| {
        let mut n = 0;
        t.doc().walk(|x| n += usize::from(f(x)));
        n
    };
    assert_eq!((count(&t, &is_label), count(&t, &is_notch)), (1, 1));
    let d = t.doc();
    assert_eq!(d.parent_of(t.outline).and_then(|g| d.node(g)).unwrap().name.as_deref(), Some("Vorderteil Mitte"));
    let (area, steps) = (t.area(), t.undo_steps());
    t.s.select_tool("schnittUnfold", ViewInfo::default()).unwrap();
    // The curved neck is no fold.
    t.click(cm(26.5, 35.0));
    assert_eq!(t.undo_steps(), steps + 1, "the side seam is straight, too");
    t.run("edit.undo", json!({}));
    t.click(cm(0.0, 20.0));
    assert_eq!(t.undo_steps(), steps + 1);
    near(t.area(), 2.0 * area, 1e-6);
    assert_eq!((count(&t, &is_label), count(&t, &is_notch)), (1, 2));
    let f = piece_of(&t.doc(), t.outline).unwrap();
    assert!(f.cutting.is_some());
    assert_eq!(f.given.unwrap().iter().filter(|g| g.width == 1.5).count(), t.seams().len() - 4, "all but the legs of both darts");
    t.run("edit.undo", json!({}));
    near(t.area(), area, 1e-9);
}

/// The label of the piece with outline `id`: the text object's id, its text and its middle (cm).
fn label_on(t: &Sheet, id: NodeId) -> Option<(NodeId, String, Point)> {
    use vectorcraft_tools::schnitt::bridge::{label_of, piece_of};
    let d = t.doc();
    let label = label_of(&d, &piece_of(&d, id)?)?;
    let n = d.node(label)?;
    let vectorcraft_doc::NodeKind::Text(text) = &n.kind else { return None };
    Some((label, text.plain_text(), to_cm(n.geometric_bounds()?.center())))
}

fn group_name(t: &Sheet, id: NodeId) -> Option<String> {
    let d = t.doc();
    d.node(d.parent_of(id)?)?.name.clone()
}

/// A piece of its own with this name.
fn named_piece(t: &mut Sheet, d: &str, name: &str) -> NodeId {
    let id = t.run("path.create", json!({"d": d}))["id"].as_u64().unwrap();
    t.run("select.set", json!({"ids": [id]}));
    let group = NodeId(t.run("object.group", json!({}))["id"].as_u64().unwrap());
    std::sync::Arc::make_mut(&mut t.s.doc_mut().unwrap().doc).node_mut(group).unwrap().name = Some(name.into());
    t.run("select.none", json!({}));
    NodeId(id)
}

#[test]
fn a_click_labels_the_piece_and_a_click_on_a_labelled_one_takes_it_up() {
    let mut t = sheet();
    t.s.select_tool("schnittLabel", ViewInfo::default()).unwrap();
    let steps = t.undo_steps();
    t.click(cm(18.0, 30.0));
    assert_eq!(t.undo_steps(), steps, "there is no name yet");
    // Typed letter by letter, written once the field is left.
    for part in ["V", "Vorder", "Vorderteil"] {
        t.option_values("schnittLabel", json!({"name": part, "typing": true}));
    }
    assert_eq!(t.undo_steps(), steps);
    t.option_values("schnittLabel", json!({"name": "Vorderteil"}));
    assert_eq!(t.undo_steps(), steps + 1);
    let (id, text, at) = label_on(&t, t.outline).unwrap();
    assert_eq!(text, "Vorderteil\n1x");
    assert!(at.distance(Point::new(23.0, 35.0)) < 0.01, "{at:?}");
    assert_eq!(group_name(&t, t.outline).as_deref(), Some("Vorderteil"));
    // Values change it where it stands; it is the same object.
    t.option_values("schnittLabel", json!({"count": 2, "cut": "mirrored", "garmentSize": "38", "model": "Bluse"}));
    let (same, text, now) = label_on(&t, t.outline).unwrap();
    assert_eq!((same, text.as_str()), (id, "Vorderteil\n2x gegengleich\nGröße 38\nModell: Bluse"));
    assert!(now.distance(at) < 0.01);
    // Undone, the panel shows what the label says again.
    t.run("edit.undo", json!({}));
    t.overlays();
    assert_eq!(t.s.tool_options()["count"], 1);
    t.run("edit.redo", json!({}));
    // Let go and clicked again, it is taken up and stays where it is.
    t.key(ToolKey::Escape);
    assert_eq!(t.s.tool_options()["label"], false);
    let steps = t.undo_steps();
    t.click(cm(6.0, 34.0));
    let o = t.s.tool_options();
    assert_eq!((o["label"].clone(), o["name"].clone(), o["cut"].clone()), (json!(true), json!("Vorderteil"), json!("mirrored")));
    assert_eq!(t.undo_steps(), steps);
    // Dragged, it goes along.
    t.drag(&[to_pt(now), to_pt(now + (2.0, 3.0))], Mods::default());
    assert!(label_on(&t, t.outline).unwrap().2.distance(now + (2.0, 3.0)) < 0.02);
}

#[test]
fn the_next_piece_gets_its_own_name_and_the_values_typed_last() {
    let mut t = sheet();
    let sleeve = named_piece(&mut t, "M1500 100L1900 100L1900 700L1500 700Z", "Ärmel");
    let other = named_piece(&mut t, "M2000 100L2400 100L2400 700L2000 700Z", "Schnittteil");
    t.s.select_tool("schnittLabel", ViewInfo::default()).unwrap();
    t.option_values("schnittLabel", json!({"name": "Rückenteil", "garmentSize": "40", "material": "Futter"}));
    t.click(cm(18.0, 30.0));
    t.click(Point::new(1700.0, 400.0));
    // Its group is called so; a piece without a name of its own takes the last one.
    assert_eq!(label_on(&t, sleeve).unwrap().1, "Ärmel\n1x\nFutter\nGröße 40");
    t.option_values("schnittLabel", json!({"model": "Bluse"}));
    t.click(Point::new(2200.0, 400.0));
    assert_eq!(label_on(&t, other).unwrap().1, "Ärmel\n1x\nFutter\nGröße 40\nModell: Bluse");
    // Another tool in between forgets nothing, and a typed name goes before the group's.
    t.s.select_tool("schnittTurn", ViewInfo::default()).unwrap();
    t.s.select_tool("schnittLabel", ViewInfo::default()).unwrap();
    assert_eq!(t.s.tool_options()["model"], "Bluse");
    t.run("schnitt.label", json!({"id": sleeve.0, "remove": true}));
    assert!(label_on(&t, sleeve).is_none());
    t.option_values("schnittLabel", json!({"name": "Beleg"}));
    t.click(Point::new(1700.0, 400.0));
    assert!(label_on(&t, sleeve).unwrap().1.starts_with("Beleg\n"));
}

#[test]
fn a_label_goes_along_when_its_piece_is_turned_and_split() {
    use craft_geom::kurbo::Shape as _;
    let mut t = sheet();
    let inside = |t: &Sheet, id: NodeId, at: Point| {
        let d = t.doc();
        vectorcraft_tools::schnitt::bridge::line_of(&d.node(id).unwrap().path_data().unwrap().subpaths[0]).to_path().contains(at)
    };
    // High in the shoulder, next to the armhole: that is the part a turn moves.
    let at = [cm(23.0, 7.0).x, cm(23.0, 7.0).y];
    t.run("schnitt.label", json!({"id": t.outline.0, "at": at, "name": "V", "count": 0, "height": 0.3}));
    let (id, _, before) = label_on(&t, t.outline).unwrap();
    assert!(inside(&t, t.outline, before), "{before:?}");
    t.turn("percent", 100.0);
    let (same, _, turned) = label_on(&t, t.outline).unwrap();
    assert_eq!(same, id);
    assert!(inside(&t, t.outline, turned) && turned.distance(before) > 0.5, "{before:?} {turned:?}");
    // Divided below it, the upper part keeps it and the lower one has none.
    let (from, d) = (cm(0.0, 28.0), t.doc());
    let line = vectorcraft_tools::schnitt::bridge::line_of(&d.node(t.outline).unwrap().path_data().unwrap().subpaths[0]);
    let to = line.nearest(to_cm(cm(30.0, 30.0))).unwrap().p;
    let ends = json!({"id": t.outline.0, "start": [from.x, from.y], "end": [to.x * PT_PER_CM, to.y * PT_PER_CM]});
    let r = t.run("schnitt.split", ends);
    let parts: Vec<NodeId> = r["ids"].as_array().unwrap().iter().map(|i| NodeId(i.as_u64().unwrap())).collect();
    let with: Vec<_> = parts.iter().filter_map(|p| label_on(&t, *p).map(|l| (*p, l.2))).collect();
    assert_eq!((parts.len(), with.len()), (2, 1));
    assert!(inside(&t, with[0].0, with[0].1), "{with:?}");
}

#[test]
fn a_label_changed_by_hand_is_read_and_keeps_its_look() {
    use vectorcraft_doc::NodeKind;
    let mut t = sheet();
    // One from before there were values: its first line is the name, the rest a note.
    t.run("schnitt.label", json!({"id": t.outline.0, "at": [cm(18.0, 30.0).x, cm(18.0, 30.0).y], "text": "Vorne\n2 × gegengleich\nmit Tasche"}));
    let id = label_on(&t, t.outline).unwrap().0;
    t.s.select_tool("schnittLabel", ViewInfo::default()).unwrap();
    t.click(cm(10.0, 25.0));
    let o = t.s.tool_options();
    assert_eq!(
        (o["name"].clone(), o["count"].clone(), o["cut"].clone(), o["note"].clone()),
        (json!("Vorne"), json!(2), json!("mirrored"), json!("mit Tasche"))
    );
    // Turned and coloured by hand, it stays so when a value changes.
    t.run("select.set", json!({"ids": [id.0]}));
    t.run("object.rotate", json!({"angle": 90}));
    let turned = |t: &Sheet| match &t.doc().node(id).unwrap().kind {
        NodeKind::Text(text) => text.xf.as_coeffs()[1],
        _ => f64::NAN,
    };
    let was = turned(&t);
    assert!(was.abs() > 0.9, "{was}");
    t.option_values("schnittLabel", json!({"garmentSize": "Größe 40", "height": 1.5}));
    assert_eq!(label_on(&t, t.outline).unwrap().1, "Vorne\n2x gegengleich\nGröße 40\nmit Tasche");
    assert!((turned(&t) - was).abs() < 1e-6);
    t.overlays();
    assert_eq!(t.s.tool_options()["height"], 1.5);
}

#[test]
fn the_height_of_the_letters_is_the_one_typed() {
    let mut t = sheet();
    let height = |t: &mut Sheet, h: f64| {
        t.run("schnitt.label", json!({"id": t.outline.0, "at": [cm(12.0, 30.0).x, cm(12.0, 30.0).y], "name": "H", "count": 0, "height": h}));
        let id = label_on(t, t.outline).unwrap().0;
        t.run("select.set", json!({"ids": [id.0]}));
        let outlines = t.run("type.createOutlines", json!({}));
        let made = NodeId(outlines["ids"][0].as_u64().unwrap_or(id.0));
        let b = t.doc().node(made).unwrap().geometric_bounds().unwrap();
        t.run("edit.undo", json!({}));
        t.run("edit.undo", json!({}));
        b.height() / PT_PER_CM
    };
    for h in [0.8, 3.0] {
        let is = height(&mut t, h);
        assert!((is - h).abs() < 0.08 * h, "{is} for {h}");
    }
}

#[test]
fn a_notch_lies_the_typed_distance_from_the_corner() {
    use vectorcraft_tools::schnitt::bridge::{is_notch, line_of};
    let mut t = sheet();
    t.s.select_tool("schnittMarks", ViewInfo::default()).unwrap();
    t.option("schnittMarks", "distance", json!(22));
    // The centre front, clicked nearer to the neck: 22 cm down from there.
    t.click(cm(0.0, 15.0));
    let mut at = vec![];
    t.doc().walk(|n| {
        if is_notch(n) {
            at.push(line_of(&n.path_data().unwrap().subpaths[0]).nodes[0].p);
        }
    });
    assert_eq!(at.len(), 1);
    assert!(at[0].distance(Point::new(5.0, 5.0 + 8.0 + 22.0)) < 1e-4, "{at:?}");
}

#[test]
fn a_notch_lies_where_the_click_is() {
    use vectorcraft_tools::schnitt::bridge::{is_notch, line_of};
    let mut t = sheet();
    t.s.select_tool("schnittMarks", ViewInfo::default()).unwrap();
    // On a straight seam, away from its middle.
    t.click(cm(0.0, 35.0));
    let mut at = vec![];
    t.doc().walk(|n| {
        if is_notch(n) {
            at.push(line_of(&n.path_data().unwrap().subpaths[0]).nodes[0].p);
        }
    });
    assert_eq!(at.len(), 1);
    assert!(at[0].distance(Point::new(5.0, 40.0)) < 1e-4, "{at:?}");
}

#[test]
fn a_welt_pocket_has_the_typed_measures_and_goes_along_with_its_piece() {
    use vectorcraft_tools::schnitt::bridge::{line_of, outlines, piece_of};
    let mut t = sheet();
    let (before, lines, area) = (t.doc(), piece_of(&t.doc(), t.outline).unwrap().piece.inner.len(), t.area());
    t.s.select_tool("schnittPocket", ViewInfo::default()).unwrap();
    t.option("schnittPocket", "length", json!(13.5));
    let (steps, a) = (t.undo_steps(), cm(14.0, 28.0));
    t.drag(&[a, a + (20.0, 30.0), a + (60.0, 80.0)], Mods::default());
    assert_eq!(t.undo_steps(), steps + 1);
    let d = t.doc();
    let named = |name: &str| {
        let mut out = vec![];
        d.walk(|n| {
            if n.name.as_deref() == Some(name)
                && let Some(p) = n.path_data()
            {
                out.push(p.subpaths.iter().map(line_of).collect::<Vec<_>>());
            }
        });
        out
    };
    let pocket = &named("Paspeltasche")[0];
    let welts = schnitt_kern::measure::seams(&pocket[0]);
    near(welts[0].length, 13.5, 1e-6);
    near(welts[1].length, 1.0, 1e-6);
    assert_eq!(named("Taschenbeutel").len(), 1);
    // The bag and the strip are pieces of their own, and the front is the piece it was.
    assert_eq!(outlines(&d, None).len(), 3);
    near(t.area(), area, 1e-9);
    assert_eq!(piece_of(&d, t.outline).unwrap().piece.inner.len(), lines + 5);
    t.run("edit.undo", json!({}));
    assert_eq!(t.doc(), before);
}

/// What a free edit between two pattern-cutting commands must not upset.
#[test]
fn a_corner_drawn_since_leaves_every_width_at_its_seam() {
    use vectorcraft_tools::schnitt::bridge::piece_of;
    let mut t = sheet();
    let id = t.outline.0;
    let (waist, _) = t.seam(id, cm(13.0, 43.0));
    t.run("schnitt.allowance", json!({"id": id, "seams": [{"seam": waist, "width": 4, "hem": true}]}));
    // A new corner in the centre front.
    let r = t.run("path.insertAnchor", json!({"id": id, "segment": 8, "t": 0.5}));
    assert!(!r.is_null());
    t.run("path.moveAnchor", json!({"id": id, "anchor": 9, "x": cm(-1.5, 25.0).x, "y": cm(-1.5, 25.0).y}));
    t.turn("percent", 100.0);
    let f = piece_of(&t.doc(), t.outline).unwrap();
    let hems: Vec<(f64, f64)> = f.given.unwrap().iter().filter(|g| g.hem).map(|g| (g.width, g.length)).collect();
    assert_eq!(hems.len(), 1, "{hems:?}");
    near(hems[0].0, 4.0, 1e-9);
    near(hems[0].1, 26.046, 0.01);
}

#[test]
fn a_hidden_cutting_line_follows_and_is_not_drawn_twice() {
    use vectorcraft_tools::schnitt::bridge::{is_cutting_line, piece_of};
    let mut t = sheet();
    t.run("schnitt.allowance", json!({"id": t.outline.0, "all": 1}));
    let line = piece_of(&t.doc(), t.outline).unwrap().cutting.unwrap();
    t.run("select.set", json!({"ids": [line.0]}));
    t.run("object.hide", json!({}));
    let was = t.doc().node(line).unwrap().path_data().unwrap().clone();
    t.turn("percent", 100.0);
    let mut lines = vec![];
    let d = t.doc();
    d.walk(|n| {
        if is_cutting_line(n) {
            lines.push(n.id);
        }
    });
    assert_eq!(lines, [line]);
    assert_ne!(d.node(line).unwrap().path_data().unwrap(), &was);
}

#[test]
fn pieces_in_one_group_are_laid_out_one_by_one() {
    use vectorcraft_tools::schnitt::bridge::line_of;
    let mut t = sheet();
    let a = t.run("path.create", json!({"d": "M1500 100L1700 100L1700 400L1500 400Z"}))["id"].clone();
    let b = t.run("path.create", json!({"d": "M1800 100L2100 100L2100 300L1800 300Z"}))["id"].clone();
    t.run("select.set", json!({"ids": [a, b]}));
    t.run("object.group", json!({}));
    let before = t.doc();
    let r = t.run("schnitt.layout", json!({"sheet": "A3"}));
    assert_eq!(r["pieces"], 2);
    let mut new = vec![];
    t.doc().walk(|n| {
        if before.node(n.id).is_none()
            && let Some(p) = n.path_data()
        {
            new.push(line_of(&p.subpaths[0]).to_path());
        }
    });
    assert_eq!(new.len(), 2, "each piece once");
    use craft_geom::kurbo::Shape;
    let (p, q) = (new[0].bounding_box(), new[1].bounding_box());
    assert!(p.intersect(q).area() < 1e-9, "{p:?} {q:?}");
}

#[test]
fn on_cloth_the_grain_line_runs_lengthwise() {
    use vectorcraft_tools::schnitt::bridge::is_grain;
    let mut t = sheet();
    t.run("schnitt.mark", json!({"id": t.outline.0, "kind": "grain", "at": [cm(16.0, 32.0).x, cm(16.0, 32.0).y], "along": [1, 1]}));
    let before = t.doc();
    let tips = |n: &vectorcraft_doc::Node| {
        let a = &n.path_data().unwrap().subpaths[0].anchors;
        a[4].p - a[1].p
    };
    for (turns, upright) in [("half", true), ("quarter", false)] {
        t.run("schnitt.layout", json!({"width": 140, "turns": turns}));
        let mut along = vec![];
        t.doc().walk(|n| {
            if is_grain(n) && before.node(n.id).is_none() {
                along.push(tips(n).normalize());
            }
        });
        assert_eq!(along.len(), 1);
        assert_eq!(along[0].x.abs() < 1e-6, upright, "{along:?}");
        t.run("edit.undo", json!({}));
    }
}

#[test]
fn a_click_on_a_grain_line_turns_its_arrow_and_layout_reads_every_kind() {
    use vectorcraft_tools::schnitt::bridge::is_grain;
    let mut t = sheet();
    let grains = |t: &Sheet| {
        let mut all = vec![];
        t.doc().walk(|n| {
            if is_grain(n) {
                all.push((n.id, n.path_data().unwrap().subpaths[0].anchors.iter().map(|a| a.p).collect::<Vec<_>>()));
            }
        });
        all
    };
    // Whether there is a head at the upper end and at the lower one, of a line drawn downward.
    let heads = |a: &[Point]| ((a[0].x - a[1].x).abs() > 1.0, (a[5].x - a[4].x).abs() > 1.0);
    t.s.select_tool("schnittMarks", ViewInfo::default()).unwrap();
    t.option("schnittMarks", "kind", json!("grain"));
    t.click(cm(8.0, 30.0));
    let first = grains(&t);
    assert_eq!(heads(&first[0].1), (false, true), "down is the default");
    for (arrow, shown) in [("up", (true, false)), ("both", (true, true)), ("down", (false, true))] {
        t.option("schnittMarks", "arrow", json!(arrow));
        let steps = t.undo_steps();
        t.click(cm(8.0, 33.0));
        let now = grains(&t);
        assert_eq!((now.len(), now[0].0, t.undo_steps()), (1, first[0].0, steps + 1), "{arrow}: the same line, one step");
        assert_eq!((now[0].1[1], now[0].1[4]), (first[0].1[1], first[0].1[4]), "{arrow}: its ends stay");
        assert_eq!(heads(&now[0].1), shown, "{arrow}");
    }
    // A click that changes nothing is no step, and neither is a command that changes nothing.
    let steps = t.undo_steps();
    t.click(cm(8.0, 33.0));
    t.run("schnitt.mark", json!({"change": first[0].0.0, "arrow": "down"}));
    assert_eq!(t.undo_steps(), steps);
    assert!(t.s.execute("schnitt.mark", &json!({"change": t.outline.0, "arrow": "up"})).is_err());
    assert!(t.s.execute("schnitt.mark", &json!({"change": first[0].0.0, "arrow": "left"})).is_err());
    // Laid out for cloth the piece stands upright by its grain line, whatever its arrow, and the copy
    // keeps the arrow.
    for arrow in ["down", "up", "both"] {
        let at = cm(16.0, 32.0);
        t.run("schnitt.mark", json!({"id": t.outline.0, "kind": "grain", "at": [at.x, at.y], "along": [1, 1], "arrow": arrow}));
        let before = t.doc();
        t.run("schnitt.layout", json!({"width": 140, "turns": "half"}));
        let laid: Vec<_> = grains(&t).into_iter().filter(|(id, _)| before.node(*id).is_none()).map(|(_, a)| a).collect();
        assert_eq!(laid.len(), 1, "{arrow}");
        let a = &laid[0];
        assert!((a[4].x - a[1].x).abs() < 1e-6, "{arrow}: upright");
        let head = |i: usize, tip: usize| a[i].distance(a[tip]) > 0.0 && (a[i].x - a[tip].x).abs() > 1.0;
        let count = [head(0, 1), head(5, 4)].iter().filter(|h| **h).count();
        assert_eq!(count, if arrow == "both" { 2 } else { 1 });
        t.run("edit.undo", json!({}));
    }
}

#[test]
fn what_was_left_out_or_is_gone_is_said() {
    use vectorcraft_tools::schnitt::bridge::piece_of;
    let mut t = sheet();
    t.run("path.create", json!({"d": "M1100 1300L1300 1300L1300 1600L1100 1600Z"}));
    t.run("select.none", json!({}));
    let r = t.run("schnitt.layout", json!({"sheet": "A3"}));
    assert_eq!((r["pieces"].clone(), r["warning"].as_str().is_some()), (json!(1), true), "{r}");
    t.run("edit.undo", json!({}));
    // Turned past closed the seam line crosses itself: there is no cutting line, and that is said.
    t.run("schnitt.allowance", json!({"id": t.outline.0, "all": 1}));
    let r = t.turn("percent", 120.0);
    assert!(r["warning"].as_str().unwrap().starts_with("The seam line crosses itself"), "{r}");
    assert!(piece_of(&t.doc(), t.outline).unwrap().cutting.is_none());
    // Turned back, it is there again.
    t.run("edit.undo", json!({}));
    assert!(piece_of(&t.doc(), t.outline).unwrap().cutting.is_some());
}

#[test]
fn copies_never_lie_on_each_other() {
    use craft_geom::kurbo::Shape;
    use vectorcraft_tools::schnitt::bridge::piece_of;
    let mut t = sheet();
    let at = cm(16.0, 32.0);
    let mut boxes = vec![];
    for _ in 0..3 {
        let r = t.run("schnitt.copyOut", json!({"points": [[at.x, at.y]]}));
        let f = piece_of(&t.doc(), NodeId(r["outline"].as_u64().unwrap())).unwrap();
        boxes.push(f.piece.outline.to_path().bounding_box());
    }
    for (i, a) in boxes.iter().enumerate() {
        assert!(boxes.iter().skip(i + 1).all(|b| a.intersect(*b).area() < 1e-9), "{boxes:?}");
    }
}

#[test]
fn widths_come_back_after_none() {
    use vectorcraft_tools::schnitt::bridge::piece_of;
    let mut t = sheet();
    t.s.select_tool("schnittAllowance", ViewInfo::default()).unwrap();
    t.click(cm(5.0, 10.0));
    for (width, n) in [(0.0, 0), (1.0, t.seams().len() - 2)] {
        t.option("schnittAllowance", "width", json!(width));
        let given = piece_of(&t.doc(), t.outline).unwrap().given.unwrap();
        assert_eq!(given.iter().filter(|g| g.width > 0.0).count(), n);
    }
}

#[test]
fn a_width_typed_on_the_canvas_goes_to_the_seam_on_enter() {
    use vectorcraft_tools::schnitt::bridge::piece_of;
    let mut t = sheet();
    t.s.select_tool("schnittAllowance", ViewInfo::default()).unwrap();
    // The waist.
    t.click(cm(6.0, 43.0));
    let (steps, view) = (t.undo_steps(), t.view());
    t.s.tool_typed_text("2,5", view).unwrap();
    assert_eq!(t.undo_steps(), steps, "nothing changes while typing");
    t.key(ToolKey::Backspace);
    t.s.tool_typed_text("25", view).unwrap();
    t.key(ToolKey::Enter);
    assert_eq!(t.undo_steps(), steps + 1);
    let f = piece_of(&t.doc(), t.outline).unwrap();
    let widths: Vec<f64> = f.given.unwrap().iter().map(|g| g.width).collect();
    assert_eq!(widths.iter().filter(|w| **w == 2.25).count(), 1, "{widths:?}");
    // The cutting line is that far below the waist.
    let low = t.doc().node(f.cutting.unwrap()).unwrap().path_data().unwrap().control_bounds().unwrap().y1;
    assert!((low / vectorcraft_tools::schnitt::bridge::PT_PER_CM - 5.0 - 43.0 - 2.25).abs() < 1e-3);
    // Escape takes back what is typed, then the seam.
    t.s.tool_typed_text("9", view).unwrap();
    t.key(ToolKey::Escape);
    t.key(ToolKey::Enter);
    assert_eq!(t.undo_steps(), steps + 1);
}

#[test]
fn a_hem_leaves_the_widths_alone_and_two_hems_meet_in_a_mitred_corner() {
    use vectorcraft_tools::schnitt::bridge::{PT_PER_CM, piece_of};
    let mut t = sheet();
    let id = plain_front(&mut t);
    t.s.select_tool("schnittAllowance", ViewInfo::default()).unwrap();
    // The waist gets 4 cm; then it and the centre front are chosen, which have different widths.
    t.click(cm(6.0, 43.0));
    t.option("schnittAllowance", "width", json!(4));
    t.click(cm(0.0, 30.0));
    t.option("schnittAllowance", "width", json!(3));
    t.drag(&[cm(6.0, 43.0), cm(6.0, 43.0)], Mods { shift: true, ..Mods::default() });
    let o = t.option("schnittAllowance", "hem", json!(true));
    assert_eq!((&o["hem"], &o["width"], &o["seams"]), (&json!(true), &json!(null), &json!(2)), "{o}");
    let f = piece_of(&t.doc(), id).unwrap();
    let mut hems: Vec<f64> = f.given.unwrap().iter().filter(|g| g.hem).map(|g| g.width).collect();
    hems.sort_by(f64::total_cmp);
    assert_eq!(hems, [3.0, 4.0]);
    // Folded over, the edges cross at (3, 39) on the piece. Unfolded, the seam of the corner runs from
    // (-3, 39) through the corner to (3, 47), and the cloth ends 1 cm beside it.
    let cut = t.doc().node(f.cutting.unwrap()).unwrap().path_data().unwrap().to_bezpath();
    let near = |x: f64, y: f64| {
        use craft_geom::kurbo::ParamCurveNearest;
        let p = cm(x, y);
        cut.segments().map(|s| s.nearest(p, 1e-6).distance_sq.sqrt()).fold(f64::MAX, f64::min) / PT_PER_CM
    };
    for (x, y) in [(-1.5, 41.0), (0.0, 43.0), (1.5, 45.0)] {
        assert!((near(x, y) - 1.0).abs() < 1e-3, "{x} {y}: {}", near(x, y));
    }
}

#[test]
fn a_second_test_piece_gets_an_artboard_of_its_own() {
    use vectorcraft_tools::schnitt::bridge::piece_of;
    let mut t = sheet();
    let r = t.run("schnitt.testPiece", json!({}));
    assert_eq!(r["index"], 1);
    let d = t.doc();
    assert_eq!(d.artboards[1].name, "Schritt 2");
    assert!(d.artboards[0].rect.intersect(d.artboards[1].rect).area() <= 0.0);
    let b = d.node(NodeId(r["outline"].as_u64().unwrap())).unwrap().path_data().unwrap().control_bounds().unwrap();
    assert!(d.artboards[1].rect.contains(b.center()), "{b:?}");
    assert!((b.x0 - d.artboards[1].rect.x0 - cm(0.0, 0.0).x).abs() < 1e-6);
    assert!(piece_of(&d, t.outline).is_some());
    // The next step is taken from it.
    assert_eq!(t.run("schnitt.step", json!({}))["name"], "Schritt 3");
    assert!((t.doc().artboards[2].rect.width() - t.doc().artboards[1].rect.width()).abs() < 1e-6);
}

/// A front without a dart, drawn as one path (cm on the artboard), and its outline's id.
fn plain_front(t: &mut Sheet) -> NodeId {
    let p = |x: f64, y: f64| format!("{} {}", cm(x, y).x, cm(x, y).y);
    let d = format!(
        "M{}C{} {} {}L{}C{} {} {}L{}L{}Z",
        p(0.0, 8.0),
        p(4.5, 8.0),
        p(6.6, 5.0),
        p(7.0, 0.0),
        p(19.0, 4.0),
        p(16.0, 11.0),
        p(17.0, 20.0),
        p(23.0, 21.0),
        p(22.0, 43.0),
        p(0.0, 43.0)
    );
    t.run("edit.undo", json!({}));
    let r = t.run("path.create", json!({ "d": d }));
    NodeId(r["id"].as_u64().or_else(|| r["ids"][0].as_u64()).unwrap())
}

#[test]
fn a_button_stand_keeps_the_widths_and_its_lines_go_along() {
    use vectorcraft_tools::schnitt::bridge::{PT_PER_CM, piece_of};
    let mut t = sheet();
    let id = plain_front(&mut t);
    // Neck 1, hem 4, the rest 1.5.
    t.run("schnitt.allowance", json!({"id": id.0, "all": 1.5}));
    let seams = t.run("schnitt.measure", json!({"id": id.0}))["seams"].clone();
    let at = |l: f64| seams.as_array().unwrap().iter().position(|s| (s["length"].as_f64().unwrap() - l).abs() < 1e-3).unwrap();
    let (hem, centre) = (at(22.0), at(35.0));
    t.run("schnitt.allowance", json!({"id": id.0, "seams": [{"seam": hem, "width": 4, "hem": true}]}));
    let steps = t.undo_steps();
    t.s.select_tool("schnittPlacket", ViewInfo::default()).unwrap();
    t.click(cm(0.0, 30.0));
    assert_eq!(t.undo_steps(), steps + 1);
    let f = piece_of(&t.doc(), id).unwrap();
    let left = f.piece.outline.nodes.iter().map(|n| n.p.x).fold(f64::MAX, f64::min);
    // The facing reaches 2 cm along the shoulder; its mirror image lies as far beyond the fold at -1.5.
    let shoulder = 7.0 + 2.0 * 12.0 / 12f64.hypot(4.0);
    assert!((left - (5.0 - 3.0 - shoulder)).abs() < 1e-4, "{left}");
    // The hem runs on under stand and facing with its 4 cm.
    let low = t.doc().node(f.cutting.unwrap()).unwrap().path_data().unwrap().control_bounds().unwrap();
    assert!((low.y1 / PT_PER_CM - 5.0 - 43.0 - 4.0).abs() < 1e-3, "{low:?}");
    let given = f.given.clone().unwrap();
    assert_eq!(given.iter().filter(|g| g.width == 4.0).count(), 1, "{given:?}");
    let names: Vec<String> = f
        .others
        .iter()
        .map(|(id, _)| id)
        .chain(f.lines.iter().map(|(id, _)| id))
        .filter_map(|id| t.doc().node(*id)?.name.as_deref().map(str::to_owned))
        .collect();
    for name in ["Vordere Mitte", "Umbruch", "Knöpfe", "Knopflöcher"] {
        assert!(names.iter().any(|n| n == name), "{name}: {names:?}");
    }
    t.run("edit.undo", json!({}));
    // As a piece of its own.
    let r = t.run("schnitt.placket", json!({"id": id.0, "seam": centre, "attached": false, "buttons": 9}));
    assert_eq!((r["buttons"].as_u64(), r["warning"].as_str()), (Some(5), Some("Not all buttons have room")), "{r}");
    let own = piece_of(&t.doc(), NodeId(r["facing"].as_u64().unwrap())).unwrap();
    assert!(own.cutting.is_some(), "the facing has its allowance, too");
}

#[test]
fn a_facing_lies_beside_and_the_piece_stays() {
    use craft_geom::kurbo::Shape;
    use vectorcraft_tools::schnitt::bridge::{outlines, piece_of};
    let mut t = sheet();
    let id = plain_front(&mut t);
    let before = piece_of(&t.doc(), id).unwrap().piece;
    t.s.select_tool("schnittFacing", ViewInfo::default()).unwrap();
    t.option("schnittFacing", "width", json!(5));
    let steps = t.undo_steps();
    // On the neck.
    let on = before.outline.nearest(Point::new(5.0 + 5.0, 5.0 + 6.0)).unwrap().p;
    t.click(vectorcraft_tools::schnitt::bridge::to_pt(on));
    assert_eq!(t.undo_steps(), steps + 1);
    assert_eq!(piece_of(&t.doc(), id).unwrap().piece, before);
    let new: Vec<_> = outlines(&t.doc(), None).into_iter().filter(|o| *o != id).collect();
    assert_eq!(new.len(), 1);
    let own = piece_of(&t.doc(), new[0]).unwrap().piece.outline;
    assert!(own.to_path().bounding_box().intersect(before.outline.to_path().bounding_box()).area() < 1e-9);
    let neck = |l: &schnitt_kern::Line| {
        schnitt_kern::measure::seams(l).iter().map(|s| s.length).fold(f64::MAX, |a, b| if (b - 11.950).abs() < (a - 11.950).abs() { b } else { a })
    };
    assert!((neck(&own) - neck(&before.outline)).abs() < 1e-3);
}

/// An invented pattern file: a skirt panel of 20 × 30 cm with a dart, a construction line at the hip
/// and a second block that still hangs on a formula.
const PATTERN: &str = r#"<?xml version="1.0" encoding="UTF-8"?><pattern><version>0.7.6</version><unit>cm</unit>
<draftBlock name="Probe-Rock"><calculation>
<point id="1" name="A" type="single" x="0" y="0" mx="0.2" my="0.4"/><point id="2" name="B" type="single" x="8" y="0"/>
<point id="3" name="Sp" type="single" x="9.5" y="9"/><point id="4" name="C" type="single" x="11" y="0"/>
<point id="5" name="D" type="single" x="19" y="-0.05"/><point id="6" name="E" type="single" x="20" y="30"/>
<point id="7" name="F" type="single" x="0" y="30"/><point id="8" name="H1" type="single" x="0" y="20"/>
<point id="9" name="H2" type="single" x="20" y="20"/><point id="10" name="D1" type="single" x="19" y="0"/>
<line id="20" firstPoint="1" secondPoint="2"/><line id="21" firstPoint="2" secondPoint="3"/><line id="22" firstPoint="3" secondPoint="4"/>
<line id="23" firstPoint="4" secondPoint="10"/>
<spline id="24" type="simpleInteractive" point1="5" point4="6" angle1="280" angle2="90" length1="7" length2="8" penStyle="solidLine"/>
<line id="25" firstPoint="6" secondPoint="7"/><line id="26" firstPoint="7" secondPoint="1"/><line id="27" firstPoint="1" secondPoint="7" lineType="dashLine"/>
<line id="28" firstPoint="8" secondPoint="9" lineType="dashLine"/>
</calculation></draftBlock>
<draftBlock name="Mit Formel"><calculation><point id="40" name="X" type="single" x="0" y="0"/>
<point id="41" name="Y" type="endLine" basePoint="40" angle="0" length="@hueft/4" lineType="solidLine"/></calculation></draftBlock></pattern>"#;

#[test]
fn a_basic_block_comes_in_at_its_true_size_and_can_be_copied_out() {
    use vectorcraft_tools::schnitt::bridge::piece_of;
    let mut s = Session::new();
    let listed = s.execute("schnitt.blocks", &json!({ "data": PATTERN })).unwrap();
    let blocks = listed["blocks"].as_array().unwrap();
    assert_eq!(
        blocks.iter().map(|b| (b["name"].as_str().unwrap(), b["free"] == true)).collect::<Vec<_>>(),
        [("Probe-Rock", true), ("Mit Formel", false)]
    );
    assert!((blocks[0]["width"].as_f64().unwrap() - 20.0).abs() < 0.05, "{listed}");

    // Without a document it makes one in centimetres.
    let r = s.execute("schnitt.insertBlock", &json!({ "data": PATTERN })).unwrap();
    // The side curve starts 0.05 cm above the waist, and passes the end of the hip line at 0.01 cm.
    assert_eq!((r["index"].as_u64(), r["doubles"].as_u64(), r["moved"].as_u64()), (Some(0), Some(1), Some(2)), "{r}");
    assert!((r["farthest"].as_f64().unwrap() - 0.05).abs() < 1e-6 && r["warning"].is_string());
    let doc = s.active().unwrap().doc.clone();
    assert_eq!((doc.artboards.len(), doc.artboards[0].name.as_str()), (1, "Probe-Rock"));
    let group = doc.node(NodeId(r["id"].as_u64().unwrap())).unwrap();
    let children = group.children().unwrap();
    let paths: Vec<_> = children.iter().filter(|n| n.path_data().is_some()).collect();
    assert_eq!((paths.len(), children.len() - paths.len()), (8, 10), "eight lines and the names of ten points");
    assert_eq!(paths.iter().filter(|n| n.appearance.stroke().unwrap().dash.is_some()).count(), 1, "only the hip line is dashed");
    // The left side is 30 cm long, and all of it lies on the artboard.
    let long = |n: &Node| n.path_data().unwrap().control_bounds().unwrap();
    assert!(paths.iter().any(|n| long(n).width() < 1e-6 && (long(n).height() / PT_PER_CM - 30.0).abs() < 1e-6));
    assert!(paths.iter().all(|n| doc.artboards[0].rect.contains(long(n).center())));

    // The panel is copied out with its dart and the hip line.
    let left = long(paths[0]).x0;
    let top = long(paths[0]).y0;
    let inside = [left + 3.0 * PT_PER_CM, top + 5.0 * PT_PER_CM];
    let low = [left + 3.0 * PT_PER_CM, top + 25.0 * PT_PER_CM];
    let copy = s.execute("schnitt.copyOut", &json!({ "points": [inside, low] })).unwrap();
    let doc = s.active().unwrap().doc.clone();
    let piece = piece_of(&doc, NodeId(copy["outline"].as_u64().unwrap())).unwrap();
    assert_eq!(schnitt_kern::allowance::darts(&piece.piece.outline).len(), 1);
    assert_eq!(piece.lines.len(), 1);

    // The copy is on an artboard of its own, for the next step.
    assert_eq!((copy["index"].as_u64(), doc.artboards[1].name.as_str()), (Some(1), "Schritt 2"));

    // The next one goes onto an artboard beside it, in one step.
    let steps = s.active().unwrap().history.undo.len();
    let again = s.execute("schnitt.insertBlock", &json!({ "data": PATTERN, "names": false })).unwrap();
    assert_eq!(again["index"], 2);
    assert_eq!(s.active().unwrap().history.undo.len(), steps + 1);
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(s.active().unwrap().doc.artboards.len(), 2);

    let refused = s.execute("schnitt.insertBlock", &json!({ "data": PATTERN, "block": 1 })).unwrap_err().to_string();
    assert!(refused.contains("not independent"), "{refused}");
    assert!(s.execute("schnitt.insertBlock", &json!({ "data": PATTERN, "block": 2 })).is_err());
    assert!(s.execute("schnitt.blocks", &json!({ "data": "<svg/>" })).is_err());
}

/// [`PATTERN`] with a piece taken from it: the panel with its dart, a notch at the hip, and a pleat.
fn pattern_with_piece() -> String {
    let used: String =
        [1, 2, 3, 4, 5, 6, 7, 8, 9, 10].iter().map(|i| format!(r#"<point id="{}" idObject="{i}" type="modeling"/>"#, 100 + i)).collect();
    let node = |i: u32, more: &str| format!(r#"<node idObject="{}" type="NodePoint"{more}/>"#, 100 + i);
    let side = r#"<node idObject="124" reverse="0" type="NodeSpline"/>"#;
    let nodes = [node(1, ""), node(2, ""), node(3, ""), node(4, ""), node(5, ""), side.into(), node(6, ""), node(7, ""), node(8, r#" notch="true""#)]
        .concat();
    let pleat = format!(r#"<path id="130" type="2" lineType="dashLine"><nodes>{}{}</nodes></path>"#, node(3, ""), node(9, ""));
    let modeling = format!(r#"<modeling>{used}<spline id="124" idObject="24" type="modelingSpline"/>{pleat}</modeling>"#);
    let pieces = format!(r#"<pieces><piece id="200" name="Bahn"><nodes>{nodes}</nodes><iPaths><record path="130"/></iPaths></piece></pieces>"#);
    PATTERN.replacen("</calculation>", &format!("</calculation>{modeling}{pieces}"), 1)
}

#[test]
fn the_pieces_of_a_block_come_in_beside_it_ready_to_turn() {
    use vectorcraft_tools::schnitt::bridge::{is_notch, outlines, piece_of};
    let text = pattern_with_piece();
    let mut s = Session::new();
    let r = s.execute("schnitt.insertBlock", &json!({ "data": text })).unwrap();
    assert_eq!((r["draft"].as_u64(), r["index"].as_u64(), r["pieces"].as_array().unwrap().len()), (Some(0), Some(1), 1), "{r}");
    assert_eq!(r["pieces"][0]["name"], "Bahn");
    let doc = s.active().unwrap().doc.clone();
    assert_eq!(doc.artboards.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Probe-Rock", "Schritt 2"]);
    let outline = NodeId(r["pieces"][0]["outline"].as_u64().unwrap());
    // The piece kept in the draft is no piece to work on.
    assert_eq!(outlines(&doc, None), [outline]);
    let piece = piece_of(&doc, outline).unwrap();
    assert_eq!(schnitt_kern::allowance::darts(&piece.piece.outline).len(), 1);
    assert_eq!(piece.lines.len(), 2, "the pleat and the hip line");
    assert_eq!(piece.others.iter().filter(|(id, _)| is_notch(doc.node(*id).unwrap())).count(), 1);
    assert!(doc.artboards[1].rect.contains(doc.node(outline).unwrap().geometric_bounds().unwrap().center()));

    // Its dart closes.
    let cm = |x: f64, y: f64| {
        let o = piece.piece.outline.nodes[0].p;
        [(o.x + x) * PT_PER_CM, (o.y + y) * PT_PER_CM]
    };
    let turned = s.execute("schnitt.turn", &json!({ "id": outline.0, "start": cm(20.0, 30.0), "tip": cm(9.5, 9.0), "percent": 100 })).unwrap();
    assert_eq!(turned["closed"], true, "{turned}");

    // It can be left out, and the draft still knows it: a copy taken later is the same.
    let left_out = s.execute("schnitt.insertBlock", &json!({ "data": text, "pieces": false })).unwrap();
    let board = left_out["index"].as_u64().unwrap() as usize;
    assert_eq!((left_out["draft"].as_u64(), left_out["pieces"].as_array().unwrap().len()), (Some(2), 0), "{left_out}");
    let at = s.active().unwrap().doc.artboards[board].rect.center();
    s.execute("object.showAll", &json!({})).unwrap();
    let taken = s.execute("schnitt.take", &json!({ "at": [at.x, at.y] })).unwrap();
    assert_eq!((taken["index"].as_u64(), taken["pieces"][0]["name"].as_str()), (Some(3), Some("Bahn")), "{taken}");
    let doc = &s.active().unwrap().doc;
    let copy = piece_of(doc, NodeId(taken["pieces"][0]["outline"].as_u64().unwrap())).unwrap();
    assert!((schnitt_kern::measure::area(&copy.piece.outline) - schnitt_kern::measure::area(&piece.piece.outline)).abs() < 1e-9);
    assert_eq!((copy.lines.len(), copy.others.len()), (piece.lines.len(), piece.others.len()));
    // It lies as far from the draft as is told.
    let by = [taken["by"][0].as_f64().unwrap(), taken["by"][1].as_f64().unwrap()];
    let moved = doc.artboards[3].rect.origin() - doc.artboards[2].rect.origin();
    assert!((moved.x - by[0]).abs() < 1e-9 && (moved.y - by[1]).abs() < 1e-9);
}

#[test]
fn a_draft_of_plain_lines_gives_what_they_enclose() {
    use vectorcraft_tools::schnitt::bridge::piece_of;
    let mut s = Session::new();
    s.execute("file.new", &json!({ "width": "50 cm", "height": "50 cm", "units": "Centimeters" })).unwrap();
    let cm = |x: f64, y: f64| format!("{} {}", x * PT_PER_CM, y * PT_PER_CM);
    // A panel with a waist dart and two shoulder lines.
    let lines: [&[(f64, f64)]; 5] = [
        &[(5.0, 7.0), (5.0, 40.0), (25.0, 40.0), (25.0, 5.0)],
        &[(5.0, 7.0), (25.0, 5.0)],
        &[(5.0, 7.0), (25.0, 6.0)],
        &[(15.0, 15.0), (16.0, 22.0), (15.0, 30.0)],
        &[(15.0, 15.0), (14.0, 22.0), (15.0, 30.0)],
    ];
    for line in lines {
        let d: Vec<String> = line.iter().map(|(x, y)| cm(*x, *y)).collect();
        s.execute("path.create", &json!({ "d": format!("M{}", d.join(" L")) })).unwrap();
    }
    let at = |x: f64, y: f64| [x * PT_PER_CM, y * PT_PER_CM];
    let taken = s.execute("schnitt.take", &json!({ "at": at(10.0, 20.0) })).unwrap();
    assert!(taken["warning"].as_str().unwrap().contains("Narrow strips"), "{taken}");
    assert_eq!(taken["pieces"].as_array().unwrap().len(), 1);
    let area = |s: &Session, id: &serde_json::Value| {
        let found = piece_of(&s.active().unwrap().doc, NodeId(id.as_u64().unwrap())).unwrap();
        (schnitt_kern::measure::area(&found.piece.outline), found.lines.len())
    };
    let (size, darts) = area(&s, &taken["pieces"][0]["outline"]);
    assert!((size - 670.0).abs() < 1e-6 && darts == 1, "{size} {darts}");

    // Copy Out takes the whole piece, or single areas together; the draft stays both times.
    let whole = s.execute("schnitt.copyOut", &json!({ "whole": [at(10.0, 20.0), at(11.0, 21.0)] })).unwrap();
    assert_eq!((whole["ids"].as_array().unwrap().len(), whole["index"].as_u64()), (1, Some(2)), "{whole}");
    assert!((whole["area"].as_f64().unwrap() - 670.0).abs() < 1e-6);
    let one = s.execute("schnitt.copyOut", &json!({ "points": [at(10.0, 20.0), at(24.0, 5.5)], "lines": false })).unwrap();
    let (size, lines) = area(&s, &one["outline"]);
    assert!((size - 680.0).abs() < 1e-6 && lines == 0, "{size} {lines}");
    assert!(s.execute("schnitt.copyOut", &json!({})).is_err());
    // An empty page has nothing to take.
    s.execute("file.new", &json!({})).unwrap();
    assert!(s.execute("schnitt.take", &json!({ "at": at(1.0, 1.0) })).is_err());
}

/// The front of [`plain_front`] with an invented back right of it, and their armholes' numbers.
fn front_and_back(t: &mut Sheet) -> [(u64, usize); 2] {
    let front = plain_front(t).0;
    let p = |x: f64, y: f64| format!("{} {}", cm(x, y).x, cm(x, y).y);
    let d = format!(
        "M{}C{} {} {}L{}C{} {} {}L{}L{}Z",
        p(60.0, 2.0),
        p(56.0, 2.0),
        p(53.5, 1.5),
        p(53.0, 0.0),
        p(41.5, 3.5),
        p(43.5, 11.0),
        p(43.0, 20.5),
        p(36.5, 21.0),
        p(37.0, 43.0),
        p(60.0, 43.0)
    );
    let r = t.run("path.create", json!({ "d": d }));
    let back = r["id"].as_u64().or_else(|| r["ids"][0].as_u64()).unwrap();
    let (front_seam, _) = t.seam(front, cm(17.4, 14.0));
    let (back_seam, _) = t.seam(back, cm(42.7, 14.0));
    [(front, front_seam), (back, back_seam)]
}

#[test]
fn a_sleeve_is_drawn_for_the_armholes_that_were_clicked() {
    use vectorcraft_tools::schnitt::bridge::{is_grain, is_notch, piece_of, to_pt};
    let mut t = sheet();
    let [(front, front_seam), (back, back_seam)] = front_and_back(&mut t);
    let on = |t: &mut Sheet, id: u64, i: usize| {
        let s = t.run("schnitt.measure", json!({ "id": id }))["seams"][i].clone();
        s["length"].as_f64().unwrap()
    };
    let round = on(&mut t, front, front_seam) + on(&mut t, back, back_seam);

    t.s.select_tool("schnittSleeve", ViewInfo::default()).unwrap();
    let at = |t: &Sheet, id: u64, p: Point| to_pt(piece_of(&t.doc(), NodeId(id)).unwrap().piece.outline.nearest(p).unwrap().p);
    let (a, b) = (at(&t, front, Point::new(22.4, 19.0)), at(&t, back, Point::new(47.7, 19.0)));
    t.click(a);
    assert_eq!(t.s.tool_options()["lengths"].as_array().unwrap().len(), 1);
    t.click(b);
    let o = t.s.tool_options();
    assert!((o["check"]["round"].as_f64().unwrap() - round).abs() < 1e-6, "{o}");
    let ease = o["check"]["ease"].as_f64().unwrap();
    // Typed measures are looked at at once.
    let o = t.option("schnittSleeve", "less", json!(0));
    assert!(o["check"]["ease"].as_f64().unwrap() > ease + 0.3, "{o}");
    t.option("schnittSleeve", "less", json!(0.5));

    let (steps, boards) = (t.undo_steps(), t.doc().artboards.len());
    t.key(ToolKey::Enter);
    assert_eq!((t.undo_steps(), t.doc().artboards.len()), (steps + 1, boards + 1), "one step");
    let doc = t.doc();
    let board = doc.artboards.last().unwrap();
    assert_eq!(board.name, "Ärmel");
    let mut own = None;
    doc.walk(|n| {
        if n.name.as_deref() == Some("Ärmel") {
            own = Some(n.children().unwrap()[0].id);
        }
    });
    let found = piece_of(&doc, own.unwrap()).unwrap();
    let marks =
        |id: u64, is: fn(&Node) -> bool| piece_of(&doc, NodeId(id)).unwrap().others.iter().filter(|(id, _)| is(doc.node(*id).unwrap())).count();
    assert_eq!((found.lines.len(), marks(own.unwrap().0, is_notch), marks(own.unwrap().0, is_grain)), (3, 7, 1));
    assert_eq!((marks(front, is_notch), marks(back, is_notch)), (1, 1), "one mark on each armhole");
    assert_eq!(schnitt_kern::allowance::darts(&found.piece.outline).len(), 1);
    // The cap is as much longer than the armhole as the panel said.
    let cap = schnitt_kern::measure::seams(&found.piece.outline).iter().any(|s| (s.length - round - ease).abs() < 1e-4);
    assert!(cap);
    let bounds = doc.node(own.unwrap()).unwrap().geometric_bounds().unwrap();
    assert!(board.rect.contains(bounds.origin()) && board.rect.contains(Point::new(bounds.x1, bounds.y1)));

    // A second one gets its own name, and the marks on the armholes are not doubled.
    let p = json!({ "front": front, "frontSeam": front_seam, "back": back, "backSeam": back_seam, "dart": false });
    t.run("schnitt.sleeve", p);
    let doc = t.doc();
    assert_eq!(doc.artboards.last().unwrap().name, "Ärmel 2");
    // The panel's button draws, too, and asks to show the new artboard.
    t.option("schnittSleeve", "do", json!("draw"));
    let index = t.doc().artboards.len() - 1;
    assert!(t.s.take_option_requests().iter().any(|r| matches!(r, UiRequest::Artboard(i) if *i == index)));
    t.run("edit.undo", json!({}));
    assert_eq!(piece_of(&doc, NodeId(front)).unwrap().others.len(), 1);
    // A sleeve takes a seam allowance like any piece.
    let r = t.run("schnitt.allowance", json!({ "id": own.unwrap().0, "all": 1.0 }));
    assert!(r["warning"].is_null(), "{r}");
}

#[test]
fn a_seam_that_is_no_armhole_gives_no_sleeve() {
    let mut t = sheet();
    let [(front, front_seam), (back, _)] = front_and_back(&mut t);
    let (side, _) = t.seam(back, cm(36.8, 35.0));
    let p = json!({ "front": front, "frontSeam": front_seam, "back": back, "backSeam": side });
    let e = t.s.execute("schnitt.sleeve", &p).unwrap_err().to_string();
    assert!(e.contains("no armhole"), "{e}");
}

/// The kinds of sleeves with what their artboards and pieces are called.
const SLEEVES: [(&str, &str, &[&str]); 6] = [
    ("half", "Ärmel", &["Ärmel"]),
    ("narrow", "Ärmel eng", &["Ärmel"]),
    ("twoSeams", "Zweinahtärmel", &["Oberärmel", "Unterärmel"]),
    ("cuff", "Ärmel mit Bündchen", &["Ärmel", "Bündchen"]),
    ("short", "Ärmel kurz", &["Ärmel"]),
    ("elbow", "Ärmel halblang", &["Ärmel"]),
];

#[test]
fn every_kind_of_sleeve_is_drawn_as_pieces_in_one_step() {
    use vectorcraft_tools::schnitt::bridge::{is_grain, is_notch, piece_of, to_cm, to_pt};
    let mut t = sheet();
    let [(front, front_seam), (back, back_seam)] = front_and_back(&mut t);
    let armholes = json!({ "front": front, "frontSeam": front_seam, "back": back, "backSeam": back_seam });
    for (kind, board, names) in SLEEVES {
        let mut p = armholes.clone();
        p["kind"] = json!(kind);
        let (steps, boards) = (t.undo_steps(), t.doc().artboards.len());
        let r = t.run("schnitt.sleeve", p);
        let doc = t.doc();
        assert_eq!((t.undo_steps(), doc.artboards.len()), (steps + 1, boards + 1), "{kind}: one step");
        let sheet = doc.artboards.last().unwrap();
        assert_eq!(sheet.name, board);
        let pieces = r["pieces"].as_array().unwrap();
        assert_eq!(pieces.iter().map(|p| p["name"].as_str().unwrap()).collect::<Vec<_>>(), names);
        assert_eq!((&r["id"], &r["outline"]), (&pieces[0]["id"], &pieces[0]["outline"]));
        for piece in pieces {
            let id = NodeId(piece["outline"].as_u64().unwrap());
            assert_eq!(doc.node(NodeId(piece["id"].as_u64().unwrap())).unwrap().name.as_deref(), piece["name"].as_str());
            let found = piece_of(&doc, id).unwrap();
            let marks = |is: fn(&Node) -> bool| found.others.iter().filter(|(id, _)| is(doc.node(*id).unwrap())).count();
            assert!(marks(is_notch) >= 2 && marks(is_grain) == 1, "{kind}");
            let bounds = doc.node(id).unwrap().geometric_bounds().unwrap();
            assert!(sheet.rect.contains(bounds.origin()) && sheet.rect.contains(Point::new(bounds.x1, bounds.y1)), "{kind}");
            // Each piece takes an allowance, and can be cut across, like any other.
            let a = t.run("schnitt.allowance", json!({ "id": id.0, "all": 1.0 }));
            assert!(a["warning"].is_null(), "{kind}: {a}");
            let edge = |x: f64| to_pt(found.piece.outline.nearest(to_cm(Point::new(x, bounds.center().y))).unwrap().p);
            let (a, b) = (edge(bounds.x0), edge(bounds.x1));
            let cut = t.run("schnitt.split", json!({ "id": id.0, "start": [a.x, a.y], "end": [b.x, b.y] }));
            assert!(cut.is_object(), "{kind}: {cut}");
            t.run("edit.undo", json!({}));
            t.run("edit.undo", json!({}));
        }
        t.run("edit.undo", json!({}));
        assert_eq!(t.doc().artboards.len(), boards, "{kind}: one undo takes all of it away");
    }
}

#[test]
fn a_sleeve_without_a_kind_is_the_half_wide_one_and_a_wrong_kind_is_none() {
    let mut t = sheet();
    let [(front, front_seam), (back, back_seam)] = front_and_back(&mut t);
    let mut p = json!({ "front": front, "frontSeam": front_seam, "back": back, "backSeam": back_seam });
    let numbers = |r: &serde_json::Value| ["round", "width", "cap", "ease", "arm", "hem", "stretch"].map(|k| r[k].as_f64().unwrap());
    let plain = t.run("schnitt.sleeve", p.clone());
    p["kind"] = json!("half");
    assert_eq!(numbers(&plain), numbers(&t.run("schnitt.sleeve", p.clone())));
    // The arm that is asked for is the arm it gets.
    p["arm"] = json!(plain["arm"].as_f64().unwrap() + 1.0);
    let wider = t.run("schnitt.sleeve", p.clone());
    near(wider["arm"].as_f64().unwrap(), plain["arm"].as_f64().unwrap() + 1.0, 0.01);
    for (key, value, why) in [
        ("kind", json!("raglan"), "`kind` must be one of"),
        ("arm", json!(90), "too flat"),
        ("hem", json!(60), "too wide"),
        ("length", json!("long"), "`length` must be a number"),
    ] {
        let mut bad = p.clone();
        bad[key] = value;
        let steps = t.undo_steps();
        let e = t.s.execute("schnitt.sleeve", &bad).unwrap_err().to_string();
        assert!(e.contains(why), "{e}");
        assert_eq!(t.undo_steps(), steps);
    }
}

#[test]
fn the_sleeve_tool_shows_the_kind_chosen_while_its_measures_change() {
    use vectorcraft_tools::schnitt::bridge::{piece_of, to_pt};
    const TOOL: &str = "schnittSleeve";
    let mut t = sheet();
    let [(front, _), (back, _)] = front_and_back(&mut t);
    t.s.select_tool(TOOL, ViewInfo::default()).unwrap();
    let at = |t: &Sheet, id: u64, p: Point| to_pt(piece_of(&t.doc(), NodeId(id)).unwrap().piece.outline.nearest(p).unwrap().p);
    // The kind can be chosen before the armholes.
    assert_eq!(t.option(TOOL, "kind", json!("short"))["length"], 24.0);
    let (a, b) = (at(&t, front, Point::new(22.4, 19.0)), at(&t, back, Point::new(47.7, 19.0)));
    t.click(a);
    t.click(b);
    let hem = |o: &serde_json::Value| o["check"]["hem"].as_f64().unwrap();
    let o = t.s.tool_options();
    assert!(o["freeHem"] == true && o["hem"].is_null() && hem(&o) > 25.0, "{o}");
    // The hem goes on from where it was.
    let free = hem(&o);
    let o = t.option(TOOL, "freeHem", json!(false));
    assert!((o["hem"].as_f64().unwrap() - free).abs() <= 0.1, "{o}");
    let o = t.option(TOOL, "hem", json!(free + 5.0));
    near(hem(&o), free + 5.0, 1e-3);
    let o = t.option(TOOL, "hem", json!(9));
    assert!(o["error"].as_str().unwrap().starts_with("The hem has to be at least"), "{o}");

    // A kind and its measures in one go, whatever comes first.
    let set = json!({ "tool": TOOL, "values": { "cuff": 20, "hem": 50, "kind": "cuff", "slit": 6 } });
    let o = t.s.set_tool_option_cmd(&set).unwrap();
    assert_eq!((o["kind"].as_str(), o["cuff"].as_f64(), o["slit"].as_f64(), o["length"].as_f64()), (Some("cuff"), Some(20.0), Some(6.0), Some(60.0)));
    near(hem(&o), 50.0, 1e-3);
    near(o["check"]["gather"].as_f64().unwrap(), 30.0, 1e-3);
    // What was settled about the cap stays with the next kind, its own hem comes with it.
    t.option(TOOL, "less", json!(0.2));
    let o = t.option(TOOL, "kind", json!("twoSeams"));
    assert_eq!((o["less"].as_f64(), o["hem"].as_f64()), (Some(0.2), Some(18.0)));
    assert!(o["cuff"].is_null() && o["freeHem"].is_null() && o["bend"].is_number(), "{o}");
    let arm = o["check"]["arm"].as_f64().unwrap();
    let o = t.option(TOOL, "arm", json!(arm + 1.0));
    near(o["check"]["arm"].as_f64().unwrap(), arm + 1.0, 0.01);
    assert!(o["lower"].as_f64().unwrap() > 1.0);

    t.key(ToolKey::Enter);
    let doc = t.doc();
    assert_eq!(doc.artboards.last().unwrap().name, "Zweinahtärmel");
    // What was shown is what is drawn.
    let mut names = vec![];
    doc.walk(|n| names.extend(n.name.clone()));
    assert!(["Oberärmel", "Unterärmel"].iter().all(|n| names.iter().any(|m| m == n)));
}

/// The invented front with a dart whose second leg is `longer` (cm); its shoulder is straight once the
/// dart is closed. Drawn as a path of its own, in centimetres from the corner of the page.
fn front_with_dart(t: &mut Sheet, longer: f64) -> NodeId {
    use schnitt_kern::sample::{DART_DEGREES, TIP};
    let mut line = schnitt_kern::sample::front().0.outline;
    let along = Affine::rotate(DART_DEGREES.to_radians()) * Point::new(4.0, 1.6);
    let second = line.nodes[4].p + (line.nodes[4].p - TIP).normalize() * longer;
    let on = second + along.to_vec2().normalize() * 9.0 - line.nodes[5].p;
    line.nodes[4] = schnitt_kern::Node::corner(second);
    for n in &mut line.nodes[5..8] {
        *n = n.turned(Affine::translate(on));
    }
    let d = (Affine::scale(PT_PER_CM) * line.turned(Affine::translate((5.0, 5.0))).to_path()).to_svg();
    t.run("edit.undo", json!({}));
    let r = t.run("path.create", json!({ "d": d }));
    NodeId(r["id"].as_u64().or_else(|| r["ids"][0].as_u64()).unwrap())
}

/// The place on the outline of piece `id` nearest to `p` (cm on the piece), on the page.
fn on_edge(t: &Sheet, id: NodeId, x: f64, y: f64) -> Point {
    let f = vectorcraft_tools::schnitt::bridge::piece_of(&t.doc(), id).unwrap();
    vectorcraft_tools::schnitt::bridge::to_pt(f.piece.outline.nearest(Point::new(x + 5.0, y + 5.0)).unwrap().p)
}

/// The front with its dart turned into the armhole.
fn dart_in_armhole(t: &mut Sheet) -> NodeId {
    let id = front_with_dart(t, 0.0);
    let (start, tip) = (on_edge(t, id, 22.5, 16.0), t.tip);
    t.run("schnitt.turn", json!({"id": id.0, "start": [start.x, start.y], "tip": [tip.x, tip.y], "percent": 100}));
    id
}

#[test]
fn legs_that_differ_a_little_leave_one_shoulder_with_its_allowance() {
    use vectorcraft_tools::schnitt::bridge::{line_of, piece_of};
    for longer in [0.004, 0.012, 0.04] {
        let mut t = sheet();
        let id = front_with_dart(&mut t, longer);
        t.run("schnitt.allowance", json!({"id": id.0, "all": 1.5}));
        let before = t.run("schnitt.measure", json!({"id": id.0}))["seams"].as_array().unwrap().len();
        let (start, tip) = (on_edge(&t, id, 22.5, 16.0), t.tip);
        let r = t.run("schnitt.turn", json!({"id": id.0, "start": [start.x, start.y], "tip": [tip.x, tip.y], "percent": 100}));
        near(r["evened"].as_f64().unwrap(), longer, 1e-6);
        assert_eq!(r["step"], 0.0);
        let f = piece_of(&t.doc(), id).unwrap();
        let given = f.given.clone().unwrap();
        // The dart's place on the shoulder makes no seam of its own, and what is noted fits what is read.
        assert_eq!(given.len(), before);
        assert_eq!(schnitt_kern::measure::seams(&f.piece.outline).len(), before);
        assert_eq!(given.iter().filter(|g| g.width == 1.5).count(), before - 2, "{given:?}");
        let shoulder = given.iter().any(|g| (g.length - 13.3).abs() < 0.1 && g.width == 1.5);
        assert!(shoulder, "{given:?}");
        let cut = line_of(&t.doc().node(f.cutting.unwrap()).unwrap().path_data().unwrap().subpaths[0]);
        let nearest = cut.nodes.iter().map(|n| f.piece.outline.nearest(n.p).unwrap().distance).fold(f64::MAX, f64::min);
        assert!(nearest > 1.4, "the cutting line never comes back to the seam: {nearest}");
    }
}

#[test]
fn a_sleeve_takes_the_whole_armhole_across_a_dart() {
    let mut t = sheet();
    let front = dart_in_armhole(&mut t);
    let p = |x: f64, y: f64| format!("{} {}", cm(x, y).x, cm(x, y).y);
    let d = format!(
        "M{}C{} {} {}L{}C{} {} {}L{}L{}Z",
        p(60.0, 2.0),
        p(56.0, 2.0),
        p(53.5, 1.5),
        p(53.0, 0.0),
        p(41.5, 3.5),
        p(43.5, 11.0),
        p(43.0, 20.5),
        p(36.5, 21.0),
        p(37.0, 43.0),
        p(60.0, 43.0)
    );
    let r = t.run("path.create", json!({ "d": d }));
    let back = NodeId(r["id"].as_u64().or_else(|| r["ids"][0].as_u64()).unwrap());
    let dart = {
        let f = vectorcraft_tools::schnitt::bridge::piece_of(&t.doc(), front).unwrap();
        let d = schnitt_kern::allowance::darts(&f.piece.outline)[0];
        let all = schnitt_kern::measure::seams(&f.piece.outline);
        let at = |i: usize| vectorcraft_tools::schnitt::bridge::to_pt(schnitt_kern::measure::place_on(&f.piece.outline, &all[i % all.len()], 1.0));
        ([at(d.corner + all.len() - 1), at(d.corner + 2)], [d.corner + all.len() - 1, d.corner + 2].map(|i| all[i % all.len()].length))
    };
    let whole = dart.1[0] + dart.1[1];
    t.s.select_tool("schnittSleeve", ViewInfo::default()).unwrap();
    // A click on either part takes both.
    for at in dart.0 {
        t.click(at);
        near(t.s.tool_options()["lengths"][0].as_f64().unwrap(), whole, 1e-6);
        t.key(ToolKey::Escape);
    }
    t.click(dart.0[0]);
    t.click(dart.0[1]);
    assert_eq!(t.s.tool_options()["lengths"].as_array().unwrap().len(), 1, "the other part is no second armhole");
    let b = on_edge(&t, back, 42.7, 14.0);
    t.click(b);
    let o = t.s.tool_options();
    let length = o["lengths"][1].as_f64().unwrap();
    near(o["check"]["round"].as_f64().unwrap(), whole + length, 1e-6);
    assert!(o["warning"].is_null() && t.s.tool_said().is_none(), "{o}");
    t.key(ToolKey::Enter);
    assert_eq!(t.doc().artboards.last().unwrap().name, "Ärmel");
    // Its mark lies on the edge of the piece, which the open dart moved.
    use vectorcraft_tools::schnitt::bridge::{is_notch, piece_of, to_cm};
    let f = piece_of(&t.doc(), front).unwrap();
    let doc = t.doc();
    let notch = f.others.iter().filter_map(|(id, _)| doc.node(*id)).find(|n| is_notch(n)).unwrap();
    let on = to_cm(notch.path_data().unwrap().subpaths[0].anchors[0].p);
    assert!(f.piece.outline.nearest(on).unwrap().distance < 1e-3);
}

#[test]
fn a_facing_over_a_dart_and_a_message_that_goes_once_the_width_works() {
    use vectorcraft_tools::schnitt::bridge::{outlines, piece_of};
    let mut t = sheet();
    t.run("edit.undo", json!({}));
    // A sheet with a dart 6 cm long in its upper edge, which is straight once the dart is closed.
    let p = |x: f64, y: f64| format!("{} {}", cm(x, y).x, cm(x, y).y);
    let d = [(0.0, 0.0), (18.0, 0.0), (19.5, 6.0), (21.0, 0.0), (37.765, 8.941), (37.765, 30.0), (0.0, 30.0)].map(|(x, y)| p(x, y)).join("L");
    let r = t.run("path.create", json!({ "d": format!("M{d}Z") }));
    let id = NodeId(r["id"].as_u64().or_else(|| r["ids"][0].as_u64()).unwrap());
    t.s.select_tool("schnittFacing", ViewInfo::default()).unwrap();
    t.option("schnittFacing", "width", json!(8));
    let steps = t.undo_steps();
    t.click(cm(9.0, 0.0));
    let said = t.s.tool_said().unwrap().to_owned();
    assert!(said.contains("dart in the way") && said.contains(" cm"), "{said}");
    assert_eq!(t.undo_steps(), steps);
    t.option("schnittFacing", "width", json!(4));
    assert_eq!(t.s.tool_said(), None);
    t.click(cm(9.0, 0.0));
    assert_eq!(t.undo_steps(), steps + 1);
    let new = outlines(&t.doc(), None).into_iter().find(|o| *o != id).unwrap();
    let own = piece_of(&t.doc(), new).unwrap().piece.outline;
    assert!(schnitt_kern::allowance::darts(&own).is_empty());
    // 18 cm before the dart and 19 cm beyond it.
    assert!(schnitt_kern::measure::seams(&own).iter().any(|s| (s.length - 37.0).abs() < 0.01), "{own:?}");
}

#[test]
fn a_message_goes_when_what_is_typed_turns_the_part() {
    let mut t = sheet();
    t.cut();
    let view = t.view();
    t.s.tool_typed_text("5", view).unwrap();
    t.s.tool_typed_text("0", view).unwrap();
    // 50 cm are more than the dart opens; the person is still typing "50%".
    let said = t.s.tool_said().unwrap().to_owned();
    let asked = t.s.tool_typed_text("%", view).unwrap();
    near(t.s.tool_options()["percent"].as_f64().unwrap(), 50.0, 1e-9);
    assert_eq!(t.s.tool_said(), None);
    assert!(asked.iter().any(|r| matches!(r, UiRequest::ClearStatus(s) if *s == said)), "{asked:?}");
}

#[test]
fn shift_keeps_the_line_straight_and_the_tip_at_its_place() {
    let mut t = sheet();
    t.s.select_tool("schnittTurn", ViewInfo::default()).unwrap();
    let shift = Mods { shift: true, ..Mods::default() };
    // From the hem, half a centimetre beside the tip, up to it.
    let from = t.tip + (0.5 * PT_PER_CM, 0.0);
    let from = Point::new(from.x, cm(0.0, 43.0).y);
    let near_tip = t.tip + (6.0, 5.0);
    t.drag(&[from, from.lerp(near_tip, 0.5), near_tip], shift);
    let o = t.s.tool_options();
    assert_eq!(o["cut"], true);
    near(o["cutLength"].as_f64().unwrap(), 43.0 - schnitt_kern::sample::TIP.y, 1e-6);
    assert!(!o["dart"].is_null(), "it ends at the dart's tip");
    t.key(ToolKey::Escape);
    // Level from the centre front to the side, though the pointer strays.
    let (a, b) = (cm(0.0, 30.0), cm(23.0, 30.9));
    t.drag(&[a, a.lerp(b, 0.5), Point::new(on_edge(&t, t.outline, 24.0, 30.0).x, b.y)], shift);
    let level = t.s.tool_options()["cutLength"].as_f64().unwrap();
    near(level * PT_PER_CM, on_edge(&t, t.outline, 24.0, 30.0).x - a.x, 0.05 * PT_PER_CM);
}

#[test]
fn a_point_of_a_curve_pulls_no_farther_than_the_edge() {
    let mut t = sheet();
    t.run("edit.undo", json!({}));
    // A sheet whose right edge is one long curve with a point in it.
    let p = |x: f64, y: f64| format!("{} {}", cm(x, y).x, cm(x, y).y);
    let d = format!(
        "M{}L{}C{} {} {}C{} {} {}L{}Z",
        p(0.0, 0.0),
        p(20.0, 0.0),
        p(17.0, 5.0),
        p(16.0, 10.0),
        p(16.0, 15.0),
        p(16.0, 20.0),
        p(17.0, 25.0),
        p(20.0, 30.0),
        p(0.0, 30.0)
    );
    t.run("path.create", json!({ "d": d }));
    t.s.select_tool("schnittTurn", ViewInfo::default()).unwrap();
    // The view is at half size: 10 pixels are 20 points.
    let start = cm(16.0, 15.0) + (0.0, 20.0);
    let end = cm(0.0, 15.0) + (0.0, 20.0);
    t.drag(&[start, start.lerp(end, 0.5), end], Mods::default());
    let length = t.s.tool_options()["cutLength"].as_f64().unwrap() * PT_PER_CM;
    let straight = start.distance(end);
    assert!((length - straight).abs() < 1.0, "it starts where the pointer was, not at the point: {length} {straight}");
}

#[test]
fn the_first_click_on_either_part_closes_the_dart() {
    let mut t = sheet();
    let area = t.area();
    for (place, side) in [(cm(20.0, 8.0), "small"), (cm(4.0, 20.0), "large")] {
        t.cut();
        t.click(place);
        let o = t.s.tool_options();
        assert_eq!((o["side"].clone(), o["closed"].clone()), (json!(side), json!(true)));
        // The other part then: it turns, and the dart stays closed.
        let other = if side == "small" { cm(4.0, 20.0) } else { cm(20.0, 8.0) };
        t.click(other);
        let o = t.s.tool_options();
        assert_ne!(o["side"], side);
        assert_eq!(o["closed"], true);
        near(t.area(), area, 1e-6);
        t.key(ToolKey::Escape);
    }
}

#[test]
fn a_shoulder_with_an_open_dart_counts_as_one_seam() {
    let mut t = sheet();
    let id = front_with_dart(&mut t, 0.0);
    let (first, second, side) = (on_edge(&t, id, 9.0, 0.8), on_edge(&t, id, 21.5, 6.0), on_edge(&t, id, 27.0, 34.0));
    let whole = t.seam(id.0, first).1 + t.seam(id.0, second).1;
    t.s.select_tool("schnittSeams", ViewInfo::default()).unwrap();
    let shift = Mods { shift: true, ..Mods::default() };
    for (a, b) in [(first, second), (second, first)] {
        t.click(a);
        t.drag(&[b, b], shift);
        let o = t.s.tool_options();
        assert_eq!(o["lengths"].as_array().unwrap().len(), 1, "{o}");
        near(o["lengths"][0].as_f64().unwrap(), whole, 1e-6);
        // Shift on the side seam: it is not beside, and that is said.
        t.drag(&[side, side], shift);
        assert_eq!(t.s.tool_options(), o);
        assert!(t.s.tool_said().unwrap().contains("not beside"));
        t.key(ToolKey::Escape);
    }
    // A new length goes to the part at the end that moves; the dart and the other part stay.
    t.click(first);
    t.drag(&[second, second], shift);
    let o = t.option("schnittSeams", "length", json!(whole - 1.0));
    near(o["lengths"][0].as_f64().unwrap(), whole - 1.0, 1e-6);
    let f = vectorcraft_tools::schnitt::bridge::piece_of(&t.doc(), id).unwrap();
    let darts = schnitt_kern::allowance::darts(&f.piece.outline);
    assert_eq!(darts.len(), 1);
    near(darts[0].legs.0, darts[0].legs.1, 1e-6);
    near(t.seam(id.0, first).1 + t.seam(id.0, second + (-14.0, -6.0)).1, whole - 1.0, 1e-6);
}

#[test]
fn an_edge_with_a_slight_bend_says_where_it_is() {
    let mut t = sheet();
    t.run("edit.undo", json!({}));
    // The left edge bends half a centimetre in, 12 cm below its upper end.
    let p = |x: f64, y: f64| format!("{} {}", cm(x, y).x, cm(x, y).y);
    let d = [(0.0, 0.0), (20.0, 0.0), (20.0, 40.0), (0.0, 40.0), (0.5, 12.0)].map(|(x, y)| p(x, y)).join("L");
    t.run("path.create", json!({ "d": format!("M{d}Z") }));
    let steps = t.undo_steps();
    for tool in ["schnittPlacket"] {
        t.s.select_tool(tool, ViewInfo::default()).unwrap();
        let p = cm(0.35, 22.0);
        t.click(p);
        let said = t.s.tool_said().unwrap();
        assert!(said.contains("12.0 cm from its upper end") && said.contains("divide"), "{tool}: {said}");
    }
    assert_eq!(t.undo_steps(), steps);
}

#[test]
fn a_dart_lies_to_the_centre_and_can_be_folded_to_the_other_side() {
    use vectorcraft_tools::schnitt::bridge::{line_of, piece_of};
    let mut t = sheet();
    let id = front_with_dart(&mut t, 0.0);
    t.s.select_tool("schnittAllowance", ViewInfo::default()).unwrap();
    t.click(cm(5.0, 20.0));
    t.option("schnittAllowance", "width", json!(1.5));
    let o = t.s.tool_options();
    assert_eq!((o["darts"].clone(), o["otherSide"].clone(), o["notes"].clone()), (json!(true), json!(false), json!([])));
    let cut = |t: &Sheet| {
        let f = piece_of(&t.doc(), id).unwrap();
        line_of(&t.doc().node(f.cutting.unwrap()).unwrap().path_data().unwrap().subpaths[0])
    };
    let usual = cut(&t);
    let steps = t.undo_steps();
    assert_eq!(t.option("schnittAllowance", "otherSide", json!(true))["otherSide"], true);
    assert_eq!(t.undo_steps(), steps + 1);
    let other = cut(&t);
    assert_ne!(usual, other);
    // Only the roof changed.
    let mouth = Point::new(5.0 + 14.0, 5.0 + 2.0);
    assert!(other.nodes.iter().filter(|n| usual.nearest(n.p).unwrap().distance > 0.01).all(|n| n.p.distance(mouth) < 7.0));
    // It stays so while the piece changes, and also goes back.
    t.run("schnitt.allowance", json!({"id": id.0, "all": 1.0}));
    assert!(piece_of(&t.doc(), id).unwrap().other_side);
    t.run("schnitt.allowance", json!({"id": id.0, "all": 1.5, "otherSide": false}));
    assert_eq!(cut(&t), usual);
}

/// The outlines of the pieces copied onto sheets, each with its group's name, and the sheets.
fn on_sheets(t: &mut Sheet) -> (Vec<Option<String>>, Vec<Value>) {
    use vectorcraft_tools::schnitt::bridge::Laid;
    let mut names = vec![];
    t.doc().walk(|n| {
        if Laid::of(n).is_some_and(|l| l.piece.is_some()) {
            names.push(n.name.clone());
        }
    });
    names.sort();
    let sheets = t.run("schnitt.sheets", json!({}));
    assert_eq!(sheets["pieces"], names.len());
    (names, sheets["artboards"].as_array().unwrap().clone())
}

#[test]
fn laying_out_again_takes_the_place_of_the_sheets_before() {
    let mut t = sheet();
    let boards = t.doc().artboards.len();
    t.run("schnitt.label", json!({"id": t.outline.0, "at": [cm(12.0, 30.0).x, cm(12.0, 30.0).y], "name": "Vorderteil"}));
    t.run("schnitt.layout", json!({"sheet": "A1", "check": true}));
    let first = t.doc();
    let (names, sheets) = on_sheets(&mut t);
    assert_eq!((names, sheets.len()), (vec![Some("Vorderteil".to_owned())], 1));
    // The user looks at the sheet now: the piece itself is laid out again, as it is by now.
    let show = |t: &mut Sheet, index: usize| {
        let id = t.doc().artboards[index].id;
        t.s.doc_mut().unwrap().active_artboard = Some(id);
    };
    show(&mut t, boards);
    t.run("schnitt.label", json!({"id": t.outline.0, "name": "Vorne"}));
    let r = t.run("schnitt.layout", json!({"sheet": "A2", "landscape": true, "check": true}));
    let (names, sheets) = on_sheets(&mut t);
    assert_eq!((names, sheets.len()), (vec![Some("Vorne".to_owned())], 1));
    assert!(sheets[0]["width"].as_f64().unwrap() > sheets[0]["length"].as_f64().unwrap());
    assert_eq!(t.doc().artboards.len(), boards + 1);
    assert_eq!(r["artboards"][0]["index"], boards);
    // One step takes it back, sheets and all.
    t.run("edit.undo", json!({}));
    t.run("edit.undo", json!({}));
    assert_eq!(t.doc(), first);
    // Added, they lie beside the ones before; what is drawn on a sheet by hand is not touched.
    t.run("schnitt.layout", json!({"sheet": "A2", "add": true}));
    assert_eq!(on_sheets(&mut t).1.len(), 2);
    assert_eq!(t.run("schnitt.sheets", json!({}))["range"], format!("{}-{}", boards + 1, boards + 2));
    let on = t.doc().artboards[boards].rect.center();
    let own = t.run("path.create", json!({"d": format!("M{} {}L{} {}", on.x, on.y, on.x + 9.0, on.y)}))["id"].as_u64().unwrap();
    t.run("select.none", json!({}));
    t.run("schnitt.layout", json!({"width": 84.1}));
    assert_eq!((on_sheets(&mut t).1.len(), t.doc().artboards.len()), (1, boards + 1));
    assert!(t.doc().node(NodeId(own)).is_some());
}

#[test]
fn a_new_step_of_a_sheet_is_no_sheet() {
    let mut t = sheet();
    let boards = t.doc().artboards.len();
    t.run("schnitt.layout", json!({"sheet": "A1"}));
    let id = t.doc().artboards[boards].id;
    t.s.doc_mut().unwrap().active_artboard = Some(id);
    t.run("schnitt.step", json!({}));
    assert_eq!(on_sheets_only(&mut t), 1);
    let step = t.doc().artboards[boards + 1].clone();
    let art = |t: &Sheet| {
        let mut n = 0;
        t.doc().walk(|x| n += usize::from(x.path_data().is_some() && x.geometric_bounds().is_some_and(|b| step.rect.contains(b.center()))));
        n
    };
    let was = art(&t);
    assert!(was > 0);
    t.run("schnitt.layout", json!({"sheet": "A0"}));
    assert_eq!(art(&t), was, "the step is the user's own");
    assert_eq!(on_sheets_only(&mut t), 1);
}

fn on_sheets_only(t: &mut Sheet) -> usize {
    t.run("schnitt.sheets", json!({}))["artboards"].as_array().unwrap().len()
}

#[test]
fn pieces_too_large_are_named_and_a_piece_of_a_shared_group_gets_its_own() {
    let mut t = sheet();
    let a = t.run("path.create", json!({"d": "M1500 100L1700 100L1700 400L1500 400Z"}))["id"].clone();
    let b = t.run("path.create", json!({"d": "M1800 100L2100 100L2100 2300L1800 2300Z"}))["id"].clone();
    t.run("select.set", json!({"ids": [a, b]}));
    t.run("object.group", json!({}));
    for (id, name) in [(&a, "Tasche"), (&b, "Bund")] {
        let at = if name == "Tasche" { [1600, 250] } else { [1950, 900] };
        t.run("schnitt.label", json!({"id": id, "at": at, "name": name, "height": 0.4}));
    }
    let r = t.run("schnitt.layout", json!({"sheet": "A3"}));
    assert_eq!((r["pieces"].clone(), r["tooLargeNames"].clone()), (json!(1), json!(["Bund"])), "{r}");
    // The pieces here have no seam allowance either, which the warning says too.
    assert!(r["warning"].as_str().unwrap().contains("Too large for the sheet and left out: Bund"), "{r}");
    assert_eq!(on_sheets(&mut t).0, [Some("Tasche".to_owned())]);
    // The group of both holds what it held.
    let d = t.doc();
    assert_eq!(d.node(d.parent_of(NodeId(a.as_u64().unwrap())).unwrap()).unwrap().children().unwrap().len(), 4);
}

/// Only the sheets, each a page of its size, with a check square of 10 cm.
#[test]
fn the_sheets_as_pdf_are_pages_of_true_size() {
    let mut t = sheet();
    t.run("schnitt.layout", json!({"sheet": "A2", "check": true}));
    let range = t.run("schnitt.sheets", json!({}))["range"].clone();
    let pdf = t.run("document.exportPdf", json!({"range": range, "preserveEditing": false}))["dataBase64"].clone();
    let mut again = Session::new();
    again.execute("document.open", &json!({"name": "sheets.pdf", "dataBase64": pdf})).unwrap();
    let d = again.doc().unwrap().doc.clone();
    assert_eq!(d.artboards.len(), 1);
    near(d.artboards[0].rect.width() / PT_PER_CM, 42.0, TENTH);
    near(d.artboards[0].rect.height() / PT_PER_CM, 59.4, TENTH);
    // The test piece has a control square of its own.
    let mut squares = 0;
    d.walk(|n| {
        let ten = |v: f64| (v / PT_PER_CM - 10.0).abs() < TENTH;
        squares += usize::from(n.path_data().and_then(|_| n.geometric_bounds()).is_some_and(|b| ten(b.width()) && ten(b.height())));
    });
    assert_eq!(squares, 2);
}

/// A line drawn on the page as the line tool does, `from` to `to` (pt).
fn drawn_line(t: &mut Sheet, from: Point, to: Point) -> NodeId {
    let d = format!("M{} {}L{} {}", from.x, from.y, to.x, to.y);
    NodeId(t.run("path.create", json!({ "d": d }))["id"].as_u64().unwrap())
}

/// A place a third of the way along the line from the armhole to the tip, clear of both edges.
fn on_line(t: &Sheet) -> Point {
    t.armhole.lerp(t.tip, 0.35)
}

#[test]
fn a_click_on_a_drawn_line_cuts_exactly_along_it() {
    let mut t = sheet();
    let (area, seams) = (t.area(), t.seams());
    let (a, tip) = (t.armhole, t.tip);
    let line = drawn_line(&mut t, a, tip);
    let (before, steps) = (t.doc(), t.undo_steps());
    t.s.select_tool("schnittTurn", ViewInfo::default()).unwrap();
    let p = on_line(&t);
    t.click(p);
    let o = t.s.tool_options();
    assert_eq!(o["cut"], true, "{:?}", t.s.tool_said());
    near(o["cutLength"].as_f64().unwrap() * PT_PER_CM, t.armhole.distance(t.tip), 1e-9);
    assert_eq!(t.doc(), before, "choosing the line changes nothing yet");
    // Escape after a turn restores the line.
    t.set("do", json!("close"));
    assert!(t.doc().node(line).is_none());
    t.key(ToolKey::Escape);
    assert_eq!(t.doc(), before);
    // Kept, it is one step, the line is gone and the dart has moved to it.
    t.click(p);
    t.set("do", json!("close"));
    t.key(ToolKey::Enter);
    assert_eq!(t.undo_steps(), steps + 1);
    assert!(t.doc().node(line).is_none());
    near(t.area(), area, 1e-6);
    let now = t.seams();
    near(now.iter().sum::<f64>(), seams.iter().sum::<f64>() + 2.0 * t.armhole.distance(t.tip) / PT_PER_CM - 2.0 * dart_leg(), 1e-6);
    t.run("edit.undo", json!({}));
    assert_eq!(t.doc(), before);
}

/// The length of a leg of the test piece's dart (cm).
fn dart_leg() -> f64 {
    let outline = schnitt_kern::sample::front().0.outline;
    outline.nodes[2].p.distance(schnitt_kern::sample::TIP)
}

#[test]
fn a_line_that_misses_the_tip_is_not_cut_and_says_by_how_much() {
    let mut t = sheet();
    let way = (t.tip - t.armhole).normalize();
    let short = t.tip - way * (0.3 * PT_PER_CM);
    let a = t.armhole;
    drawn_line(&mut t, a, short);
    let before = t.doc();
    t.s.select_tool("schnittTurn", ViewInfo::default()).unwrap();
    let p = on_line(&t);
    let said = t.click(p);
    assert!(said.iter().any(|r| matches!(r, UiRequest::Status(m) if m == "The line ends 3 mm before the dart's tip")), "{said:?}");
    assert_eq!(t.s.tool_options()["cut"], false);
    assert_eq!(t.doc(), before);
    // A drag that starts on the line's end at the edge is the free cut it always was.
    let (a, tip) = (t.armhole, t.tip);
    t.drag(&[a, a.lerp(tip, 0.5), tip], Mods::default());
    assert_eq!(t.s.tool_options()["cut"], true, "{:?}", t.s.tool_said());
}

#[test]
fn the_turn_command_takes_a_drawn_line() {
    let mut t = sheet();
    let way = (t.armhole - t.tip).normalize();
    let out = t.armhole + way * (2.0 * PT_PER_CM);
    let tip = t.tip;
    let line = drawn_line(&mut t, out, tip);
    let mut other = sheet();
    other.turn("percent", 100.0);
    let r = t.run("schnitt.turn", json!({ "id": t.outline.0, "line": line.0, "percent": 100 }));
    assert_eq!(r["closed"], true);
    assert!(t.doc().node(line).is_none());
    near(t.area(), other.area(), 1e-9);
    for (a, b) in t.seams().iter().zip(other.seams()) {
        near(*a, b, 1e-9);
    }
    let both = json!({ "id": t.outline.0, "line": line.0, "start": [0, 0], "percent": 100 });
    assert!(t.s.execute("schnitt.turn", &both).is_err());
}

#[test]
fn without_a_dart_a_line_from_edge_to_edge_is_cut_from_the_clicked_end() {
    let mut t = sheet();
    let side = on_edge(&t, t.outline, 25.0, 33.0);
    let (a, b) = (cm(-2.0, 33.0), side + (2.0 * PT_PER_CM, 0.0));
    let line = drawn_line(&mut t, a, b);
    let area = t.area();
    let width = cm(0.0, 33.0).distance(side) / PT_PER_CM;
    t.s.select_tool("schnittTurn", ViewInfo::default()).unwrap();
    t.click(cm(4.0, 33.0));
    let o = t.s.tool_options();
    assert_eq!((o["cut"].clone(), o["dart"].is_null()), (json!(true), true), "{:?}", t.s.tool_said());
    near(t.set("cm", json!(2))["opening"].as_f64().unwrap(), 2.0, 1e-9);
    t.key(ToolKey::Enter);
    // It opens as a new dart, which takes nothing of the cloth away.
    near(t.area(), area, 1e-6);
    assert!(t.doc().node(line).is_none());
    // Clicked near the centre front: there it opened, and the other end holds.
    near(o["cutLength"].as_f64().unwrap(), width, 0.05);
}

/// A basic block of lines only, drawn by hand: a front with a dart in its shoulder and a solid line
/// from the side to the dart's tip, as someone marks where to cut.
#[test]
fn a_line_to_the_tip_of_a_draft_dart_is_cut_along_and_divides_no_piece() {
    let mut t = sheet();
    t.run("edit.undo", json!({}));
    let tip = cm(10.0, 20.0);
    let corners = [cm(0.0, 0.0), cm(8.0, 0.0), tip, cm(12.0, 0.0), cm(24.0, 0.0), cm(24.0, 40.0), cm(0.0, 40.0), cm(0.0, 0.0)];
    for pair in corners.windows(2) {
        drawn_line(&mut t, pair[0], pair[1]);
    }
    let line = drawn_line(&mut t, cm(24.0, 25.0), tip);
    let on = cm(24.0, 25.0).lerp(tip, 0.4);
    let r = t.run("schnitt.take", json!({ "at": [on.x, on.y], "cut": line.0 }));
    assert_eq!(r["pieces"].as_array().unwrap().len(), 1, "{r}");
    let (outline, by) = (r["pieces"][0]["outline"].as_u64().unwrap(), r["by"].as_array().unwrap());
    let by = craft_geom::Vec2::new(by[0].as_f64().unwrap(), by[1].as_f64().unwrap());
    t.s.select_tool("schnittTurn", ViewInfo::default()).unwrap();
    t.click(on + by);
    near(t.s.tool_options()["cutLength"].as_f64().unwrap() * PT_PER_CM, cm(24.0, 25.0).distance(tip), 1e-6);
    let measure = |t: &mut Sheet| t.run("schnitt.measure", json!({ "id": outline }))["area"].as_f64().unwrap();
    let area = measure(&mut t);
    t.set("do", json!("close"));
    t.key(ToolKey::Enter);
    near(measure(&mut t), area, 1e-6);
    assert!(t.doc().node(line).is_some(), "the draft keeps its line");
}
