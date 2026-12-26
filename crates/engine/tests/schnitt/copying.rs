//! Copying a piece out by the lines that go around it: with the mouse, by command, and which lines come along.

use schnitt_kern::measure::{area, length, seams};
use vectorcraft_doc::{Document, NodeId, NodeKind};
use vectorcraft_tools::Overlay;
use vectorcraft_tools::schnitt::bridge::{self, Found, piece_of};

use super::*;

/// A page of 60 × 60 cm with these lines on it (cm), each a path of its own.
struct Page {
    s: Session,
    ids: Vec<NodeId>,
}

fn at(x: f64, y: f64) -> Point {
    Point::new(x * PT_PER_CM, y * PT_PER_CM)
}

fn page(lines: &[&[(f64, f64)]]) -> Page {
    let mut s = Session::new();
    s.execute("file.new", &json!({ "width": "60 cm", "height": "60 cm", "units": "Centimeters" })).unwrap();
    let mut page = Page { s, ids: vec![] };
    for l in lines {
        let d: Vec<String> = l.iter().map(|(x, y)| format!("{} {}", x * PT_PER_CM, y * PT_PER_CM)).collect();
        let r = page.s.execute("path.create", &json!({ "d": format!("M{}", d.join(" L")) })).unwrap();
        let id = r["id"].as_u64().or_else(|| r["ids"][0].as_u64()).unwrap();
        page.ids.push(NodeId(id));
    }
    page.s.select_tool("schnittCopy", ViewInfo::default()).unwrap();
    page
}

impl Page {
    fn doc(&self) -> Document {
        (*self.s.active().unwrap().doc).clone()
    }

    fn left(&mut self, x: f64, y: f64) -> Vec<UiRequest> {
        let p = at(x, y);
        let done = self.s.pointer(&PointerEvent::new(PointerKind::Down, p.x, p.y), ViewInfo::default()).unwrap();
        self.s.pointer(&PointerEvent::new(PointerKind::Up, p.x, p.y), ViewInfo::default()).unwrap();
        done
    }

    fn right(&mut self, x: f64, y: f64) {
        self.s.tool_secondary(at(x, y), Mods::default(), ViewInfo::default()).unwrap().unwrap();
    }

    fn picked(&self) -> u64 {
        self.s.tool_options()["picked"].as_u64().unwrap()
    }

    fn overlays(&mut self) -> Vec<Overlay> {
        self.s.overlays(ViewInfo::default())
    }

    fn tinted(&mut self) -> bool {
        self.overlays().iter().any(|o| matches!(o, Overlay::Tint { .. }))
    }

    /// Note the pieces that line `i` was drawn for.
    fn note(&mut self, i: usize, of: &str) {
        let id = self.ids[i];
        let doc = std::sync::Arc::make_mut(&mut self.s.doc_mut().unwrap().doc);
        bridge::set_data(doc.node_mut(id).unwrap(), bridge::OF, Some(of.into()));
    }

    fn copy(&mut self, p: Value) -> Found {
        let r = self.s.execute("schnitt.copyOut", &p).unwrap();
        self.piece(&r)
    }

    fn piece(&self, r: &Value) -> Found {
        piece_of(&self.doc(), NodeId(r["outline"].as_u64().unwrap())).unwrap()
    }
}

/// A frame whose lines cross and stick out, 20 × 30 cm inside, and a line across it.
const FRAME: [&[(f64, f64)]; 5] = [
    &[(3.0, 5.0), (27.0, 5.0)],
    &[(25.0, 2.0), (25.0, 40.0)],
    &[(28.0, 35.0), (2.0, 35.0)],
    &[(5.0, 38.0), (5.0, 1.0)],
    &[(1.0, 15.0), (30.0, 15.0)],
];

/// The outline on the last artboard.
fn copied(d: &Document) -> Found {
    let board = d.artboards.last().unwrap().rect;
    let all = bridge::outlines(d, None);
    let on = all.into_iter().find(|id| board.contains(d.node(*id).unwrap().geometric_bounds().unwrap().center()));
    piece_of(d, on.unwrap()).unwrap()
}

