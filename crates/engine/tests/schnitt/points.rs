//! Points that divide a line and points that only shape it: set, changed and dragged with the mouse, and what
//! Direct Selection and the other tools make of them.

use schnitt_kern::Line;
use schnitt_kern::measure::{length, seams};
use vectorcraft_doc::Document;
use vectorcraft_tools::schnitt::bridge::{piece_of, tells_points};

use super::*;

/// 40 × 60 cm, with a right side that bulges out in one curve of two segments.
const PIECE: &str = "M 0 0 L 40 0 C 42 10 44 20 44 30 C 44 40 42 50 40 60 L 0 60 Z";

struct Page {
    s: Session,
    id: NodeId,
}

fn at(x: f64, y: f64) -> Point {
    Point::new((x + 5.0) * PT_PER_CM, (y + 5.0) * PT_PER_CM)
}

fn page(tool: &str) -> Page {
    let mut s = Session::new();
    s.execute("file.new", &json!({ "width": "60 cm", "height": "80 cm", "units": "Centimeters" })).unwrap();
    let mut n = 0;
    let of = |t: &str| {
        t.parse::<f64>().map_or_else(
            |_| t.to_owned(),
            |v| {
                n += 1;
                ((v + 5.0) * PT_PER_CM).to_string()
            },
        )
    };
    let d: Vec<String> = PIECE.split(' ').map(of).collect();
    let r = s.execute("path.create", &json!({ "d": d.join(" ") })).unwrap();
    let id = NodeId(r["id"].as_u64().or_else(|| r["ids"][0].as_u64()).unwrap());
    s.execute("select.none", &json!({})).unwrap();
    s.select_tool(tool, ViewInfo::default()).unwrap();
    Page { s, id }
}

impl Page {
    fn doc(&self) -> Document {
        (*self.s.active().unwrap().doc).clone()
    }

    fn line(&self) -> Line {
        piece_of(&self.doc(), self.id).unwrap().piece.outline
    }

    fn event(&mut self, kind: PointerKind, p: Point) {
        self.s.pointer(&PointerEvent::new(kind, p.x, p.y), ViewInfo::default()).unwrap();
    }

    fn click(&mut self, p: Point) {
        self.event(PointerKind::Move, p);
        self.event(PointerKind::Down, p);
        self.event(PointerKind::Up, p);
    }

    fn enter(&mut self) {
        self.s.tool_key(ToolKey::Enter, Mods::default(), ViewInfo::default()).unwrap();
    }

    /// A point of the line at `to`, measured from `from`.
    fn set(&mut self, from: Point, to: Point) {
        self.click(from);
        self.click(to);
        self.enter();
    }

    fn drag(&mut self, from: Point, to: Point) {
        self.event(PointerKind::Move, from);
        self.event(PointerKind::Down, from);
        for k in 1..=4 {
            self.event(PointerKind::Drag, from.lerp(to, f64::from(k) / 4.0));
        }
        self.event(PointerKind::Up, to);
    }

    fn right(&mut self, p: Point) -> bool {
        self.s.tool_secondary(p, Mods::default(), ViewInfo::default()).map(|r| r.unwrap()).is_some()
    }

    fn lengths(&self) -> Vec<f64> {
        seams(&self.line()).iter().map(|s| (s.length * 1000.0).round() / 1000.0).collect()
    }
}

