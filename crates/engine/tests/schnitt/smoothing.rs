//! One rounded line in place of two: an armhole with a kink, and lines drawn on their own.

use super::*;
use craft_geom::kurbo::{ParamCurve, ParamCurveDeriv};
use schnitt_kern::Line;
use schnitt_kern::measure::{length, seams, segment_length};
use vectorcraft_tools::Overlay;
use vectorcraft_tools::schnitt::bridge::{line_of, piece_of};

const TOOL: &str = vectorcraft_tools::schnitt::smooth::ID;

/// Path data through places in cm; the letters stay.
fn d(parts: &[(&str, &[(f64, f64)])]) -> String {
    let at = |&(x, y): &(f64, f64)| format!("{} {}", cm(x, y).x, cm(x, y).y);
    parts.iter().map(|(letter, p)| format!("{letter}{}", p.iter().map(at).collect::<Vec<_>>().join(" "))).collect()
}

fn path(t: &mut Sheet, d: &str) -> NodeId {
    NodeId(t.run("path.create", json!({ "d": d }))["id"].as_u64().unwrap())
}

/// A front whose armhole bends by 15 degrees in the middle, at (16, 13).
fn front(t: &mut Sheet) -> NodeId {
    t.run("edit.undo", json!({}));
    let whole = d(&[
        ("M", &[(0.0, 40.0)]),
        ("L", &[(0.0, 8.0), (7.0, 0.0), (18.0, 4.0)]),
        ("C", &[(16.5, 8.0), (16.0, 10.0), (16.0, 13.0)]),
        ("C", &[(17.2, 17.5), (20.0, 21.0), (24.0, 22.0)]),
        ("L", &[(24.0, 40.0)]),
    ]);
    path(t, &format!("{whole}Z"))
}

fn outline(t: &Sheet, id: NodeId) -> Line {
    piece_of(&t.doc(), id).unwrap().piece.outline
}

fn open_line(t: &Sheet, id: NodeId) -> Line {
    line_of(&t.doc().node(id).unwrap().path_data().unwrap().subpaths[0])
}

/// The largest bend at a point inside the line (degrees).
fn kink(l: &Line) -> f64 {
    let along = |c: craft_geom::kurbo::CubicBez, t: f64| c.deriv().eval(t).to_vec2();
    let all: Vec<_> = l.iter_segments().collect();
    all.windows(2)
        .map(|w| (along(w[0], 1.0).cross(along(w[1], 0.0)) / along(w[0], 1.0).hypot() / along(w[1], 0.0).hypot()).asin().abs())
        .fold(0.0, f64::max)
        .to_degrees()
}

fn said(t: &mut Sheet) -> Vec<String> {
    let view = t.view();
    let text = |o| if let Overlay::Measure { text, .. } = o { Some(text) } else { None };
    t.s.overlays(view).into_iter().filter_map(text).collect()
}

#[test]
fn two_clicks_and_enter_round_the_armhole_and_the_allowance_follows() {
    let mut t = sheet();
    let id = front(&mut t);
    t.run("schnitt.allowance", json!({"id": id.0, "all": 1.0}));
    let old = outline(&t, id);
    t.s.select_tool(TOOL, ViewInfo::default()).unwrap();
    let steps = t.undo_steps();
    t.click(cm(16.2, 9.0));
    assert!(said(&mut t).is_empty());
    t.click(cm(19.5, 20.0));
    // The lengths before and after stand beside the new line, and the document is as it was.
    let o = t.s.tool_options();
    let (before, after) = (o["lengths"][0].as_f64().unwrap() + o["lengths"][1].as_f64().unwrap(), o["after"].as_f64().unwrap());
    assert_eq!(said(&mut t), [format!("Before: {before:.2} cm"), format!("After: {after:.2} cm")]);
    near(before, segment_length(&old, 3) + segment_length(&old, 4), 1e-6);
    assert_eq!((t.undo_steps(), outline(&t, id)), (steps, old.clone()));
    // Another roundness gives another line, still without a step in the history.
    t.option(TOOL, "roundness", json!(100));
    assert!((t.s.tool_options()["after"].as_f64().unwrap() - after).abs() > 1e-3);
    t.option(TOOL, "roundness", json!(50));
    t.key(ToolKey::Enter);
    assert_eq!(t.undo_steps(), steps + 1);
    let new = outline(&t, id);
    let all = seams(&new);
    assert!(new.closed && all.len() == seams(&old).len() - 1, "the armhole is one seam now");
    let armhole = all.iter().find(|s| (s.start - cm_of(18.0, 4.0)).hypot() < 1e-6 && (s.end - cm_of(24.0, 22.0)).hypot() < 1e-6);
    near(armhole.unwrap().length, after, 1e-6);
    assert_eq!(new.nodes.iter().filter(|n| old.nodes.iter().any(|o| (o.p - n.p).hypot() < 1e-9)).count(), old.nodes.len() - 1, "all others stay");
    // The allowance is drawn anew around it.
    let found = piece_of(&t.doc(), id).unwrap();
    let cut = open_line(&t, found.cutting.unwrap());
    let plan = schnitt_kern::allowance::keep::plan(&found.given.unwrap());
    assert!(schnitt_kern::allowance::check(&new, &plan.seams, &cut).is_empty());
    t.run("edit.undo", json!({}));
    assert_eq!(outline(&t, id), old);
}

/// In the document's places (cm on the page).
fn cm_of(x: f64, y: f64) -> Point {
    to_cm(cm(x, y))
}