#[test]
fn the_left_button_begins_and_copies_and_the_right_one_picks() {
    let mut p = page(&FRAME);
    let before = p.doc();
    p.left(10.0, 5.0);
    assert_eq!(p.picked(), 1);
    p.right(25.0, 20.0);
    p.right(10.0, 35.0);
    // The line across is taken by mistake, and taken off again.
    p.right(12.0, 15.0);
    p.right(20.0, 15.0);
    assert_eq!(p.picked(), 3);
    // Not closed yet: nothing is copied, it is said why, and the open ends are marked.
    assert!(!p.tinted());
    let said = p.left(45.0, 50.0);
    assert!(said.iter().any(|r| matches!(r, UiRequest::Status(s) if s.starts_with("The outline is not closed yet"))), "{said:?}");
    assert_eq!((p.doc(), p.picked()), (before.clone(), 3));
    let marked = |o: &Overlay, x: f64, y: f64| matches!(o, Overlay::Path { path, .. } if craft_geom::kurbo::Shape::bounding_box(path).center().distance(at(x, y)) < 0.1);
    let shown = p.overlays();
    assert!([(3.0, 5.0), (2.0, 35.0)].iter().all(|(x, y)| shown.iter().any(|o| marked(o, *x, *y))), "{shown:?}");

    p.right(5.0, 20.0);
    assert!(p.tinted());
    let steps = p.s.active().unwrap().history.undo.len();
    p.left(45.0, 50.0);
    assert_eq!((p.picked(), p.s.active().unwrap().history.undo.len()), (0, steps + 1));
    let doc = p.doc();
    assert_eq!((doc.artboards.len(), doc.artboards[1].name.as_str()), (2, "Schritt 2"));
    let piece = copied(&doc);
    let mut long: Vec<f64> = seams(&piece.piece.outline).iter().map(|s| s.length).collect();
    long.sort_by(f64::total_cmp);
    assert!(long.iter().zip([20.0, 20.0, 30.0, 30.0]).all(|(a, b)| (a - b).abs() < 1e-6) && long.len() == 4, "{long:?}");
    // The line across it came along, as long as the piece is wide; the draft stays.
    assert_eq!(piece.piece.inner.len(), 1);
    assert!((length(&piece.piece.inner[0]) - 20.0).abs() < 1e-6);
    before.walk(|n| assert_eq!(doc.node(n.id).map(|m| m.path_data()), Some(n.path_data())));

    // Undone and picked anew, by the right button alone and with Enter; Escape clears.
    p.s.execute("edit.undo", &json!({})).unwrap();
    p.s.set_tool_option_cmd(&json!({ "tool": "schnittCopy", "key": "lines", "value": false })).unwrap();
    p.right(10.0, 5.0);
    p.s.tool_key(ToolKey::Escape, Mods::default(), ViewInfo::default()).unwrap();
    assert_eq!(p.picked(), 0);
    for (x, y) in [(5.0, 20.0), (25.0, 20.0), (10.0, 35.0), (12.0, 15.0)] {
        p.right(x, y);
    }
    p.s.tool_key(ToolKey::Enter, Mods::default(), ViewInfo::default()).unwrap();
    let piece = copied(&p.doc());
    assert!((area(&piece.piece.outline) - 400.0).abs() < 1e-6 && piece.piece.inner.is_empty());
}

#[test]
fn the_way_of_picking_is_remembered_and_whole_pieces_leave_the_menu_alone() {
    let mut p = page(&FRAME);
    p.left(10.0, 5.0);
    p.s.set_tool_option_cmd(&json!({ "tool": "schnittCopy", "key": "pick", "value": "whole" })).unwrap();
    assert_eq!(p.picked(), 0);
    assert!(p.s.tool_secondary(at(10.0, 5.0), Mods::default(), ViewInfo::default()).is_none());
    p.s.select_tool("selection", ViewInfo::default()).unwrap();
    p.s.select_tool("schnittCopy", ViewInfo::default()).unwrap();
    assert_eq!(p.s.tool_options()["pick"], "whole");
}

#[test]
fn a_finished_piece_is_picked_seam_by_seam() {
    // One closed path with a corner cut out, and a line drawn over it.
    let mut p = page(&[&[(5.0, 5.0), (25.0, 5.0), (25.0, 35.0), (5.0, 35.0), (5.0, 5.0)], &[(2.0, 20.0), (28.0, 20.0)]]);
    p.s.execute("path.create", &json!({ "d": format!("M{0} {0} L{1} {0} L{1} {1} L{0} {1} Z", 30.0 * PT_PER_CM, 50.0 * PT_PER_CM) })).unwrap();
    for (x, y) in [(10.0, 5.0), (25.0, 10.0), (5.0, 10.0), (10.0, 20.0)] {
        p.right(x, y);
    }
    assert_eq!(p.picked(), 4);
    p.left(10.0, 20.0);
    assert!((area(&copied(&p.doc()).piece.outline) - 300.0).abs() < 1e-6);
    // All edges of the closed one.
    let edges = [at(40.0, 30.0), at(50.0, 40.0), at(40.0, 50.0), at(30.0, 40.0)].map(|p| [p.x, p.y]);
    let piece = p.copy(json!({ "edges": edges }));
    assert!((area(&piece.piece.outline) - 400.0).abs() < 1e-6);
}

