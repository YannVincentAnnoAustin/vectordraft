//! The pattern pieces as DXF for programs that sew in 3D: a dialog with what goes into the file, then
//! where to save it (`schnitt.dxf`).

use craft::ui::contract::Bind;
use craft::ui::patterns::form_dialogs::{HostedParamDialog, Param, ParamDialog, ParamKind, ParamResult};
use serde_json::{Map, Value, json};

use super::export::save_as;
use crate::VectorcraftApp;
use crate::dialogs::{form, host};

pub const SAVE: &str = "schnitt.saveDxf";
/// The dialog's kind.
const KIND: &str = "schnittDxf";
const COMMAND: &str = "schnitt.dxf";

/// `schnitt.saveDxf {path?, all?, allowance?, unfold?}`: with a path it writes, otherwise it asks.
pub fn save(app: &mut VectorcraftApp, p: &Value) -> Result<Value, String> {
    let mut given = p.as_object().cloned().unwrap_or_default();
    if p["path"].is_string() {
        return write(app, given);
    }
    // What stops the export is said before anything is asked.
    app.session.execute(COMMAND, &json!({})).map_err(|e| e.to_string())?;
    let selected = app.session.active().is_some_and(|st| !st.selection.is_empty());
    let rows = rows(selected);
    for (key, usual) in [("all", !selected), ("allowance", false), ("unfold", true)] {
        given.entry(key).or_insert(json!(usual));
    }
    if let Some(all) = given.remove("all").filter(|_| selected) {
        given.insert("pieces".into(), json!(if all == true { "all" } else { "selected" }));
    }
    let (fields, shown) = (form::fields_of(&rows, &given), rows.clone());
    let ok = move |app: &mut VectorcraftApp, result: &ParamResult| {
        let mut chosen = form::json_of(&rows, &result.fields);
        let all = chosen.remove("pieces").is_none_or(|v| v != "selected");
        chosen.insert("all".into(), json!(all));
        write(app, chosen).map(|_| ())
    };
    let opened = app.ui_ctx.clone().and_then(|ctx| {
        let dialog = HostedParamDialog::new(&ctx, KIND, fields, move |f| {
            let title = tl!("Export Pattern Pieces as DXF");
            ParamDialog::new(KIND, title, shown.clone()).values(Bind::bound(f)).ok_label(tl!("Export").into())
        });
        host::open_held(app, dialog, ok)
    });
    if opened.is_none() {
        app.status(tl!("No window to show the dialog in.").to_string());
    }
    Ok(json!({ "dialog": KIND }))
}

fn write(app: &mut VectorcraftApp, p: Map<String, Value>) -> Result<Value, String> {
    save_as(app, COMMAND, ("DXF", "dxf", "-Schnittteile"), Value::Object(p))
}

/// The rows; what is selected can only be chosen when there is something.
fn rows(selected: bool) -> Vec<Param> {
    let mut rows = vec![];
    if selected {
        let which = [("selected", tl!("Only the Selected Pieces")), ("all", tl!("All on This Artboard"))];
        let which = which.map(|(id, name)| (id.to_owned(), name.into()));
        rows.push(Param::new("pieces", tl!("Pieces:"), ParamKind::radio(which.into(), None)));
    }
    rows.extend([
        Param::new("allowance", tl!("With Seam Allowance"), ParamKind::bool(false)),
        Param::read_only_text("__seam", "", tl!("CLO 3D sews along the outline. Leave the allowance off to test the fit.")),
        Param::new("unfold", tl!("Unfold Pieces Cut on the Fold"), ParamKind::bool(true)),
        Param::read_only_text("__scale", "", tl!("The file is in millimetres. In CLO 3D choose File, Import, DXF (AAMA/ASTM) and set Scale to mm.")),
    ]);
    rows
}
