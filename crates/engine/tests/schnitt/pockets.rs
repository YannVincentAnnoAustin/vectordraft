use super::dividing::lie_apart;
use super::*;
use schnitt_kern::pocket::{Field, Kind, Tick};
use vectorcraft_tools::schnitt::bridge::{Found, is_grain, is_notch, outlines, piece_of};

const TOOL: &str = "schnittPocket";
const COMMAND: &str = "schnitt.pocket";
/// The corner between waist and side seam of the invented pieces.
const SKIRT_CORNER: (f64, f64) = (21.0, 0.0);
const TROUSER_CORNER: (f64, f64) = (23.0, 0.0);

fn closed(t: &mut Sheet, d: &str) -> NodeId {
    let mut out = String::new();
    for part in d.split_inclusive(['M', 'L', 'C', 'Z', ' ']) {
        let (text, end) = part.split_at(part.len() - 1);
        if let Some((x, y)) = text.split_once(',') {
            let p = cm(x.parse().unwrap(), y.parse().unwrap());
            out += &format!("{} {}", p.x, p.y);
        }
        out += end;
    }
    NodeId(t.run("path.create", json!({ "d": out }))["id"].as_u64().unwrap())
}

/// Half a skirt front with a hip line, alone on its sheet: the centre front at the left.
fn skirt() -> (Sheet, NodeId) {
    let mut t = sheet();
    t.run("edit.undo", json!({}));
    let id = closed(&mut t, "M0,1 L21,0 C22.5,6 24,13 24,19 L24,54 L0,54 Z");
    let line = t.line(&[(0.0, 19.0), (24.0, 19.0)]);
    let low = t.line(&[(17.0, 4.0), (22.0, 4.0)]);
    t.run("object.group", json!({ "ids": [id.0, line, low] }));
    t.run("select.none", json!({}));
    (t, id)
}

/// Half a trouser front with its crotch at the left.
fn trousers() -> (Sheet, NodeId) {
    let mut t = sheet();
    t.run("edit.undo", json!({}));
    let id = closed(&mut t, "M2,0.5 L23,0 C24.5,7 25.5,13 25.5,18 C25.5,24 22,50 22,50 L4,50 L-4,27 C0.5,26.5 0.9,23 1,18 C1.2,14 2,0.5 2,0.5 Z");
    t.run("select.none", json!({}));
    (t, id)
}

fn at(p: (f64, f64)) -> Value {
    json!([cm(p.0, p.1).x, cm(p.0, p.1).y])
}

/// The sheet with a piece for `kind`, and what its command needs.
fn place(kind: Kind) -> (Sheet, NodeId, Value) {
    let (mut t, id) = if matches!(kind, Kind::Trousers | Kind::Jeans) { trousers() } else { skirt() };
    let mut p = json!({ "id": id.0, "kind": kind.key() });
    if kind.is_drawn() {
        (p["start"], p["along"]) = (at((5.0, 8.0)), json!([4, 1]));
    } else if kind == Kind::InSeam {
        p["seam"] = json!(t.seam(id.0, cm(22.5, 27.0)).0);
    } else {
        p["corner"] = at(if kind == Kind::Trousers || kind == Kind::Jeans { TROUSER_CORNER } else { SKIRT_CORNER });
    }
    (t, id, p)
}

fn found(t: &Sheet, id: NodeId) -> Found {
    piece_of(&t.doc(), id).unwrap()
}

/// The outline of the piece that `r` calls `name`.
fn part(r: &Value, name: &str) -> NodeId {
    let all = r["pieces"].as_array().unwrap();
    NodeId(all.iter().find(|p| p["name"] == name).unwrap_or(&Value::Null)["outline"].as_u64().unwrap())
}

fn seams_of(t: &mut Sheet, id: NodeId) -> Vec<f64> {
    let all = t.run("schnitt.measure", json!({ "id": id.0 }))["seams"].clone();
    all.as_array().unwrap().iter().map(|s| s["length"].as_f64().unwrap()).collect()
}

fn has(all: &[f64], cm: f64) -> bool {
    all.iter().any(|v| (v - cm).abs() < 1e-3)
}

