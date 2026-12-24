//! All steps in one file: the SVG with the steps side by side, and the `.ai` file for the booklet.

use craft_geom::Rect;
use serde_json::{Value, json};
use vectorcraft_engine::Session;
use vectorcraft_tools::schnitt::bridge::PT_PER_CM;

/// 10 cm in pt.
const TEN: f64 = 10.0 * PT_PER_CM;
/// The side of each invented artboard: 30 cm in pt.
const SIDE: f64 = 30.0 * PT_PER_CM;
const NAMES: [&str; 3] = ["Vorderteil", "Rücken Teil", "Schritt 3"];

fn run(s: &mut Session, id: &str, p: Value) -> Value {
    s.execute(id, &p).unwrap_or_else(|e| panic!("{id}: {e}"))
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> String {
    format!("M{x} {y}L{} {y}L{} {}L{x} {}Z", x + w, x + w, y + h, y + h)
}

/// Three steps with a line of 10 cm and a piece each, an empty artboard, and a sheet the first
/// piece is laid out on.
fn draft() -> Session {
    let mut s = Session::new();
    run(&mut s, "file.new", json!({ "name": "Probe", "width": "30 cm", "height": "30 cm", "units": "Centimeters" }));
    run(&mut s, "artboard.setProps", json!({ "index": 0, "name": NAMES[0] }));
    for (i, name) in NAMES.iter().enumerate() {
        let x = i as f64 * (SIDE + 20.0);
        if i > 0 {
            run(&mut s, "artboard.new", json!({ "x": x, "y": 0, "width": SIDE, "height": SIDE, "name": name }));
        }
        run(&mut s, "path.create", json!({ "d": format!("M{} 100L{} 100", x + 100.0, x + 100.0 + TEN) }));
        run(&mut s, "path.create", json!({ "d": rect(x + 100.0, 200.0, 150.0 + 50.0 * i as f64, 250.0) }));
    }
    run(&mut s, "artboard.new", json!({ "x": 3.0 * (SIDE + 20.0), "y": 0, "width": SIDE, "height": SIDE, "name": "Leer" }));
    let all = s.doc().unwrap().doc.artboards[0].id;
    s.doc_mut().unwrap().active_artboard = Some(all);
    let laid = run(&mut s, "schnitt.layout", json!({ "sheet": "A1", "check": false }));
    assert_eq!(laid["pieces"], 1);
    s
}

fn folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("vd-export-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn the_collection_holds_every_step_once_side_by_side_in_true_size() {
    let mut s = draft();
    let out = run(&mut s, "schnitt.collection", json!({}));
    assert_eq!(out["steps"], json!(NAMES));
    assert_eq!(out["empty"], json!(["Leer"]));
    let svg = out["data"].as_str().unwrap();
    let xml = roxmltree::Document::parse(svg).unwrap();
    let root = xml.root_element();
    let view: Vec<f64> = root.attribute("viewBox").unwrap().split(' ').map(|v| v.parse().unwrap()).collect();
    let mm: f64 = root.attribute("width").unwrap().strip_suffix("mm").expect("a size in mm").parse().unwrap();
    // What one unit of the drawing measures in the file.
    let unit = mm / view[2];
    let groups: Vec<_> = root.children().filter(|n| n.has_tag_name("g")).collect();
    let ids: Vec<&str> = groups.iter().map(|g| g.attribute("id").unwrap()).collect();
    assert_eq!(ids, ["Vorderteil", "Rücken_Teil", "Schritt_3"]);
    assert_eq!(groups[1].attribute("data-name"), Some("Rücken Teil"));
    let mut spans = vec![];
    for g in groups {
        let shapes: Vec<_> = g.descendants().filter(|n| n.has_tag_name("line") || n.has_tag_name("rect")).collect();
        assert_eq!(shapes.len(), 2, "the step's own line and piece, nothing of another step or of the sheet");
        let boxes: Vec<_> = shapes
            .iter()
            .map(|n| {
                assert!(n.ancestors().all(|a| a.attribute("transform").is_none()));
                let at = |k: &str| n.attribute(k).map_or(0.0, |v| v.parse::<f64>().unwrap());
                if n.has_tag_name("line") {
                    Rect::new(at("x1"), at("y1"), at("x2"), at("y2"))
                } else {
                    Rect::new(at("x"), at("y"), at("x") + at("width"), at("y") + at("height"))
                }
            })
            .collect();
        assert!((boxes[0].width() * unit - 100.0).abs() < 0.01, "10 cm stay 10 cm: {} mm", boxes[0].width() * unit);
        spans.push(boxes[0].union(boxes[1]));
    }
    for pair in spans.windows(2) {
        assert!(pair[1].x0 > pair[0].x1, "{pair:?}");
    }
    assert!(spans.iter().all(|r| r.x0 >= -1.0 && r.x1 <= view[2] + 1.0));
}

#[test]
fn the_booklet_file_has_a_named_artboard_and_a_page_for_each_step() {
    let mut s = draft();
    let dir = folder("ai");
    let path = dir.join("Probe-Mappe.ai").to_string_lossy().into_owned();
    let out = run(&mut s, "schnitt.folder", json!({ "path": path }));
    assert_eq!(out["steps"], json!(NAMES));
    let bytes = std::fs::read(&path).unwrap();
    let text = String::from_utf8_lossy(&bytes);
    assert_eq!(page_count(&text), Some(3), "what a script reads from the file's bytes");
    assert_eq!(text.matches("/MediaBox").count(), 3);
    // The copy Illustrator reads names the artboards.
    let data = vectorcraft_pdf::illustrator_data(&bytes, None).expect("editing data");
    let data = vectorcraft_eps::decode_ai_private(&mut &data[..]).unwrap();
    let data = String::from_utf8_lossy(&data);
    assert!(data.contains("(Schritt 3) /UnicodeString (Name) ,"), "artboard names");
    assert!(!data.contains("Auslegen"));

    // What the pages themselves draw.
    let mut pages = Session::new();
    run(&mut pages, "document.open", json!({ "path": path, "editingData": false }));
    let d = &pages.doc().unwrap().doc;
    assert_eq!(d.artboards.len(), 3);
    for a in &d.artboards {
        assert!((a.rect.width() - SIDE).abs() < 0.01 && (a.rect.height() - SIDE).abs() < 0.01, "{:?}", a.rect);
    }
    let mut lines = 0;
    d.walk(|n| {
        if let Some(b) = n.geometric_bounds()
            && b.height() < 0.01
        {
            assert!((b.width() - 283.4646).abs() < 0.001, "{}", b.width());
            lines += 1;
        }
    });
    assert_eq!(lines, 3);

    // Opened as usual, it is the draft again, names and all.
    let mut again = Session::new();
    run(&mut again, "document.open", json!({ "path": path }));
    let names: Vec<String> = again.doc().unwrap().doc.artboards.iter().map(|a| a.name.clone()).collect();
    assert_eq!(names, NAMES);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn neither_writes_over_the_document_nor_exports_nothing() {
    let mut s = draft();
    let dir = folder("own");
    let own = dir.join("Probe.ai").to_string_lossy().into_owned();
    run(&mut s, "document.save", json!({ "path": own }));
    let before = std::fs::read(&own).unwrap();
    for id in ["schnitt.folder", "schnitt.collection"] {
        let e = s.execute(id, &json!({ "path": own })).unwrap_err().to_string();
        assert!(e.contains("own file"), "{e}");
    }
    assert_eq!(std::fs::read(&own).unwrap(), before);
    std::fs::remove_dir_all(dir).unwrap();

    let mut s = Session::new();
    run(&mut s, "file.new", json!({ "width": 100, "height": 100 }));
    for id in ["schnitt.folder", "schnitt.collection"] {
        let e = s.execute(id, &json!({})).unwrap_err().to_string();
        assert!(e.contains("no step to export"), "{e}");
    }
}

/// As the booklet script counts the pages: `/Type /Pages … /Count n` within one dictionary.
fn page_count(text: &str) -> Option<usize> {
    let after = |s: &str, key: &str| s.split_once(key).map(|(_, rest)| rest.trim_start().to_owned());
    text.split('>').find_map(|part| {
        let pages = part.find("/Type").filter(|_| after(part, "/Type").is_some_and(|r| r.starts_with("/Pages")))?;
        let count = after(&part[pages..], "/Count").or_else(|| after(part, "/Count"))?;
        count.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
    })
}
