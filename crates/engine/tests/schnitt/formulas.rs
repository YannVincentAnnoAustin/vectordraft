//! Basic blocks that hang on formulas, worked out with measures and inserted. Block and measures
//! are invented: a rectangle of a quarter of the bust measure by the back length.

use super::*;

/// A block with a piece, a quarter of `Bu` wide and `Rl` long, and a point that takes 6 cm when
/// `Nk` is not given.
const BLOCK: &str = r#"<pattern><unit>cm</unit><measurements>Masse/probe.smis</measurements><draftBlock name="Probe"><calculation>
<point id="1" name="A" type="single" x="0" y="0"/>
<point id="2" name="B" type="endLine" basePoint="1" angle="0" length="@Bu/4"/>
<point id="3" name="C" type="endLine" basePoint="1" angle="270" length="@Rl"/>
<point id="4" name="D" type="endLine" basePoint="2" angle="270" length="@Rl"/>
<point id="5" name="E" type="endLine" basePoint="1" angle="0" length="@Nk==0?6:@Nk"/>
<line id="11" firstPoint="1" secondPoint="2"/><line id="12" firstPoint="2" secondPoint="4"/>
<line id="13" firstPoint="4" secondPoint="3"/><line id="14" firstPoint="3" secondPoint="1"/>
</calculation><modeling><point id="31" idObject="1" type="modeling"/><point id="32" idObject="2" type="modeling"/>
<point id="33" idObject="4" type="modeling"/><point id="34" idObject="3" type="modeling"/></modeling>
<pieces><piece id="40" name="Vorne"><nodes><node type="NodePoint" idObject="31"/><node type="NodePoint" idObject="32"/>
<node type="NodePoint" idObject="33"/><node type="NodePoint" idObject="34"/></nodes></piece></pieces></draftBlock></pattern>"#;

fn table(bu: &str) -> String {
    format!(
        r#"<smis><unit>cm</unit><body-measurements><m name="@Bu" value="{bu}" full_name="Brustumfang"/>
<m name="@Rl" value="40" full_name="Rückenlänge"/><m name="@Nk" value="0" full_name="Nackenmaß"/></body-measurements></smis>"#
    )
}

struct Files(std::path::PathBuf);