/// What the kinds are cut from, by the names the pieces have in the document.
#[test]
fn every_kind_of_pocket_is_drawn_with_its_pieces_in_one_step() {
    let names: [&[&str]; 10] = [
        &["Taschenbeutel", "Paspelstreifen"],
        &["Taschenbeutel", "Leiste"],
        &["Taschenbeutel", "Klappe"],
        &["Kleiner Taschenbeutel", "Großer Taschenbeutel"],
        &["Kleiner Taschenbeutel", "Großer Taschenbeutel", "Stoffbeleg"],
        &["Eingriffbeleg", "Kleiner Taschenbeutel", "Großer Taschenbeutel"],
        &["Eingriffbeleg", "Kleiner Taschenbeutel", "Großer Taschenbeutel"],
        &["Eingriffbeleg", "Kleiner Taschenbeutel", "Großer Taschenbeutel", "Stoffbeleg", "Münztasche"],
        &["Aufgesetzte Tasche"],
        &["Taschenbeutel vorne", "Taschenbeutel hinten", "Eingriffbeleg"],
    ];
    for (kind, names) in Kind::ALL.into_iter().zip(names) {
        let (mut t, id, p) = place(kind);
        let (before, steps) = (t.doc(), t.undo_steps());
        let r = t.run(COMMAND, p);
        assert_eq!(t.undo_steps(), steps + 1, "{kind:?}");
        assert!(r.get("warning").is_none(), "{kind:?}: {r}");
        let made: Vec<&str> = r["pieces"].as_array().unwrap().iter().map(|p| p["name"].as_str().unwrap()).collect();
        assert_eq!(made, names, "{kind:?}");
        // Each is a piece on its own with a grain line, free beside the others.
        let d = t.doc();
        assert_eq!(outlines(&d, None).len(), names.len() + 1, "{kind:?}");
        for p in r["pieces"].as_array().unwrap() {
            let own = found(&t, NodeId(p["outline"].as_u64().unwrap()));
            assert_eq!(own.outline.0, p["outline"].as_u64().unwrap());
            assert_eq!(own.others.iter().filter(|(id, _)| is_grain(d.node(*id).unwrap())).count(), 1, "{kind:?} {p}");
        }
        lie_apart(&t, 0.4);
        // Any of them takes an allowance.
        let last = r["pieces"].as_array().unwrap().last().unwrap()["outline"].clone();
        assert!(t.run("schnitt.allowance", json!({ "id": last, "all": 1 }))["id"].is_u64(), "{kind:?}");
        t.run("edit.undo", json!({}));
        t.run("edit.undo", json!({}));
        assert_eq!(t.doc(), before, "{kind:?}");
        assert!(piece_of(&t.doc(), id).is_some());
    }
}

/// The corner comes off the front, and what is sewn to the opening is as long as the opening.
#[test]
fn an_opening_at_the_front_fits_its_bags_and_its_facing() {
    let (mut t, id) = skirt();
    let (waist, _) = t.seam(id.0, cm(10.0, 0.5));
    t.run("schnitt.allowance", json!({ "id": id.0, "all": 1, "seams": [{ "seam": waist, "width": 1.5 }] }));
    // A notch in the corner, and one farther down.
    for p in [(22.3, 5.0), (24.0, 40.0)] {
        t.run("schnitt.mark", json!({ "id": id.0, "kind": "notch", "at": at(p) }));
    }
    let (area, was) = (t.area_of(&json!(id.0)), seams_of(&mut t, id));
    let r = t.run(COMMAND, json!({ "id": id.0, "kind": "round", "corner": at(SKIRT_CORNER), "waist": 9, "side": 13 }));
    let open = r["opening"].as_f64().unwrap();
    let front = seams_of(&mut t, id);
    let [small, large, facing] = ["Kleiner Taschenbeutel", "Großer Taschenbeutel", "Eingriffbeleg"].map(|n| part(&r, n));
    for all in [&front, &seams_of(&mut t, small), &seams_of(&mut t, facing)] {
        assert!(has(all, open), "{all:?} without {open}");
    }
    assert!(has(&front, was[0] - 9.0) && has(&front, was[1] - 13.0), "{front:?} of {was:?}");
    let on_large = seams_of(&mut t, large);
    assert!(has(&on_large, 9.0 + 2.5) && has(&on_large, 13.0 + 3.5), "{on_large:?}");
    let corner = t.area_of(&json!(large.0)) - t.area_of(&json!(small.0));
    near(t.area_of(&json!(id.0)) + corner, area, 1e-6);
    // The waist keeps its allowance, and the piece its cutting line.
    let f = found(&t, id);
    assert!(f.cutting.is_some());
    let widths: Vec<(f64, f64)> = f.given.unwrap().iter().map(|g| (g.length, g.width)).collect();
    assert!(widths.iter().any(|(l, w)| (l - (was[0] - 9.0)).abs() < 1e-3 && *w == 1.5), "{widths:?}");
    // The notch in the corner went with it.
    let d = t.doc();
    let notches = |id: NodeId| found(&t, id).others.iter().filter(|(n, _)| is_notch(d.node(*n).unwrap())).count();
    assert_eq!([notches(id), notches(large)], [1, 1]);
    // The hip line is as it was, and the short line in the corner went.
    let lines: Vec<f64> = found(&t, id).piece.inner.iter().filter(|l| !l.closed).map(schnitt_kern::measure::length).collect();
    assert!(has(&lines, 24.0) && !has(&lines, 5.0), "{lines:?}");
}

