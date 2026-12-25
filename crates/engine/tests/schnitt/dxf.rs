//! The pieces as a DXF file: what comes back when the program opens it again, and what is said.

use super::*;
use schnitt_kern::measure::{area, length};
use vectorcraft_tools::schnitt::bridge::{line_of, piece_of};

fn dxf(t: &mut Sheet, p: Value) -> (String, Value) {
    let before = t.doc();
    let r = t.run("schnitt.dxf", p);
    assert_eq!(t.doc(), before, "an export changes nothing");
    (r["data"].as_str().unwrap().to_owned(), r)
}

/// The closed paths of the file opened as a drawing in millimetres, the largest first, as length and area (cm).
fn opened(text: &str) -> Vec<(f64, f64)> {
    let mut s = Session::new();
    let data = vectorcraft_format::base64_encode(text.as_bytes());
    s.execute("document.open", &json!({"name": "probe.dxf", "dataBase64": data, "dxf": {"unit": "mm", "scale": 1}})).unwrap();
    // Each block comes as a symbol.
    s.execute("select.all", &json!({})).unwrap();
    s.execute("symbol.breakLink", &json!({})).unwrap();
    let mut out = vec![];
    s.doc().unwrap().doc.walk(|n| {
        for sp in n.path_data().into_iter().flat_map(|p| &p.subpaths).filter(|sp| sp.closed) {
            let line = line_of(sp);
            out.push((length(&line), area(&line)));
        }
    });
    out.sort_by(|a, b| b.1.total_cmp(&a.1));
    out
}

fn says(text: &str, line: &str) -> bool {
    text.lines().any(|l| l == line)
}

/// How many entities of a kind are on a layer.
fn count(text: &str, entity: &str, layer: u8) -> usize {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let layer = layer.to_string();
    lines.windows(4).filter(|w| *w == ["0", entity, "8", layer.as_str()]).count()
}

/// A half back: the centre back is straight on the left, the side seam slants.
fn half(t: &mut Sheet) -> NodeId {
    t.run("edit.undo", json!({}));
    let at = |x: f64, y: f64| format!("{} {}", cm(x, y).x, cm(x, y).y);
    let d = format!("M{}L{}C{} {} {}L{}L{}Z", at(0.0, 50.0), at(0.0, 2.0), at(3.0, 2.0), at(6.0, 1.0), at(8.0, 0.0), at(20.0, 4.0), at(24.0, 50.0));
    let id = t.run("path.create", json!({ "d": d }))["id"].as_u64().unwrap();
    t.run("schnitt.mark", json!({"id": id, "kind": "grain", "at": [cm(8.0, 25.0).x, cm(8.0, 25.0).y]}));
    t.run("schnitt.mark", json!({"id": id, "kind": "notch", "at": [cm(22.0, 27.0).x, cm(22.0, 27.0).y]}));
    t.run("select.none", json!({}));
    NodeId(id)
}

#[test]
fn a_piece_comes_back_in_true_size_with_its_marks_and_its_name() {
    let mut t = sheet();
    t.run("schnitt.mark", json!({"id": t.outline.0, "kind": "grain", "at": [cm(5.0, 30.0).x, cm(5.0, 30.0).y]}));
    t.run("schnitt.mark", json!({"id": t.outline.0, "kind": "notch", "at": [t.armhole.x, t.armhole.y]}));
    let label = json!({"id": t.outline.0, "at": [cm(16.0, 32.0).x, cm(16.0, 32.0).y], "name": "Vorderteil groß", "count": 2, "cut": "mirrored", "garmentSize": "38", "material": "Futter"});
    t.run("schnitt.label", label);
    let outline = piece_of(&t.doc(), t.outline).unwrap().piece.outline;
    let (text, r) = dxf(&mut t, json!({}));
    let back = opened(&text);
    near(back[0].0, length(&outline), 0.01);
    near(back[0].1, area(&outline), 0.1);
    near(r["pieces"][0]["seam"].as_f64().unwrap(), length(&outline), 1e-6);
    // The control square of 10 × 10 cm on the piece.
    near(back[1].0, 40.0, 1e-3);
    for line in ["Piece Name: Vorderteil gross", "Size: 38", "Quantity: 2", "Material: Futter", "Annotation: gegengleich", "Units: METRIC"] {
        assert!(says(&text, line), "{line}");
    }
    assert_eq!((count(&text, "POINT", 4), count(&text, "LINE", 7), count(&text, "POLYLINE", 8), count(&text, "POLYLINE", 14)), (1, 1, 3, 0));
    assert!(text.is_ascii());
    assert_eq!(r["warnings"], json!([]));
}