impl Files {
    fn new(name: &str, bu: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("schnitt-formulas-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("block.sm2d"), BLOCK).unwrap();
        std::fs::write(dir.join("masse.smis"), table(bu)).unwrap();
        Self(dir)
    }

    fn params(&self) -> Value {
        json!({ "path": self.0.join("block.sm2d").to_string_lossy(), "measures": self.0.join("masse.smis").to_string_lossy() })
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn near(a: &Value, want: f64) -> bool {
    a.as_f64().is_some_and(|a| (a - want).abs() < 1e-6)
}

/// The lengths of the seams of the piece that was inserted (cm), in order of length.
fn seams(s: &mut Session, done: &Value) -> Vec<f64> {
    let outline = done["pieces"][0]["outline"].as_u64().unwrap();
    let measured = s.execute("schnitt.measure", &json!({ "id": outline })).unwrap();
    let mut all: Vec<f64> = measured["seams"].as_array().unwrap().iter().map(|x| x["length"].as_f64().unwrap()).collect();
    all.sort_by(f64::total_cmp);
    all
}

fn assert_lengths(got: &[f64], want: &[f64]) {
    assert_eq!(got.len(), want.len(), "{got:?}");
    assert!(got.iter().zip(want).all(|(g, w)| (g - w).abs() < 1e-6), "{got:?} is not {want:?}");
}

#[test]
fn the_preview_tells_needs_values_and_sizes_and_changes_nothing() {
    let files = Files::new("preview", "90");
    let mut s = Session::new();
    let mut p = files.params();
    p["preview"] = json!(true);
    let out = s.execute("schnitt.macro", &p).unwrap();
    assert!(s.doc().is_err(), "no document was made");
    let names: Vec<&str> = out["needs"].as_array().unwrap().iter().map(|n| n["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Bu", "Rl", "Nk"]);
    assert_eq!(out["needs"][0]["fullName"], "Brustumfang");
    assert!(near(&out["needs"][0]["value"], 90.0));
    assert!(out["ready"] == true && out["missing"].as_array().unwrap().is_empty());
    assert_eq!(out["replaced"][0]["name"], "Nk");
    assert!(near(&out["replaced"][0]["value"], 6.0));
    assert!(near(&out["width"], 22.5) && near(&out["height"], 40.0), "{out}");
    assert!(near(&out["sizes"][0]["width"], 22.5));
    assert_eq!(out["drawing"]["pieces"][0]["name"], "Vorne");
    assert_eq!(out["linkedMeasures"], "Masse/probe.smis");
}

#[test]
fn inserting_puts_the_worked_out_piece_on_the_page_in_one_step() {
    let files = Files::new("insert", "90");
    let mut s = Session::new();
    s.execute("file.new", &json!({})).unwrap();
    let before = s.doc().unwrap().history.undo.len();
    let done = s.execute("schnitt.macro", &files.params()).unwrap();
    assert_eq!(s.doc().unwrap().history.undo.len(), before + 1);
    assert_lengths(&seams(&mut s, &done), &[22.5, 22.5, 40.0, 40.0]);
    assert!(near(&done["replaced"][0]["value"], 6.0));
    // The piece is where the draft has it, moved as a whole: its corners are a rectangle of that size.
    let node = NodeId(done["pieces"][0]["outline"].as_u64().unwrap());
    let doc = s.doc().unwrap().doc.clone();
    let vectorcraft_doc::NodeKind::Path { path, .. } = &doc.node(node).unwrap().kind else { panic!("no path") };
    let bounds = craft_geom::Shape::bounding_box(&path.to_bezpath());
    assert!((bounds.width() / PT_PER_CM - 22.5).abs() < 1e-6 && (bounds.height() / PT_PER_CM - 40.0).abs() < 1e-6);
}

#[test]
fn a_value_changed_by_hand_counts_for_this_insertion() {
    let files = Files::new("changed", "90");
    let mut s = Session::new();
    let mut p = files.params();
    p["values"] = json!({ "Bu": 100.0, "@Nk": 7.0 });
    let done = s.execute("schnitt.macro", &p).unwrap();
    assert_lengths(&seams(&mut s, &done), &[25.0, 25.0, 40.0, 40.0]);
    assert!(done["replaced"].as_array().unwrap().is_empty());
    // A measure the block does not ask for would change nothing: it is refused.
    let mut q = files.params();
    q["values"] = json!({ "Hu": 100.0 });
    assert!(s.execute("schnitt.macro", &q).unwrap_err().to_string().contains("Hu"));
    assert_eq!(std::fs::read_to_string(files.0.join("masse.smis")).unwrap(), table("90"), "the file stays");
}

/// The file's own numbers are listed with what it says about them, and others can be given for once.
#[test]
fn a_number_of_the_file_changed_by_hand_counts_for_this_insertion() {
    let files = Files::new("own", "90");
    let own = r##"<unit>cm</unit><variables><variable name="#Zugabe" formula="1.5" description="Zugabe zur Weite (1 bis 3)"/>
<variable name="#Weite" formula="@Bu/4+#Zugabe" description="Breite"/></variables>"##;
    let block = BLOCK.replace("<unit>cm</unit>", own).replace("@Bu/4\"/>", "#Weite\"/>");
    std::fs::write(files.0.join("block.sm2d"), &block).unwrap();
    let mut s = Session::new();
    let out = s.execute("schnitt.macroPreview", &files.params()).unwrap();
    let start = json!([{ "name": "Zugabe", "description": "Zugabe zur Weite (1 bis 3)", "value": 1.5, "start": 1.5, "changed": false }]);
    assert_eq!(out["variables"], start);
    assert!(near(&out["width"], 24.0), "{out}");
    for name in ["Zugabe", "#Zugabe"] {
        let mut p = files.params();
        p["variables"] = json!({ name: -0.5 });
        let out = s.execute("schnitt.macroPreview", &p).unwrap();
        assert!(near(&out["width"], 22.0) && near(&out["variables"][0]["value"], -0.5) && near(&out["variables"][0]["start"], 1.5), "{out}");
        assert_eq!(out["variables"][0]["changed"], true);
        let done = s.execute("schnitt.macro", &p).unwrap();
        assert_lengths(&seams(&mut s, &done), &[22.0, 22.0, 40.0, 40.0]);
    }
    for wrong in [json!({ "Weite": 3 }), json!({ "Bu": 3 }), json!({ "Zugabe": "3" }), json!([3])] {
        let mut p = files.params();
        p["variables"] = wrong;
        assert!(s.execute("schnitt.macro", &p).is_err(), "{p}");
    }
    assert_eq!(std::fs::read_to_string(files.0.join("block.sm2d")).unwrap(), block, "the file stays");
}

#[test]
fn a_missing_measure_is_named_and_nothing_is_inserted() {
    let files = Files::new("missing", "");
    let mut s = Session::new();
    s.execute("file.new", &json!({})).unwrap();
    let doc = s.doc().unwrap().doc.clone();
    let why = s.execute("schnitt.macro", &files.params()).unwrap_err().to_string();
    assert!(why.contains("Bu (Brustumfang)"), "{why}");
    assert_eq!(s.doc().unwrap().doc, doc);
    let out = s.execute("schnitt.macroPreview", &files.params()).unwrap();
    assert_eq!(out["missing"][0]["name"], "Bu");
    assert!(out["ready"] == false && out["needs"][0]["value"].is_null());
    // A value by hand fills the gap.
    let mut p = files.params();
    p["values"] = json!({ "Bu": 80.0 });
    let done = s.execute("schnitt.macro", &p).unwrap();
    assert_lengths(&seams(&mut s, &done), &[20.0, 20.0, 40.0, 40.0]);
}

#[test]
fn measures_come_as_bytes_too_and_a_wrong_file_is_told() {
    let files = Files::new("bytes", "90");
    let mut s = Session::new();
    let bytes = vectorcraft_format::base64_encode(table("88").as_bytes());
    let p = json!({ "data": BLOCK, "measuresData": bytes, "measuresName": "masse.smis" });
    let done = s.execute("schnitt.macro", &p).unwrap();
    assert_lengths(&seams(&mut s, &done), &[22.0, 22.0, 40.0, 40.0]);
    // An old Excel file: the preview still tells what the block needs.
    std::fs::write(files.0.join("alt.xls"), [0xD0, 0xCF, 0x11, 0xE0]).unwrap();
    let mut p = files.params();
    p["measures"] = json!(files.0.join("alt.xls").to_string_lossy());
    let out = s.execute("schnitt.macroPreview", &p).unwrap();
    assert!(out["measuresError"].as_str().unwrap().contains(".xlsx"), "{out}");
    assert_eq!(out["needs"].as_array().unwrap().len(), 3);
    assert!(s.execute("schnitt.macro", &p).is_err());
    // A block that hangs on formulas is not inserted without measures.
    assert!(s.execute("schnitt.macro", &json!({ "data": BLOCK })).is_err());
}

#[test]
fn a_block_without_formulas_needs_no_measures() {
    let baked = r#"<pattern><unit>cm</unit><draftBlock name="Fest"><calculation>
<point id="1" name="A" type="single" x="0" y="0"/><point id="2" name="B" type="single" x="10" y="0"/>
<line id="3" firstPoint="1" secondPoint="2"/></calculation></draftBlock></pattern>"#;
    let mut s = Session::new();
    let out = s.execute("schnitt.macroPreview", &json!({ "data": baked })).unwrap();
    assert!(out["ready"] == true && out["parametric"] == false && near(&out["width"], 10.0), "{out}");
    s.execute("schnitt.macro", &json!({ "data": baked })).unwrap();
    assert_eq!(s.doc().unwrap().doc.artboards.len(), 1);
}