#[test]
fn places_on_waist_and_side_seam_tell_how_far_the_opening_goes() {
    let (mut t, id) = skirt();
    // On the straight waist, 7 cm of it from the corner.
    let slope = 7.0 / 1f64.hypot(21.0);
    let start = (21.0 - 21.0 * slope, slope);
    let r = t.run(COMMAND, json!({ "id": id.0, "kind": "slant", "start": at(start), "end": at((23.9, 17.0)) }));
    let was = 1f64.hypot(21.0);
    assert!(has(&seams_of(&mut t, id), was - 7.0));
    near(r["opening"].as_f64().unwrap(), (start.0 - 23.9).hypot(start.1 - 17.0), 0.05);
    // What is typed counts more than the place.
    t.run("edit.undo", json!({}));
    t.run(COMMAND, json!({ "id": id.0, "kind": "slant", "start": at(start), "end": at((23.9, 17.0)), "waist": 4 }));
    assert!(has(&seams_of(&mut t, id), was - 4.0));
}

#[test]
fn a_bag_hangs_along_the_grain_of_its_piece() {
    let (mut t, id) = skirt();
    t.run("schnitt.mark", json!({ "id": id.0, "kind": "grain", "at": at((12.0, 35.0)), "along": [1, 4] }));
    let r = t.run(COMMAND, json!({ "id": id.0, "kind": "flap", "start": at((6.0, 8.0)), "along": [1, 0], "length": 9, "depth": 12 }));
    let outline = found(&t, part(&r, "Taschenbeutel")).piece.outline;
    let ways = outline.iter_segments().filter(|c| c.p1 == c.p0 && c.p2 == c.p3).map(|c| c.p3 - c.p0);
    let side = ways.max_by(|a, b| a.y.abs().total_cmp(&b.y.abs())).unwrap();
    near(side.x / side.y, 0.25, 1e-6);
}

#[test]
fn what_a_kind_does_not_have_or_cannot_do_is_an_error() {
    let refused = |kind: Kind, more: Value, why: &str| {
        let (mut t, _, mut p) = place(kind);
        p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let before = t.doc();
        let e = t.s.execute(COMMAND, &p).unwrap_err().to_string();
        assert!(e.contains(why), "{e}");
        assert_eq!(t.doc(), before);
    };
    refused(Kind::Flap, json!({ "coinWidth": 7 }), "`coinWidth` does not belong");
    refused(Kind::Welt, json!({ "smallBag": true }), "`smallBag` does not belong");
    refused(Kind::Slant, json!({ "waist": 70 }), "`waist` must be from");
    refused(Kind::Slant, json!({ "waist": 30 }), "too short");
    refused(Kind::Welt, json!({ "length": 0 }), "larger than 0");
    refused(Kind::Slant, json!({ "corner": at((12.0, 20.0)) }), "Click the waist first");
    refused(Kind::InSeam, json!({ "seam": 99 }), "`seam`");
    refused(Kind::Welt, json!({ "kind": "pouch" }), "\"inSeam\"");
}

