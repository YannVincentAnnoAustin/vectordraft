//! The pattern pieces as DXF for programs that sew in 3D: a dialog with what goes into the file, then
//! where to save it (`schnitt.dxf`). In a pattern kept in steps it asks for the newest state of every
//! piece or for one step.

use craft::ui::contract::Bind;
use craft::ui::patterns::form_dialogs::{HostedParamDialog, Param, ParamDialog, ParamKind, ParamResult};
use serde_json::{Map, Value, json};

use super::export::save_as;
use super::which::{self, Choice};
use crate::VectorcraftApp;
use crate::dialogs::{form, host};

pub const SAVE: &str = "schnitt.saveDxf";
/// The dialog's kind.
const KIND: &str = "schnittDxf";
const COMMAND: &str = "schnitt.dxf";

/// `schnitt.saveDxf {path?, all?, allowance?, unfold?, step?}`: with a path it writes, otherwise it asks.
pub fn save(app: &mut VectorcraftApp, p: &Value) -> Result<Value, String> {
    let mut given = p.as_object().cloned().unwrap_or_default();
    if p["path"].is_string() {
        return write(app, given);
    }
    // What stops the export is said before anything is asked.
    let steps = which::steps_of(app);
    let step = given.remove("step").and_then(|v| v.as_u64().and_then(|i| usize::try_from(i).ok())).or_else(|| which::chosen(app));
    let asked = step.map_or_else(|| json!({}), |step| json!({ "step": step }));
    app.session.execute(COMMAND, &asked).map_err(|e| e.to_string())?;
    let selected = app.session.active().is_some_and(|st| !st.selection.is_empty());
    let rows = rows(selected, &steps);
    for (key, usual) in [("all", !selected), ("allowance", false), ("unfold", true)] {
        given.entry(key).or_insert(json!(usual));
    }
    let all = given.remove("all").filter(|_| selected || !steps.is_empty());
    if let Some(of) = step.and_then(|step| steps.iter().find(|c| c.index == step)) {
        given.insert("pieces".into(), json!(of.id.to_string()));
    } else if let Some(all) = all {
        given.insert("pieces".into(), json!(if all == true || !selected { "all" } else { "selected" }));
    }
    let (fields, shown) = (form::fields_of(&rows, &given), rows.clone());
    let ok = move |app: &mut VectorcraftApp, result: &ParamResult| {
        let mut chosen = form::json_of(&rows, &result.fields);
        let which = chosen.remove("pieces");
        // A step goes by its artboard's id in the dialog, as the steps may have changed places.
        let board = which.as_ref().and_then(Value::as_str).and_then(|v| v.parse::<u32>().ok());
        if let Some(board) = board {
            let step = which::steps_of(app).into_iter().find(|c| c.id == board).ok_or(tl!("The step is gone"))?;
            chosen.insert("step".into(), json!(step.index));
        }
        let all = which.is_none_or(|v| v != "selected");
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
fn rows(selected: bool, steps: &[Choice]) -> Vec<Param> {
    let mut rows = vec![];
    if !steps.is_empty() {
        let mut which = vec![];
        if selected {
            which.push(("selected".to_owned(), tl!("Only the Selected Pieces").into()));
        }
        which.push(("all".to_owned(), tl!("Newest State of Every Piece").into()));
        which.extend(steps.iter().map(|c| (c.id.to_string(), c.name.clone().into())));
        rows.push(Param::new("pieces", tl!("Pieces:"), ParamKind::choice(which, None)));
    } else if selected {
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