#[test]
fn escape_lets_go_and_what_does_not_go_together_is_said() {
    let mut t = sheet();
    let id = front(&mut t);
    t.s.select_tool(TOOL, ViewInfo::default()).unwrap();
    let steps = t.undo_steps();
    t.click(cm(16.2, 9.0));
    t.click(cm(19.5, 20.0));
    t.key(ToolKey::Escape);
    assert_eq!((t.s.tool_options()["picked"].clone(), t.undo_steps()), (json!(0), steps));
    // The side seam and the centre front lie across the piece from each other.
    t.click(cm(24.0, 30.0));
    t.click(cm(0.0, 25.0));
    assert!(t.s.tool_said().unwrap().contains("back to back"), "{:?}", t.s.tool_said());
    // The first one stays: another second one can be clicked.
    assert_eq!(t.s.tool_options()["picked"], 1);
    let place = |x, y| [cm(x, y).x, cm(x, y).y];
    let bad = json!({"a": {"id": id.0, "at": place(24.0, 30.0)}, "b": {"id": id.0, "at": place(0.0, 25.0)}});
    assert!(t.s.execute("schnitt.smooth", &bad).is_err());
    let one = json!({"a": {"id": id.0, "at": place(16.0, 9.0)}, "b": {"id": id.0, "at": place(19.5, 20.0)}, "roundness": 101});
    assert!(t.s.execute("schnitt.smooth", &one).is_err());
    assert_eq!(t.undo_steps(), steps);
}

/// Two lines with a gap of 1 cm and a step: one line from outer end to outer end, one path fewer.
#[test]
fn two_lines_with_a_gap_become_one_path() {
    let mut t = sheet();
    t.run("edit.undo", json!({}));
    let a = path(&mut t, &d(&[("M", &[(2.0, 2.0)]), ("C", &[(4.0, 2.5), (7.0, 4.0), (9.0, 6.0)])]));
    // Drawn from its far end.
    let b = path(&mut t, &d(&[("M", &[(17.0, 16.0)]), ("C", &[(16.0, 13.0), (13.0, 9.0), (9.8, 6.6)])]));
    let (first, second) = (open_line(&t, a), open_line(&t, b));
    let p = |x, y| [cm(x, y).x, cm(x, y).y];
    let steps = t.undo_steps();
    let r = t.run("schnitt.smooth", json!({"a": {"id": a.0, "at": p(4.0, 2.7)}, "b": {"id": b.0, "at": p(16.0, 13.0)}}));
    assert_eq!((r["way"].clone(), t.undo_steps()), (json!("along"), steps + 1));
    assert!(t.doc().node(b).is_none());
    let one = open_line(&t, a);
    near(length(&one), r["length"].as_f64().unwrap(), 1e-6);
    near(r["was"][0].as_f64().unwrap() + r["was"][1].as_f64().unwrap(), length(&first) + length(&second), 1e-6);
    let ends = [one.nodes[0].p, one.nodes.last().unwrap().p];
    for end in [first.nodes[0].p, second.nodes[0].p] {
        assert!(ends.iter().any(|e| (*e - end).hypot() < 1e-6), "{end:?} {ends:?}");
    }
    assert!(kink(&one) < 0.01 && one.segments() <= 3, "{} {}", kink(&one), one.segments());
}

/// Two lines beside each other, drawn in opposite directions: the middle one, chosen in the tool.
#[test]
fn of_two_lines_beside_each_other_the_middle_stays() {
    let mut t = sheet();
    t.run("edit.undo", json!({}));
    let a = path(&mut t, &d(&[("M", &[(2.0, 5.0)]), ("L", &[(22.0, 5.0)])]));
    let b = path(&mut t, &d(&[("M", &[(22.0, 8.0)]), ("L", &[(2.0, 7.0)])]));
    t.s.select_tool(TOOL, ViewInfo::default()).unwrap();
    t.click(cm(10.0, 5.0));
    t.click(cm(10.0, 7.4));
    assert_eq!(t.s.tool_options()["found"], "between");
    let texts = said(&mut t);
    let before = format!("Before: {:.2} cm", 20.0_f64.hypot(1.0));
    assert_eq!(texts, ["Before: 20.00 cm", before.as_str(), format!("After: {:.2} cm", 20.0_f64.hypot(0.5)).as_str()]);
    let steps = t.undo_steps();
    t.option(TOOL, "do", json!("apply"));
    assert_eq!(t.undo_steps(), steps + 1);
    assert!(t.doc().node(b).is_none());
    let mid = open_line(&t, a);
    for (x, y) in [(2.0, 6.0), (12.0, 6.25), (22.0, 6.5)] {
        assert!(mid.nearest(cm_of(x, y)).unwrap().distance < TENTH, "{x} {y}");
    }
    near(length(&mid), 20.0_f64.hypot(0.5), TENTH);
}

/// A dashed construction line that runs along the armhole, nearer to the click than the edge is.
#[test]
fn the_edge_of_a_piece_comes_before_a_construction_line_beside_it() {
    let mut t = sheet();
    let id = front(&mut t);
    let beside = path(&mut t, &d(&[("M", &[(16.15, 6.0)]), ("L", &[(16.15, 13.0)])]));
    t.run("select.set", json!({ "ids": [beside.0] }));
    t.run("stroke.set", json!({ "dash": [4.0, 4.0] }));
    t.s.select_tool(TOOL, ViewInfo::default()).unwrap();
    t.click(cm(16.15, 11.0));
    t.click(cm(19.5, 20.0));
    assert_eq!(t.s.tool_options()["found"], "along", "{:?}", t.s.tool_said());
    let kinked = kink(&outline(&t, id));
    t.key(ToolKey::Enter);
    let now = outline(&t, id);
    assert!(now.closed && kinked > 10.0 && now.nodes.len() == 7, "{now:?}");
    assert!(t.doc().node(beside).is_some());
}