/// The description of the command names every kind, measure and part.
#[test]
fn the_command_tells_all_it_takes() {
    let spec = cmd::find_command(COMMAND).unwrap();
    for kind in Kind::ALL {
        assert!(spec.params.contains(&format!("\"{}\"", kind.key())), "{kind:?}");
    }
    for key in Field::ALL.map(Field::key).into_iter().chain(Tick::ALL.map(Tick::key)) {
        assert!([' ', '('].iter().any(|c| spec.params.contains(&format!("{c}{key}?"))), "{key}");
    }
}

#[test]
fn the_tool_goes_from_the_waist_to_the_side_seam_and_draws_with_enter() {
    let (mut t, id) = skirt();
    let was = seams_of(&mut t, id);
    t.s.select_tool(TOOL, ViewInfo::default()).unwrap();
    t.option_values(TOOL, json!({ "kind": "slant", "depth": 26 }));
    let steps = t.undo_steps();
    t.click(cm(15.0, 6.0 / 21.0));
    let o = t.s.tool_options();
    assert_eq!([&o["first"], &o["placed"]], [true, false]);
    // On the way to the side seam the pocket is shown.
    t.event(PointerKind::Move, cm(23.7, 14.0), Mods::default());
    let view = t.view();
    assert!(t.s.overlays(view).len() > 5);
    t.click(cm(23.7, 14.0));
    t.overlays();
    let o = t.s.tool_options();
    assert_eq!([&o["first"], &o["placed"]], [false, true]);
    near(o["waist"].as_f64().unwrap(), 6.0, 0.051);
    near(o["side"].as_f64().unwrap(), 14.3, 0.3);
    assert_eq!(o["depth"], 26.0);
    assert_eq!(t.undo_steps(), steps);
    // A typed distance moves the opening, and so does its end at the side seam.
    let short = t.option(TOOL, "waist", json!(5.0))["opening"].as_f64().unwrap();
    assert!(short < o["opening"].as_f64().unwrap());
    let side = o["side"].as_f64().unwrap();
    t.drag(&[cm(23.7, 14.0), cm(24.0, 18.0), cm(24.4, 20.0)], Mods::default());
    t.overlays();
    let o = t.s.tool_options();
    assert!(o["side"].as_f64().unwrap() > side + 4.0, "{o}");
    let open = o["opening"].as_f64().unwrap();
    t.key(ToolKey::Enter);
    assert_eq!(t.undo_steps(), steps + 1);
    let now = seams_of(&mut t, id);
    assert!(has(&now, was[0] - 5.0) && has(&now, was[1] - o["side"].as_f64().unwrap()), "{now:?}");
    assert!(outlines(&t.doc(), None).len() == 3 && open > short);
    t.overlays();
    assert_eq!(t.s.tool_options()["placed"], false);
}

#[test]
fn a_drag_does_the_same_and_the_corner_takes_the_typed_distances() {
    let (mut t, id) = skirt();
    t.s.select_tool(TOOL, ViewInfo::default()).unwrap();
    t.option_values(TOOL, json!({ "kind": "round", "waist": 8, "side": 12 }));
    t.click(cm(21.0, 0.0));
    let o = t.option(TOOL, "facingWidth", json!(3));
    assert_eq!([&o["placed"], &o["waist"], &o["side"]], [&json!(true), &json!(8.0), &json!(12.0)]);
    t.key(ToolKey::Escape);
    t.overlays();
    assert_eq!(t.s.tool_options()["placed"], false);
    // From the side seam up to the waist it is the same pocket.
    for points in [[cm(15.0, 6.0 / 21.0), cm(20.0, 6.0), cm(23.7, 14.0)], [cm(23.7, 14.0), cm(20.0, 6.0), cm(15.0, 6.0 / 21.0)]] {
        t.drag(&points, Mods::default());
        t.overlays();
        let o = t.s.tool_options();
        assert_eq!(o["placed"], true);
        near(o["waist"].as_f64().unwrap(), 6.0, 0.051);
        t.key(ToolKey::Escape);
    }
    assert_eq!(outlines(&t.doc(), None), [id]);
}

