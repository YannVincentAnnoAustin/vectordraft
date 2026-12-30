//! The window before the file for the booklet: which steps go into it, their texts, and at which scale each of them
//! fits onto its page. The file itself is `schnitt.folder`'s.

use craft::theme::variant::Tone;
use craft::ui::choice::Checkbox;
use craft::ui::contract::{Bind, Props as _, Show as _, ShowContainer as _};
use craft::ui::dialog::{Dialog, DialogId, DialogResult, DialogStack, StackDialog, dialog_id};
use craft::ui::display::Text;
use craft::ui::sections::{DialogRole, FooterButton};
use craft::ui::style::TypeRole;
use craft::ui::text::TextField;
use egui::Ui;
use serde_json::{Value, json};

use super::decimal;
use super::export::save_folder;
use crate::VectorcraftApp;

/// The window's kind.
const KIND: &str = "schnittMappe";
/// The scale a booklet has unless another one is chosen in the script that makes it, and the smallest one that has.
const USUAL: u64 = 4;
const SMALLEST: u64 = 5;

/// A step in the list.
#[derive(Clone, Debug, PartialEq)]
struct Row {
    /// The index of its artboard, and which step it is.
    index: u64,
    number: u64,
    /// The text as the field has it, and as the step has it.
    name: String,
    was: String,
    /// How wide and high it is on its page (cm).
    size: (f64, f64),
    /// 1 to so many is the largest scale it fits at; none when it does at none.
    scale: Option<u64>,
    chosen: bool,
}

struct FolderDialog {
    rows: Vec<Row>,
    /// The document's state the rows are of.
    of: (u64, u64),
    /// A text was changed, or the file is to be written: done between the frames, where the app can be asked.
    renamed: bool,
    export: bool,
    /// Why the export did not happen.
    refused: Option<String>,
}

/// The steps as they are now. None without any that is shown.
fn rows(app: &mut VectorcraftApp) -> Result<Option<Vec<Row>>, String> {
    let fit = app.session.execute("schnitt.stepFit", &json!({})).map_err(|e| e.to_string())?;
    let row = |s: &Value| {
        let name = s["name"].as_str().unwrap_or_default().to_owned();
        Some(Row {
            index: s["index"].as_u64()?,
            number: s["number"].as_u64()?,
            was: name.clone(),
            name,
            size: (s["width"].as_f64()?, s["height"].as_f64()?),
            scale: s["scale"].as_u64(),
            chosen: true,
        })
    };
    let rows: Vec<Row> = fit["steps"].as_array().into_iter().flatten().filter_map(row).collect();
    Ok(Some(rows).filter(|r| !r.is_empty()))
}

/// The document and its state.
fn state(app: &VectorcraftApp) -> Option<(u64, u64)> {
    app.session.active().map(|d| (d.uid, d.revision))
}

/// Open the window when the document has steps. None when it has none, or there is no window to show it in.
pub(super) fn open(app: &mut VectorcraftApp) -> Result<Option<Value>, String> {
    let (Some(of), Some(dialogs)) = (state(app), app.dialogs()) else { return Ok(None) };
    let Some(rows) = rows(app)? else { return Ok(None) };
    dialogs.with(|host| host.open(FolderDialog { rows, of, renamed: false, export: false, refused: None }));
    Ok(Some(json!({ "dialog": KIND })))
}

/// `1, 3, 4`
fn numbers(rows: &[&Row]) -> String {
    rows.iter().map(|r| r.number.to_string()).collect::<Vec<_>>().join(", ")
}