#[test]
fn a_point_goes_the_typed_distance_from_the_first_click_past_a_corner() {
    let mut t = page("schnittPoint");
    let (whole, area) = (length(&t.line()), schnitt_kern::measure::area(&t.line()));
    t.click(at(30.0, 0.0));
    assert_eq!(t.s.tool_options()["step"], "at");
    // On the curved side, round the corner that is 10 cm away.
    t.click(at(42.6, 14.0));
    assert_eq!(t.s.tool_options()["step"], "distance");
    assert_eq!(t.lengths().len(), 4, "nothing is set before Enter");
    t.s.tool_text("17,5", ViewInfo::default()).unwrap();
    t.enter();
    let all = t.lengths();
    assert_eq!(all.len(), 5);
    assert_eq!(all[1], 7.5);
    assert!((length(&t.line()) - whole).abs() < 1e-6 && (schnitt_kern::measure::area(&t.line()) - area).abs() < 1e-5);
    // Without a typed distance it goes where the second click was; Escape sets nothing.
    t.set(at(0.0, 0.0), at(10.0, 0.0));
    assert_eq!(t.lengths()[..2], [10.0, 30.0]);
    t.click(at(0.0, 60.0));
    t.click(at(20.0, 60.0));
    t.s.tool_key(ToolKey::Escape, Mods::default(), ViewInfo::default()).unwrap();
    assert_eq!(t.s.tool_options()["step"], "from");
    assert_eq!(t.lengths().len(), 6);
    t.s.execute("edit.undo", &json!({})).unwrap();
    t.s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(t.lengths().len(), 4);
}

#[test]
fn a_free_point_a_crossing_and_the_end_of_another_line_become_points_of_the_line() {
    let mut t = page("schnittPoint");
    let old = t.line();
    let cm = |v: f64| (v + 5.0) * PT_PER_CM;
    // One line crosses the upper edge at 8 cm, another one ends on it at 20 cm and one 0.5 mm beside it at 30 cm.
    for (a, b) in [((8.0, -4.0), (8.0, 6.0)), ((20.0, 0.0), (24.0, 9.0)), ((30.0, 0.05), (31.0, 9.0))] {
        let d = format!("M {} {} L {} {}", cm(a.0), cm(a.1), cm(b.0), cm(b.1));
        t.s.execute("path.create", &json!({ "d": d })).unwrap();
    }
    t.s.execute("select.none", &json!({})).unwrap();
    for (k, x) in [8.0, 20.0, 30.0].into_iter().enumerate() {
        // The pointer is a little beside it.
        t.click(at(x + 0.1, 0.05));
        t.s.tool_key(ToolKey::Escape, Mods::default(), ViewInfo::default()).unwrap();
        let line = t.line();
        assert_eq!(seams(&line).len(), 5 + k);
        assert!(line.nodes.iter().any(|n| n.p.distance(Point::new(x + 5.0, 5.0)) < 1e-6), "{x}: {:?}", line.nodes);
    }
    assert!((length(&t.line()) - length(&old)).abs() < 1e-6);
}

#[test]
fn a_right_click_changes_the_kind_of_a_point_but_not_of_a_corner() {
    let mut t = page("schnittPoint");
    assert!(!t.right(at(20.0, 30.0)), "the canvas menu opens where there is no point");
    assert!(t.right(at(44.0, 30.0)));
    assert_eq!(t.lengths().len(), 5);
    assert!(t.right(at(44.0, 30.0)));
    assert_eq!(t.lengths().len(), 4);
    let before = t.doc();
    assert!(t.right(at(0.0, 0.0)));
    assert_eq!(t.doc(), before);
}

#[test]
fn the_curve_tool_bends_a_line_smoothly_and_leaves_its_corners() {
    let mut t = page("schnittCurve");
    let old = t.line();
    t.drag(at(44.0, 30.0), at(46.0, 32.0));
    let new = t.line();
    assert_eq!(seams(&new).len(), 4);
    assert!(new.nodes[2].p.distance(Point::new(51.0, 37.0)) < 1e-6);
    for i in [0, 1, 3, 4] {
        assert_eq!(new.nodes[i], old.nodes[i]);
    }
    // Its handle, too; the other one turns along.
    let h = new.nodes[2].h_out;
    t.drag(at(h.x - 5.0, h.y - 5.0), at(h.x - 7.0, h.y - 5.0));
    let turned = t.line();
    assert_eq!(seams(&turned).len(), 4);
    assert!(turned.nodes[2].h_in.x > new.nodes[2].h_in.x);
    // A corner does not move.
    t.drag(at(0.0, 0.0), at(3.0, 3.0));
    assert_eq!(t.line().nodes[0], old.nodes[0]);
}

