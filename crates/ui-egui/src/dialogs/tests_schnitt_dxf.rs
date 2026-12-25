//! Export Pattern Pieces as DXF: the dialog, the save panel, and the file.

use serde_json::json;

use super::tests_export::{app_saving, confirm, fields, frame, kind, set};
use crate::schnitt::dxf::SAVE;

#[test]
fn the_dialog_asks_what_goes_into_the_file_and_then_where() {
    let dir = std::env::temp_dir().join(format!("schnitt-dxf-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let to = dir.clone();
    let (mut app, _) = app_saving(1, move |r| to.join(r.file_name.as_deref().unwrap_or("none")).to_string_lossy().into_owned());
    app.run("file.new", json!({ "width": 1200, "height": 1500 })).unwrap();
    assert!(app.run(SAVE, json!({})).unwrap_err().contains("no pattern piece to export"), "said before anything is asked");
    app.run("schnitt.testPiece", json!({})).unwrap();
    app.run("select.none", json!({})).unwrap();
    app.run(SAVE, json!({})).unwrap();
    assert_eq!(kind(&app).as_deref(), Some("schnittDxf"));
    // Nothing is selected: there is no choice between the selected pieces and all.
    let f = fields(&app);
    assert_eq!((f["allowance"].clone(), f["unfold"].clone(), f["pieces"].is_null()), (json!(false), json!(true), true), "{f}");
    frame(&mut app);
    confirm(&mut app);
    frame(&mut app);
    assert!(kind(&app).is_none());
    let files: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|f| f.unwrap().path()).collect();
    assert!(files.len() == 1 && files[0].to_string_lossy().ends_with("-Schnittteile.dxf"), "{files:?}");
    let first = std::fs::read_to_string(&files[0]).unwrap();
    assert!(first.contains("AC1009") && first.contains("BLOCK"));
    // With an allowance that the piece does not have, the status says so.
    app.run("select.all", json!({})).unwrap();
    app.run(SAVE, json!({})).unwrap();
    assert_eq!(fields(&app)["pieces"], "selected");
    set(&mut app, "pieces", json!("all"));
    set(&mut app, "allowance", json!(true));
    confirm(&mut app);
    frame(&mut app);
    assert!(app.ui.status.contains("no seam allowance"), "{}", app.ui.status);
    std::fs::remove_dir_all(&dir).unwrap();
}