/// What to know about the scale before the file is made, for the chosen steps.
fn advice(rows: &[Row]) -> Vec<(String, Tone)> {
    let chosen: Vec<&Row> = rows.iter().filter(|r| r.chosen).collect();
    let too_large: Vec<&Row> = chosen.iter().copied().filter(|r| r.scale.is_none()).collect();
    let smaller: Vec<&Row> = chosen.iter().copied().filter(|r| r.scale.is_some_and(|n| n > USUAL)).collect();
    let most = chosen.iter().filter_map(|r| r.scale).max().unwrap_or(USUAL);
    let mut out = vec![];
    if !too_large.is_empty() {
        let line = crate::i18n::tn(
            too_large.len() as u64,
            "Step {steps} is too large even at 1:{scale} and would be cut off. Divide it into two steps.",
            "Steps {steps} are too large even at 1:{scale} and would be cut off. Divide each into two steps.",
        );
        out.push((crate::i18n::fmt(&line, &[("steps", &numbers(&too_large)), ("scale", &SMALLEST.to_string())]), Tone::Bad));
    }
    if !smaller.is_empty() {
        let line = crate::i18n::tn(
            smaller.len() as u64,
            "Step {steps} does not fit at 1:{usual}. Choose 1:{scale} in the booklet script; it holds for the whole booklet.",
            "Steps {steps} do not fit at 1:{usual}. Choose 1:{scale} in the booklet script; it holds for the whole booklet.",
        );
        let args = [("steps", numbers(&smaller)), ("usual", USUAL.to_string()), ("scale", most.to_string())];
        out.push((crate::i18n::fmt(&line, &args.each_ref().map(|(k, v)| (*k, v.as_str()))), Tone::Warn));
    }
    if out.is_empty() && !chosen.is_empty() {
        out.push((crate::i18n::fmt(tl!("All steps fit at 1:{usual}."), &[("usual", &USUAL.to_string())]), Tone::Neutral));
        if most < USUAL {
            let line = tl!("The largest scale at which all fit is 1:{scale}.");
            out.push((crate::i18n::fmt(line, &[("scale", &most.to_string())]), Tone::Neutral));
        }
    }
    out
}

impl StackDialog for FolderDialog {
    type Result = ();

    fn id(&self) -> DialogId {
        dialog_id(KIND)
    }

    fn key(&self) -> Option<&str> {
        Some(KIND)
    }

    fn show(&mut self, ui: &mut Ui, _: &DialogStack) -> Option<DialogResult<()>> {
        let any = self.rows.iter().any(|r| r.chosen);
        let mut export = FooterButton::new(tl!("Export…").to_owned(), DialogRole::Accept).enabled(any).stays_open(true);
        if !any {
            export = export.disabled_reason(tl!("Choose at least one step.").to_owned());
        }
        let shown = Dialog::new(tl!("Export for the Booklet"))
            .buttons([FooterButton::new(tl!("Cancel").to_owned(), DialogRole::Cancel), export])
            .show(ui, |ui, _| self.body(ui));
        self.export |= shown.output.picked == Some(1);
        shown.output.closed.map(|_| DialogResult::Cancel)
    }

    fn confirm(&mut self, _: &egui::Context) -> Option<()> {
        self.export |= self.rows.iter().any(|r| r.chosen);
        None
    }
}

impl FolderDialog {
    fn body(&mut self, ui: &mut Ui) {
        let screen = ui.ctx().content_rect().size();
        let width = (screen.x - 360.0).clamp(320.0, 760.0);
        ui.set_width(width);
        Text::new(tl!("Each step becomes a page of its own. Its text stands beside the picture in the booklet.")).show(ui);
        let mut renamed = false;
        egui::ScrollArea::vertical().id_salt("schnitt-mappe").max_height((screen.y - 380.0).clamp(140.0, 480.0)).auto_shrink([false, true]).show(
            ui,
            |ui| {
                egui::Grid::new("schnitt-mappe-steps").num_columns(4).striped(true).show(ui, |ui| {
                    for head in [tl!("Step of the Pattern"), tl!("Text in the Booklet"), tl!("Size"), tl!("Fits at")] {
                        Text::new(head).role(TypeRole::BodyStrong).show(ui);
                    }
                    ui.end_row();
                    for row in &mut self.rows {
                        renamed |= step(ui, row, (width - 340.0).max(140.0));
                        ui.end_row();
                    }
                });
            },
        );
        self.renamed |= renamed;
        for (line, tone) in advice(&self.rows) {
            Text::new(line).tone(tone).show(ui);
        }
        if let Some(why) = &self.refused {
            Text::new(crate::i18n::msg(why)).tone(Tone::Bad).show(ui);
        }
    }
}

