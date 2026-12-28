//! Cutting along curves with the mouse: a drawn curve that is clicked, and the tool's own line that is bent.

use schnitt_kern::measure::length;

use super::*;

impl Sheet {
    fn legs(&self) -> Vec<f64> {
        let outline = vectorcraft_tools::schnitt::bridge::piece_of(&self.doc(), self.outline).unwrap().piece.outline;
        let at_tip = |s: &schnitt_kern::measure::Seam| s.start.distance(to_cm(self.tip)) < 1e-4 || s.end.distance(to_cm(self.tip)) < 1e-4;
        schnitt_kern::measure::seams(&outline).iter().filter(|s| at_tip(s)).map(|s| s.length).collect()
    }
}

#[test]
fn a_click_on_a_drawn_curve_cuts_along_it_and_both_legs_are_as_long_as_it() {
    let mut t = sheet();
    let area = t.area();
    let (a, b, c, d) = (t.armhole, cm(17.0, 23.0), cm(13.0, 27.0), t.tip);
    let drawn = format!("M{} {}C{} {} {} {} {} {}", a.x, a.y, b.x, b.y, c.x, c.y, d.x, d.y);
    let r = t.run("path.create", json!({ "d": drawn }));
    let line = r["id"].as_u64().or_else(|| r["ids"][0].as_u64()).unwrap();
    let path = t.doc();
    let long = length(&vectorcraft_tools::schnitt::bridge::first_line(path.node(NodeId(line)).unwrap()).unwrap());
    t.s.select_tool("schnittTurn", ViewInfo::default()).unwrap();
    let on = craft_geom::kurbo::ParamCurve::eval(&craft_geom::kurbo::CubicBez::new(a, b, c, d), 0.5);
    t.click(on);
    let o = t.s.tool_options();
    assert_eq!((&o["cut"], &o["bends"]), (&json!(true), &json!(false)), "{o}");
    near(o["cutLength"].as_f64().unwrap(), long, 1e-4);
    t.option("schnittTurn", "do", json!("close"));
    t.option("schnittTurn", "do", json!("done"));
    let legs = t.legs();
    assert_eq!(legs.len(), 2);
    legs.iter().for_each(|l| near(*l, long, 1e-4));
    near(t.area(), area, 1e-4);
    assert!(t.doc().node(NodeId(line)).is_none(), "the line is the dart's leg now");
}

#[test]
fn the_tools_own_line_bends_before_the_part_turns() {
    let mut t = sheet();
    t.s.select_tool("schnittTurn", ViewInfo::default()).unwrap();
    let (a, tip) = (t.armhole, t.tip);
    t.drag(&[a, a.lerp(tip, 0.5), tip], Mods::default());
    let straight = t.s.tool_options()["cutLength"].as_f64().unwrap();
    let steps = t.undo_steps();
    let middle = a.midpoint(tip);
    let to = middle + craft_geom::Vec2::new(0.0, 1.5 * PT_PER_CM);
    t.drag(&[middle, middle.lerp(to, 0.5), to], Mods::default());
    let o = t.s.tool_options();
    let long = o["cutLength"].as_f64().unwrap();
    assert!(long > straight + 0.1 && o["turned"] == false, "{o}");
    assert_eq!(t.undo_steps(), steps);
    t.option("schnittTurn", "do", json!("close"));
    assert_eq!(t.s.tool_options()["bends"], false);
    t.option("schnittTurn", "do", json!("done"));
    let legs = t.legs();
    assert_eq!(legs.len(), 2);
    legs.iter().for_each(|l| near(*l, long, 1e-4));
}