#[test]
fn direct_selection_leaves_shaping_points_alone_and_moves_dividing_ones() {
    let mut t = page("schnittPoint");
    // From now on the anchors tell which points divide.
    t.set(at(0.0, 0.0), at(10.0, 0.0));
    assert!(tells_points(t.doc().node(t.id).unwrap()));
    t.s.select_tool("directSelection", ViewInfo::default()).unwrap();
    let old = t.line();
    // The point that was set moves alone.
    t.drag(at(10.0, 0.0), at(10.0, -2.0));
    let new = t.line();
    assert!((new.nodes[1].p.y - 3.0).abs() < 1e-6, "{:?}", new.nodes[1]);
    assert_eq!(new.nodes[3], old.nodes[3]);
    // A press on the point that shapes the side takes the whole side from corner to corner, and keeps its shape.
    let side = seams(&new)[2].length;
    t.click(at(20.0, 70.0));
    t.drag(at(44.0, 30.0), at(47.0, 30.0));
    let far = t.line();
    assert!((far.nodes[3].p.x - new.nodes[3].p.x - 3.0).abs() < 1e-6, "{:?}", far.nodes);
    assert!((far.nodes[2].p.x - new.nodes[2].p.x - 3.0).abs() < 1e-6);
    assert!((seams(&far)[2].length - side).abs() < 1e-6);
    // So does a marquee around both corners.
    t.click(at(20.0, 70.0));
    t.drag(at(39.0, -3.0), at(54.0, 64.0));
    t.drag(at(43.0, 0.0), at(40.0, 0.0));
    assert!((seams(&t.line())[2].length - side).abs() < 1e-6);
}

#[test]
fn seam_allowances_and_the_other_tools_know_the_point() {
    let mut t = page("schnittPoint");
    t.s.execute("schnitt.allowance", &json!({ "id": t.id.0, "all": 1.5 })).unwrap();
    let cut = |t: &Page| {
        let d = t.doc();
        length(&vectorcraft_tools::schnitt::bridge::first_line(d.node(piece_of(&d, t.id).unwrap().cutting.unwrap()).unwrap()).unwrap())
    };
    let before = cut(&t);
    t.set(at(40.0, 0.0), at(44.0, 30.0));
    let found = piece_of(&t.doc(), t.id).unwrap();
    assert_eq!(found.given.unwrap().iter().map(|g| g.width).collect::<Vec<_>>(), vec![1.5; 5]);
    assert!((cut(&t) - before).abs() < 1e-4, "{} {before}", cut(&t));
    let measured = t.s.execute("schnitt.measure", &json!({ "id": t.id.0 })).unwrap();
    assert_eq!(measured["seams"].as_array().unwrap().len(), 5);
}

/// Where two lines meet in a flat angle, or a point lies on a straight one, older drawings have a corner anchor. It
/// divided nothing and does not begin to.
#[test]
fn flat_points_of_older_drawings_divide_nothing() {
    let mut s = Session::new();
    s.execute("file.new", &json!({ "width": "60 cm", "height": "80 cm" })).unwrap();
    let r = s.execute("path.create", &json!({ "d": "M 0 0 L 100 0 L 200 0 L 200 200 L 0 200 Z" })).unwrap();
    let id = NodeId(r["id"].as_u64().or_else(|| r["ids"][0].as_u64()).unwrap());
    let count = |s: &Session| seams(&piece_of(&s.active().unwrap().doc, id).unwrap().piece.outline).len();
    assert_eq!(count(&s), 4);
    s.execute("schnitt.point", &json!({ "id": id.0, "at": [200, 0] })).unwrap_err();
    s.execute("schnitt.point", &json!({ "id": id.0, "at": [200, 50], "distance": 1.0, "from": [200, 0] })).unwrap();
    assert_eq!(count(&s), 5);
}