#[test]
fn lines_of_a_piece_beneath_stay_behind() {
    let mut p = page(&FRAME);
    // Two more lines on the same place: one for the front and one for the back.
    let mut more = page(&[FRAME[0], FRAME[1], FRAME[2], FRAME[3], FRAME[4], &[(5.0, 22.0), (25.0, 23.0)], &[(5.0, 28.0), (25.0, 27.0)]]);
    for (i, of) in ["vorn\nhinten", "vorn", "vorn", "vorn\nhinten", "vorn\nhinten", "vorn", "hinten"].iter().enumerate() {
        more.note(i, of);
    }
    let edges = [at(10.0, 5.0), at(25.0, 20.0), at(10.0, 35.0), at(5.0, 20.0)].map(|p| [p.x, p.y]);
    let heights = |f: &Found| {
        let top = f.piece.outline.nodes.iter().map(|n| n.p.y).fold(f64::MAX, f64::min);
        let mut all: Vec<f64> = f.piece.inner.iter().map(|l| (l.nodes[0].p.y - top + 5.0).round()).collect();
        all.sort_by(f64::total_cmp);
        all
    };
    let made = more.copy(json!({ "edges": edges }));
    assert_eq!(heights(&made), [15.0, 22.0]);
    // Without the tick only what was picked: here the line of the other piece, by hand.
    let by_hand: Vec<[f64; 2]> = edges.into_iter().chain([at(15.0, 27.5)].map(|p| [p.x, p.y])).collect();
    assert_eq!(heights(&more.copy(json!({ "edges": by_hand, "lines": false }))), [28.0]);
    // Lines without a note lie on any piece.
    assert_eq!(heights(&p.copy(json!({ "edges": edges }))), [15.0]);
    // What can't be copied is said, with the places, and nothing is made.
    let before = p.doc();
    let open = p.s.execute("schnitt.copyOut", &json!({ "edges": &edges[..3] })).unwrap_err().to_string();
    assert!(open.contains("not closed yet") && open.contains("pt"), "{open}");
    assert!(p.s.execute("schnitt.copyOut", &json!({ "edges": [[1.0, 1.0]] })).unwrap_err().to_string().contains("no line here"));
    assert!(p.s.execute("schnitt.copyOut", &json!({ "edges": edges, "whole": [edges[0]] })).is_err());
    assert_eq!(p.doc(), before);
}

#[test]
fn a_piece_that_the_draft_knows_keeps_its_name_darts_and_notches() {
    let text = super::pattern_with_piece();
    let mut s = Session::new();
    let r = s.execute("schnitt.insertBlock", &json!({ "data": text })).unwrap();
    let doc = s.active().unwrap().doc.clone();
    let taken = piece_of(&doc, NodeId(r["pieces"][0]["outline"].as_u64().unwrap())).unwrap();
    let by = doc.artboards[1].rect.origin() - doc.artboards[0].rect.origin();
    let outline = &taken.piece.outline;
    let edges: Vec<[f64; 2]> =
        seams(outline).iter().map(|seam| to_pt(schnitt_kern::measure::place_on(outline, seam, 0.4 * seam.length)) - by).map(|p| [p.x, p.y]).collect();
    for lines in [true, false] {
        let r = s.execute("schnitt.copyOut", &json!({ "edges": edges, "lines": lines })).unwrap();
        let doc: &Document = &s.active().unwrap().doc;
        let copy = piece_of(doc, NodeId(r["outline"].as_u64().unwrap())).unwrap();
        assert_eq!(bridge::name_of(doc, copy.outline), Some("Bahn"));
        // The drawn waist ends half a millimetre below the piece's: the copy is what is drawn.
        assert!((area(&copy.piece.outline) - area(outline)).abs() < 0.05 * 20.0, "{} {}", area(&copy.piece.outline), area(outline));
        let notches = |f: &Found, d: &Document| f.others.iter().filter(|(id, _)| bridge::is_notch(d.node(*id).unwrap())).count();
        assert_eq!(notches(&copy, doc), 1);
        assert_eq!(copy.lines.len(), if lines { taken.lines.len() } else { 1 }, "the pleat always, the hip line with the tick");
    }
}