/// A step's row: whether it goes into the file, its text, its size and its scale. Says when the text was changed.
fn step(ui: &mut Ui, row: &mut Row, wide: f32) -> bool {
    let number = row.number.to_string();
    let label = crate::i18n::fmt(tl!("Pattern Step {n}"), &[("n", &number)]);
    if let Some(on) = Checkbox::new(Bind::given(row.chosen)).label(label).show(ui).value() {
        row.chosen = *on;
    }
    let ended = ui
        .scope(|ui| {
            ui.set_width(wide);
            let label = crate::i18n::fmt(tl!("Text of step {n}"), &[("n", &number)]);
            let field = TextField::new(label, Bind::given(row.name.clone())).limit(400).id_salt(("mappe-text", row.index));
            let events = field.width_chars(48).show(ui).events;
            if let Some(now) = events.landed() {
                row.name.clone_from(now);
            }
            events.ended().is_some()
        })
        .inner;
    ui.scope(|ui| {
        ui.set_width(120.0);
        Text::new(format!("{} × {} cm", decimal(ui, row.size.0, 1), decimal(ui, row.size.1, 1))).show(ui);
    });
    match row.scale {
        Some(n) => Text::new(format!("1:{n}")).tone(if n > USUAL { Tone::Warn } else { Tone::Neutral }).show(ui),
        None => Text::new(tl!("too large")).tone(Tone::Bad).show(ui),
    };
    ended && row.name != row.was
}

/// What the window asked for, done between its frames.
pub(crate) fn pump(app: &mut VectorcraftApp, ctx: &egui::Context) {
    let Some(dialogs) = app.dialogs() else { return };
    let id = dialog_id(KIND);
    let asked = dialogs.with(|host| {
        host.get_mut_by_id::<FolderDialog>(id).map(|d| (d.of, std::mem::take(&mut d.renamed), std::mem::take(&mut d.export), d.rows.clone()))
    });
    let Some((of, renamed, export, mut rows)) = asked else { return };
    // The document is another one or gone: the steps are not the window's any more.
    if state(app).is_none_or(|now| now.0 != of.0) {
        dialogs.with(|host| host.cancel_by_id(ctx, id));
        return;
    }
    let mut refused = None;
    if renamed || export {
        for row in rows.iter_mut().filter(|r| r.name != r.was) {
            match app.run("schnitt.stepSet", json!({ "step": row.index, "name": row.name })) {
                Ok(_) => row.was.clone_from(&row.name),
                Err(e) => refused = Some(e),
            }
        }
    }
    if export && refused.is_none() {
        let chosen: Vec<u64> = rows.iter().filter(|r| r.chosen).map(|r| r.index).collect();
        match save_folder(app, json!({ "artboards": chosen })) {
            Ok(_) => {
                dialogs.with(|host| host.cancel_by_id(ctx, id));
                return;
            }
            Err(e) => refused = Some(e),
        }
    }
    if state(app) != Some(of) {
        refresh(app, &mut rows);
    } else if refused.is_none() {
        return;
    }
    let of = state(app).unwrap_or(of);
    dialogs.with(|host| {
        if let Some(d) = host.get_mut_by_id::<FolderDialog>(id) {
            (d.rows, d.of, d.refused) = (rows, of, refused);
        }
    });
    ctx.request_repaint();
}

/// Read the steps anew; what was chosen and typed stays.
fn refresh(app: &mut VectorcraftApp, known: &mut Vec<Row>) {
    let Ok(Some(mut now)) = rows(app) else { return };
    for row in &mut now {
        if let Some(old) = known.iter().find(|o| o.index == row.index) {
            row.chosen = old.chosen;
            if old.name != old.was {
                row.name.clone_from(&old.name);
            }
        }
    }
    *known = now;
}

#[cfg(test)]
#[path = "mappe/tests.rs"]
mod tests;