/// With the allowance its cutting line is the edge, the seam line lies inside; a piece without one says so.
#[test]
fn the_allowance_goes_along_when_it_is_asked_for() {
    let mut t = sheet();
    let (_, plain) = dxf(&mut t, json!({"allowance": true}));
    assert!(plain["warnings"][0].as_str().unwrap().starts_with("These pieces have no seam allowance: "), "{plain}");
    t.run("schnitt.allowance", json!({"id": t.outline.0, "all": 1.5}));
    let found = piece_of(&t.doc(), t.outline).unwrap();
    let cut = line_of(&t.doc().node(found.cutting.unwrap()).unwrap().path_data().unwrap().subpaths[0]);
    let (text, r) = dxf(&mut t, json!({"allowance": true}));
    let back = opened(&text);
    near(back[0].0, length(&cut), 0.02);
    near(back[1].0, length(&found.piece.outline), 0.01);
    assert_eq!((count(&text, "POLYLINE", 14), r["warnings"].clone()), (1, json!([])));
    let (without, _) = dxf(&mut t, json!({}));
    assert_eq!(count(&without, "POLYLINE", 14), 0);
    near(opened(&without)[0].0, length(&found.piece.outline), 0.01);
}

#[test]
fn a_piece_on_the_fold_is_written_whole_and_stays_half_in_the_document() {
    let mut t = sheet();
    let id = half(&mut t);
    let half = piece_of(&t.doc(), id).unwrap().piece.outline;
    let whole = 2.0 * (length(&half) - 48.0);
    t.run("schnitt.label", json!({"id": id.0, "at": [cm(14.0, 20.0).x, cm(14.0, 20.0).y], "name": "Rückenteil", "count": 1, "cut": "fold"}));
    // The only straight edge along the grain line is the fold.
    let (text, r) = dxf(&mut t, json!({}));
    assert_eq!(r["pieces"][0]["unfolded"], true, "{r}");
    let back = opened(&text);
    near(back[0].0, whole, 0.01);
    near(back[0].1, 2.0 * area(&half), 0.1);
    near(r["pieces"][0]["width"].as_f64().unwrap(), 48.0, 1e-6);
    assert!(says(&text, "Piece Name: Rueckenteil"));
    assert_eq!(count(&text, "POINT", 4), 2, "the notch comes twice");
    let (text, _) = dxf(&mut t, json!({"unfold": false}));
    near(opened(&text)[0].0, length(&half), 0.01);
    // Allowances do not change what is on the fold, and its seam line is the same.
    t.run("schnitt.allowance", json!({"id": id.0, "all": 1.0, "seams": [{"seam": fold_seam(&half), "width": 0}]}));
    let (text, _) = dxf(&mut t, json!({"allowance": true}));
    let seam = opened(&text)[1];
    near(seam.0, whole, 0.01);
}

fn fold_seam(l: &schnitt_kern::Line) -> usize {
    schnitt_kern::measure::seams(l).iter().position(|s| (s.start.x - s.end.x).abs() < 1e-6).unwrap()
}

/// Two edges along the grain line: which is the fold is not guessed.
#[test]
fn a_fold_that_is_not_clear_is_said() {
    let mut t = sheet();
    t.run("edit.undo", json!({}));
    let (a, b) = (cm(0.0, 0.0), cm(8.0, 40.0));
    let id = t.run("path.create", json!({"d": format!("M{} {}L{} {}L{} {}L{} {}Z", a.x, a.y, b.x, a.y, b.x, b.y, a.x, b.y)}))["id"].clone();
    t.run("schnitt.mark", json!({"id": id, "kind": "grain", "at": [cm(4.0, 20.0).x, cm(4.0, 20.0).y]}));
    t.run("schnitt.label", json!({"id": id, "at": [cm(4.0, 10.0).x, cm(4.0, 10.0).y], "name": "Beleg", "count": 1, "cut": "fold"}));
    let (text, r) = dxf(&mut t, json!({}));
    assert!(r["warnings"][0].as_str().unwrap().contains("fold is not clear: Beleg"), "{r}");
    near(opened(&text)[0].0, 96.0, 1e-3);
}

/// The selected pieces, or with `all` every one of the artboard; the file is written, never over the document.
#[test]
fn selected_pieces_or_all_of_them_go_into_the_file() {
    let mut t = sheet();
    let left =
        named_piece(&mut t, &format!("M{0} {1}L{2} {1}L{2} {3}Z", cm(0.0, 45.0).x, cm(0.0, 45.0).y, cm(12.0, 0.0).x, cm(0.0, 52.0).y), "Tasche");
    let names = |r: &Value| r["pieces"].as_array().unwrap().iter().map(|p| p["name"].as_str().unwrap().to_owned()).collect::<Vec<_>>();
    assert_eq!(names(&dxf(&mut t, json!({})).1).len(), 2);
    t.run("select.set", json!({"ids": [left.0]}));
    assert_eq!(names(&dxf(&mut t, json!({})).1), ["Tasche"]);
    assert_eq!(names(&dxf(&mut t, json!({"all": true})).1).len(), 2);
    let path = std::env::temp_dir().join(format!("vd-dxf-{}.dxf", std::process::id()));
    let r = t.run("schnitt.dxf", json!({"path": path}));
    let written = std::fs::read_to_string(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert!(r["bytes"] == json!(written.len()) && says(&written, "Piece Name: Tasche"));
    t.run("select.none", json!({}));
    let mut empty = Session::new();
    empty.execute("file.new", &json!({"width": 300, "height": 300})).unwrap();
    assert!(empty.execute("schnitt.dxf", &json!({})).unwrap_err().to_string().contains("no pattern piece to export"));
}