#[test]
fn each_kind_keeps_its_own_measures() {
    let (mut t, id) = skirt();
    t.s.select_tool(TOOL, ViewInfo::default()).unwrap();
    // A measure set together with the kind is that kind's.
    t.option_values(TOOL, json!({ "depth": 11, "kind": "flap" }));
    assert_eq!(t.s.tool_options()["depth"], 11.0);
    let o = t.option(TOOL, "kind", json!("welt"));
    assert_eq!(o["depth"], 16.0);
    // What isn't ticked has no measures.
    assert!(o.get("flapHeight").is_none());
    assert!(t.option(TOOL, "flap", json!(true))["flapHeight"].is_number());
    assert_eq!(t.option(TOOL, "kind", json!("flap"))["depth"], 11.0);
    let e = t.s.set_tool_option_cmd(&json!({ "tool": TOOL, "values": { "coinWidth": 5 } })).unwrap_err();
    assert!(e.contains("does not belong"), "{e}");
    // From one opening at the front to another the place stays.
    t.option(TOOL, "kind", json!("slant"));
    t.click(cm(21.0, 0.0));
    t.option(TOOL, "waist", json!(9));
    let o = t.option(TOOL, "kind", json!("round"));
    assert_eq!([&o["placed"], &o["waist"]], [&json!(true), &json!(9.0)]);
    assert_eq!(t.option(TOOL, "kind", json!("patch"))["placed"], false);
    assert_eq!(outlines(&t.doc(), None), [id]);
}

#[test]
fn a_pocket_in_the_seam_is_placed_by_a_click() {
    let (mut t, id) = skirt();
    t.s.select_tool(TOOL, ViewInfo::default()).unwrap();
    t.option_values(TOOL, json!({ "kind": "inSeam", "top": 5, "length": 12 }));
    t.click(cm(24.0, 40.0));
    let o = t.s.tool_options();
    assert_eq!([&o["placed"], &o["error"]], [&json!(true), &Value::Null]);
    t.option(TOOL, "do", json!("draw"));
    let d = t.doc();
    let on: Vec<Point> = found(&t, id).others.iter().filter(|(n, _)| is_notch(d.node(*n).unwrap())).map(|(_, p)| *p).collect();
    assert_eq!(on.len(), 2);
    near(on[0].distance(on[1]), 12.0, 0.1);
    assert_eq!(outlines(&d, None).len(), 4);
}

/// What the tool takes up goes with the document it was in.
#[test]
fn a_piece_that_is_gone_has_no_pocket() {
    let (mut t, id) = skirt();
    t.s.select_tool(TOOL, ViewInfo::default()).unwrap();
    t.option(TOOL, "kind", json!("slant"));
    t.click(cm(21.0, 0.0));
    assert_eq!(t.s.tool_options()["placed"], true);
    t.run("schnitt.step", json!({}));
    t.overlays();
    assert_eq!(t.s.tool_options()["placed"], true);
    t.run("select.set", json!({ "ids": [id.0] }));
    t.run("edit.clear", json!({}));
    t.overlays();
    assert_eq!(t.s.tool_options()["placed"], false);
    t.key(ToolKey::Enter);
}

/// Why it can't be drawn is about the measures it was said for, and Escape ends it, too.
#[test]
fn what_the_tool_said_goes_once_it_fits() {
    let (mut t, _) = skirt();
    t.s.select_tool(TOOL, ViewInfo::default()).unwrap();
    t.option_values(TOOL, json!({ "kind": "trousers", "waist": 25 }));
    t.click(cm(21.0, 0.0));
    assert!(t.s.tool_said().is_some() && t.s.tool_options()["error"].is_string(), "{}", t.s.tool_options());
    assert_eq!(t.option(TOOL, "waist", json!(4.5))["error"], Value::Null);
    assert_eq!(t.s.tool_said(), None);
    t.key(ToolKey::Escape);
    t.click(cm(10.0, 30.0));
    assert!(t.s.tool_said().is_some());
    t.key(ToolKey::Escape);
    assert_eq!(t.s.tool_said(), None);
}
