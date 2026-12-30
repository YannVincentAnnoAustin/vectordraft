//! All steps in one file: asks where to save, then runs `schnitt.collection` or `schnitt.folder`.

use craft::host::PickRequest;
use craft::ui::buttons::Button;
use craft::ui::contract::{Show as _, clicked};
use craft::ui::display::Text;
use craft::ui::style::TypeRole;
use egui::Ui;
use serde_json::{Value, json};
use vectorcraft_engine::cmd::fileio;

use super::mappe;
use crate::VectorcraftApp;
use crate::file_asks::{self, Owner};

pub const SAVE_COLLECTION: &str = "schnitt.saveCollection";
pub const SAVE_FOLDER: &str = "schnitt.saveFolder";

/// The command that writes the file, the type the save panel shows, and what follows the
/// document's name in the suggested one.
fn kind(id: &str) -> (&'static str, &'static str, &'static str, &'static str) {
    if id == SAVE_FOLDER { ("schnitt.folder", "AI", "ai", "-Mappe") } else { ("schnitt.collection", "SVG", "svg", "-Schritte") }
}

/// `schnitt.saveCollection {path?}` and `schnitt.saveFolder {path?}`. The latter shows the steps first when it is to
/// ask.
pub fn save(app: &mut VectorcraftApp, id: &str, p: &Value) -> Result<Value, String> {
    if id == SAVE_FOLDER
        && !p["path"].is_string()
        && let Some(shown) = mappe::open(app)?
    {
        return Ok(shown);
    }
    let (command, label, ext, suffix) = kind(id);
    let p = p["path"].as_str().map_or_else(|| json!({}), |path| json!({ "path": path }));
    save_as(app, command, (label, ext, suffix), p)
}

/// Write the steps that `p` names for the booklet, asking where.
pub(super) fn save_folder(app: &mut VectorcraftApp, p: Value) -> Result<Value, String> {
    let (command, label, ext, suffix) = kind(SAVE_FOLDER);
    save_as(app, command, (label, ext, suffix), p)
}

/// Run `command` with `p`, asking where to save when that has no path. `file` is the type the save panel
/// shows, its ending, and what follows the document's name in the suggested one.
pub(super) fn save_as(app: &mut VectorcraftApp, command: &'static str, file: (&'static str, &'static str, &str), p: Value) -> Result<Value, String> {
    let (label, ext, suffix) = file;
    if p["path"].is_string() {
        return write(app, command, p);
    }
    // What stops the export is said before a place to save is asked for.
    app.session.execute(command, &p).map_err(|e| e.to_string())?;
    let st = app.session.active();
    let title = st.map(|d| d.path.clone().unwrap_or_else(|| d.doc.title.clone())).unwrap_or_default();
    let folder = st.and_then(|d| d.path.as_deref()).and_then(|p| std::path::Path::new(p).parent()).map(|p| p.to_string_lossy().into_owned());
    let mut request = PickRequest::save("schnitt-export").file_name(format!("{}{suffix}.{ext}", fileio::file_stem(&title)));
    request.filters = file_asks::filters(&[(label, &[ext])]);
    if let Some(folder) = folder.filter(|f| !f.is_empty()) {
        request = request.directory(folder);
    }
    Ok(crate::io::save::ask_save_path(
        app,
        request,
        Owner::Document,
        (ext.to_owned(), |_| false),
        |path| Ok(path.to_string_lossy().into_owned()),
        None::<fn(&mut VectorcraftApp, &str)>,
        move |app, path| {
            let mut p = p;
            p["path"] = json!(path);
            write(app, command, p)
        },
    ))
}

fn write(app: &mut VectorcraftApp, command: &str, p: Value) -> Result<Value, String> {
    let path = p["path"].as_str().unwrap_or_default().to_owned();
    let done = app.run(command, p)?;
    crate::io::report_saved(app, &path, &done);
    Ok(done)
}

/// The two buttons in the Pattern Cutting panel.
pub fn section(app: &mut VectorcraftApp, ui: &mut Ui) {
    Text::new(tl!("All Steps in One File")).role(TypeRole::BodyStrong).show(ui);
    for (label, id) in [("SVG Collection…", SAVE_COLLECTION), ("File for the Booklet…", SAVE_FOLDER)] {
        if clicked(&Button::new(tl!(label)).show(ui))
            && let Err(e) = save(app, id, &Value::Null)
        {
            app.status(e);
        }
    }
}