/// Front and back trousers are finished pieces that lie on each other, each with its own lines on it.
#[test]
fn of_two_finished_pieces_on_each_other_only_the_lines_of_the_one_come_along() {
    let mut p = page(&[
        &[(10.0, 5.0), (25.0, 5.0), (25.0, 45.0), (10.0, 45.0)],
        &[(10.0, 20.0), (25.0, 20.0)],
        // Drawn on the front, but mostly beside it.
        &[(24.0, 30.0), (30.0, 31.0)],
        &[(8.0, 4.0), (28.0, 4.0), (28.0, 45.0), (8.0, 45.0)],
        &[(8.0, 12.0), (28.0, 13.0)],
        &[(27.0, 25.0), (33.0, 26.0)],
    ]);
    for i in [0, 3] {
        let id = p.ids[i];
        let doc = std::sync::Arc::make_mut(&mut p.s.doc_mut().unwrap().doc);
        let NodeKind::Path { path, .. } = &mut doc.node_mut(id).unwrap().kind else { unreachable!() };
        path.subpaths[0].closed = true;
    }
    for ids in [p.ids[..3].to_vec(), p.ids[3..].to_vec()] {
        let ids: Vec<u64> = ids.iter().map(|id| id.0).collect();
        p.s.execute("select.set", &json!({ "ids": ids })).unwrap();
        p.s.execute("object.group", &json!({})).unwrap();
    }
    // A line that is on neither lies on any.
    p.s.execute("select.none", &json!({})).unwrap();
    p.s.execute("path.create", &json!({ "d": format!("M{} {} L{} {}", 5.0 * PT_PER_CM, 40.0 * PT_PER_CM, 32.0 * PT_PER_CM, 40.0 * PT_PER_CM) }))
        .unwrap();
    p.s.select_tool("schnittCopy", ViewInfo::default()).unwrap();
    let mut heights = |edges: [Point; 4]| {
        let made = p.copy(json!({ "edges": edges.map(|p| [p.x, p.y]) }));
        let bottom = made.piece.outline.nodes.iter().map(|n| n.p.y).fold(f64::MIN, f64::max);
        let mut all: Vec<f64> = made.piece.inner.iter().map(|l| (45.0 + l.nodes[0].p.y - bottom).round()).collect();
        all.sort_by(f64::total_cmp);
        all
    };
    assert_eq!(heights([at(18.0, 5.0), at(25.0, 35.0), at(18.0, 45.0), at(10.0, 35.0)]), [20.0, 30.0, 40.0]);
    assert_eq!(heights([at(18.0, 4.0), at(28.0, 35.0), at(9.0, 45.0), at(8.0, 35.0)]), [12.0, 25.0, 40.0]);
}

/// Two pieces drawn on each other, as front and back trousers are: hems of different length on one line, side
/// seams close together, and a straight guide beside the curved side seam of the front one.
#[test]
fn of_lines_close_together_those_of_the_piece_begun_are_picked() {
    let mut p = page(&[
        &[(10.0, 5.0), (25.0, 5.0)],
        &[(25.0, 5.0), (25.0, 45.0)],
        &[(10.0, 5.0), (9.9, 25.0), (10.0, 45.0)],
        &[(10.0, 45.0), (25.0, 45.0)],
        &[(8.0, 45.0), (27.0, 45.0)],
        &[(27.0, 45.0), (25.1, 5.0)],
        &[(12.0, 5.0), (12.0, 20.0)],
        &[(14.0, 5.0), (14.0, 20.0)],
    ]);
    for (i, of) in ["Vorne", "Vorne", "Vorne", "Vorne", "Hinten", "Hinten", "Vorne", "Hinten"].iter().enumerate() {
        p.note(i, of);
    }
    p.left(18.0, 5.0);
    // Nearer to the other piece's side seam than to its own.
    p.right(25.13, 6.0);
    p.right(18.0, 45.0);
    p.right(9.9, 24.0);
    assert!(p.tinted());
    p.left(45.0, 50.0);
    let piece = copied(&p.doc());
    let height = 2.0 * 20.0_f64.hypot(0.1);
    let around: f64 = seams(&piece.piece.outline).iter().map(|s| s.length).sum();
    assert!((around - (15.0 + 40.0 + 15.0 + height)).abs() < 1e-6, "{around}");
    assert_eq!(piece.piece.inner.len(), 1, "only its own line comes along");

    // The longer hem can still be meant. The piece stays the one that all its edges run along.
    let mut hem = page(&[
        &[(10.0, 5.0), (25.0, 5.0), (25.0, 45.0)],
        &[(10.0, 5.0), (10.0, 45.0)],
        &[(8.0, 45.0), (27.0, 45.0)],
        &[(10.0, 45.0), (25.0, 45.0)],
        &[(14.0, 8.0), (14.0, 20.0)],
    ]);
    for (i, of) in ["Vorne", "Vorne", "Hinten", "Vorne", "Hinten"].iter().enumerate() {
        hem.note(i, of);
    }
    let edges = [at(18.0, 5.0), at(25.0, 20.0), at(10.0, 20.0), at(8.5, 45.0)].map(|p| [p.x, p.y]);
    let made = hem.copy(json!({ "edges": edges }));
    assert!((area(&made.piece.outline) - 600.0).abs() < 1e-6);
    assert!(made.piece.inner.is_empty(), "{:?}", made.piece.inner);
}
