//! The Pattern Steps panel: the steps in their order, each with its number in its colour, its name, an eye and how
//! many pieces it has. A click goes there. Steps change places by dragging, with the buttons below or with the
//! stacking keys; a double click or F2 renames one, and the right button opens what else there is to do.

use std::borrow::Cow;

use craft::behavior::{ColumnKey, ColumnWidth, DisplayOrder, EditEvent, IconId, ItemSource, Selection};
use craft::ui::buttons::{Button, IconButton};
use craft::ui::contract::{
    Bind, CollectionEvent, ColumnSpec, Entry, Outcome as _, Props as _, ReorderRule, Scroll, SelectMode, Show as _, ShowCollection as _,
    ShowContainer as _, ToggleColumn, clicked, request_rename,
};
use craft::ui::display::{Divider, Text};
use craft::ui::layout_components::{Row, Stack};
use craft::ui::list::{ListRow, ThumbSize, ToggleCell};
use craft::ui::menu::Menu;
use craft::ui::primitives::TextRun;
use craft::ui::runtime::env::Label;
use craft::ui::style::{DataColor, TypeRole};
use craft::ui::table::Table;
use egui::{Color32, Ui};
use serde_json::{Value, json};
use vectorcraft_tools::schnitt::{step, steps};

use super::{in_view, run, step_marks, tick, zoom_to};
use crate::VectorcraftApp;

/// The panel's id (`window.panel {panel: "patternSteps"}`).
pub const ID: &str = "patternSteps";
pub const NAME: &str = "Pattern Steps";
/// Whether the canvas shows the steps: their tags, the colours and the former shapes.
pub const COLORS: &str = "schnitt.stepColors";
pub const SHOW_COLORS: &str = "Show the Steps";
/// Whether every change makes a new step.
pub const AUTO: &str = "schnitt.autoStep";
pub const EVERY_CHANGE: &str = "Every Change Makes a New Step";

const EYE: ColumnKey = ColumnKey::new("eye");
const COLUMN: ColumnKey = ColumnKey::new("name");

/// A step in the list.
struct Line {
    /// The id of its artboard, which stays the same when the steps change places.
    id: u32,
    index: usize,
    number: usize,
    name: String,
    color: [u8; 3],
    visible: bool,
    /// None when nothing is in it.
    pieces: Option<usize>,
}

struct Lines(Vec<Line>);

impl Lines {
    fn of(app: &mut VectorcraftApp) -> Self {
        let counts = step_marks::piece_counts(app);
        let Some(doc) = app.session.active().map(|st| &st.doc) else { return Self(vec![]) };
        let all = steps::steps(doc)
            .enumerate()
            .filter_map(|(n, (index, step))| {
                let board = doc.artboards.get(index)?;
                let name = step_marks::name_of(&board.name, n + 1);
                Some(Line {
                    id: board.id,
                    index,
                    number: n + 1,
                    name,
                    color: steps::color_of(step),
                    visible: !step.hidden,
                    pieces: counts.get(index).copied().flatten(),
                })
            })
            .collect();
        Self(all)
    }

    fn with(&self, id: u32) -> Option<&Line> {
        self.0.iter().find(|l| l.id == id)
    }
}

impl DisplayOrder<u32> for Lines {
    fn len(&self) -> usize {
        self.0.len()
    }

    fn key(&self, at: usize) -> u32 {
        self.0.get(at).map_or(u32::MAX, |l| l.id)
    }

    fn text(&self, at: usize) -> Option<Cow<'_, str>> {
        self.0.get(at).map(|l| Cow::Borrowed(l.name.as_str()))
    }
}

impl ItemSource<u32> for Lines {
    fn toggled(&self, at: usize, column: &ColumnKey) -> bool {
        *column == EYE && self.0.get(at).is_some_and(|l| l.visible)
    }
}

/// `schnitt.stepColors {on?}`.
pub(crate) fn show_colors(app: &mut VectorcraftApp, p: &Value) -> Result<Value, String> {
    let on = crate::menus::opt_bool(p, "on")?.unwrap_or(!app.ui.view.step_colors);
    app.ui.view.step_colors = on;
    Ok(json!({ "on": on }))
}

/// Make a step the active one and show it.
fn go_to(app: &mut VectorcraftApp, index: usize) {
    super::step::choose(app, index);
    if let Some(around) = app.session.active().and_then(|st| st.doc.artboards.get(index)).map(|a| a.rect)
        && !in_view(app, around)
    {
        zoom_to(app, around);
    }
}

pub fn show(app: &mut VectorcraftApp, ui: &mut Ui) {
    Stack::new().label(tl!("Pattern Steps")).fill().scroll(Scroll::vertical()).show(ui, |ui, _| body(app, ui));
}

/// The tick that shows the steps on the canvas or hides them.
fn show_switch(app: &mut VectorcraftApp, ui: &mut Ui) {
    if let Some(on) = tick(ui, app.ui.view.step_colors, tl!("Show the Steps")) {
        run(app, COLORS, json!({ "on": on }));
    }
}

fn body(app: &mut VectorcraftApp, ui: &mut Ui) {
    let lines = Lines::of(app);
    let shown = app.view().map(|v| v.artboard);
    let active = lines.0.iter().position(|l| Some(l.index) == shown);
    if lines.0.is_empty() {
        Text::new(tl!("Every change to a pattern piece becomes a step of its own. The steps are listed here.")).show(ui);
    } else {
        list(app, ui, &lines, active.and_then(|n| lines.0.get(n)).map(|l| l.id));
        let last = lines.0.len() - 1;
        Row::new().show(ui, |ui, _| {
            for (icon, label, to) in [
                ("dc-arrow-up", tl!("Move Step Up"), active.and_then(|n| n.checked_sub(1))),
                ("dc-arrow-down", tl!("Move Step Down"), active.map(|n| n + 1)),
            ] {
                let to = to.filter(|n| *n <= last);
                if IconButton::new(IconId::new(icon)).label(label).enabled(to.is_some()).show(ui).response().clicked()
                    && let (Some(to), Some(l)) = (to, active.and_then(|n| lines.0.get(n)))
                {
                    place(app, l.index, to);
                }
            }
        });
    }
    show_switch(app, ui);
    if let Some(on) = tick(ui, app.session.makes_steps(), tl!("Every Change Makes a New Step")) {
        run(app, AUTO, json!({ "on": on }));
    }
    Divider::horizontal().show(ui);
    let open = app.session.active().is_some();
    let _ = Row::new().wrap(true).show(ui, |ui, _| {
        if clicked(&Button::new(tl!("New Step")).enabled(open).show(ui)) {
            new_step(app);
        }
        let into = active.filter(|n| *n > 0).and_then(|n| lines.0.get(n)).map(|l| l.index);
        if clicked(&Button::new(tl!("Merge with Step Before")).enabled(into.is_some()).show(ui))
            && let Some(index) = into
        {
            run(app, "schnitt.stepMerge", json!({ "step": index }));
        }
        if clicked(&Button::new(tl!("Export for the Booklet…")).enabled(!lines.0.is_empty()).show(ui)) {
            run(app, super::export::SAVE_FOLDER, json!({}));
        }
    });
}

/// Copies of the chosen pieces go into a new step, or without a choice everything of the active one.
fn new_step(app: &mut VectorcraftApp) {
    let ids: Vec<u64> = app.session.active().map(|st| st.selection.objects.iter().map(|id| id.0).collect()).unwrap_or_default();
    if ids.is_empty() {
        return run(app, "schnitt.step", json!({}));
    }
    match app.run("schnitt.toStep", json!({ "ids": ids, "copy": true })) {
        Ok(done) => {
            if let Some(index) = done["index"].as_u64().and_then(|i| usize::try_from(i).ok()) {
                go_to(app, index);
            }
        }
        Err(e) => app.status(e),
    }
}

/// Make the step with the artboard `index` the one at `to`, counted from 0. The active step stays the active one.
fn place(app: &mut VectorcraftApp, index: usize, to: usize) {
    let id = |app: &VectorcraftApp, index: usize| app.session.active()?.doc.artboards.get(index).map(|a| a.id);
    let shown = app.view().map(|v| v.artboard).and_then(|i| id(app, i));
    run(app, "schnitt.stepSet", json!({ "step": index, "position": to + 1 }));
    let now = app.session.active().and_then(|st| st.doc.artboards.iter().position(|a| Some(a.id) == shown));
    if let (Some(now), Some(v)) = (now, app.view_mut()) {
        v.artboard = now;
    }
}

fn list(app: &mut VectorcraftApp, ui: &mut Ui, lines: &Lines, active: Option<u32>) {
    let doc = app.session.active().map_or(0, |st| st.uid);
    let columns = vec![
        ColumnSpec::toggle(EYE, Label::Empty, ToggleColumn::default()).icon(IconId::new("eye")),
        ColumnSpec::new(COLUMN, tl!("Name"), ColumnWidth::fill(1.0)),
    ];
    let mut picked = active.map(Selection::single).unwrap_or_default();
    let out = Table::new(tl!("Pattern Steps"), columns)
        .id(ui.scope_id().with(("pattern-steps", doc)))
        .header(false)
        .select(SelectMode::Single)
        .select_all(false)
        .selection(Bind::bound(&mut picked))
        .reorder(ReorderRule::new())
        .rename(true)
        .rename_column(COLUMN)
        .rename_draft(|id| lines.with(*id).map(|l| l.name.clone()))
        .deletable(true)
        .current(active)
        .natural_height(true)
        .show_items(ui, lines, &mut |id, item| {
            let Some(line) = lines.with(*id) else { return ListRow::new(Label::Empty) };
            // What became of the pieces goes into the second line.
            let (name, rest) = line.name.split_once(": ").unwrap_or((line.name.as_str(), ""));
            let pieces = match line.pieces {
                // A draft, say, that no piece was taken from yet.
                Some(0) => crate::i18n::t("Only lines").to_string(),
                n => crate::i18n::tn(n.unwrap_or(0) as u64, "{n} pattern piece", "{n} pattern pieces").to_string(),
            };
            let detail = if rest.is_empty() { pieces } else { format!("{rest} · {pieces}") };
            let (color, number) = (line.color, line.number.to_string());
            ListRow::new(name.to_owned())
                .strong(true)
                .detail(detail)
                .toggle(ToggleCell::eye(EYE, line.visible).tooltip(tl!("Show or hide the step")))
                .thumb_inked(ThumbSize::Small, move |cx, rect, _| {
                    let [r, g, b] = color.map(|v| (f32::from(v) * 0.8) as u8);
                    let round = egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(rect.width().min(rect.height())));
                    cx.painter.circle_filled(round.center(), round.width() / 2.0, Color32::from_rgb(r, g, b));
                    cx.with_draw(|draw| {
                        let run = TextRun::new(&number).role(TypeRole::BodyStrong).data_color(DataColor::new(Color32::WHITE));
                        let layout = draw.layout(&run, f32::INFINITY);
                        draw.galley(round.center() - layout.size() / 2.0, &layout);
                    });
                    // The circle stands on the row without a frame.
                    false
                })
                .cells(item.cells())
                .row_menu()
        });
    let menu_id = out.response.id.with("step-menu");
    let list_id = out.response.id;
    for event in out.events {
        match event {
            CollectionEvent::LeadMoved { key, .. } | CollectionEvent::Picked { key, .. } | CollectionEvent::Activate(key) => {
                if let Some(l) = lines.with(key) {
                    go_to(app, l.index);
                }
            }
            CollectionEvent::Rename(edit) => {
                if let Some(rename) = edit.value()
                    && let Some(l) = lines.with(rename.key).filter(|l| l.name != rename.name.trim() && !rename.name.trim().is_empty())
                {
                    run(app, "schnitt.stepSet", json!({ "step": l.index, "name": rename.name.trim() }));
                }
            }
            CollectionEvent::Reorder(EditEvent::Commit { after, .. } | EditEvent::Set { after, .. }) => {
                if let Some(l) = lines.with(after.key).filter(|l| l.number != after.to + 1) {
                    place(app, l.index, after.to);
                }
            }
            CollectionEvent::Toggle(EditEvent::Set { after, .. } | EditEvent::Commit { after, .. }) => {
                if let Some(l) = lines.with(after.key) {
                    run(app, "schnitt.stepSet", json!({ "step": l.index, "hidden": l.visible }));
                }
            }
            CollectionEvent::Delete(keys) => {
                if let Some(l) = keys.first().and_then(|id| lines.with(*id)) {
                    remove(app, l.index);
                }
            }
            CollectionEvent::ContextMenu(request) => {
                ui.data_mut(|d| d.insert_temp(menu_id, request.key));
            }
            _ => {}
        }
    }
    let Some(id) = ui.data(|d| d.get_temp::<u32>(menu_id)) else { return };
    let Some(line) = lines.with(id) else { return ui.data_mut(|d| d.remove::<u32>(menu_id)) };
    let entries = [
        Entry::new("rename", tl!("Rename")),
        Entry::new("merge", tl!("Merge with Step Before")).enabled(line.number > 1),
        Entry::new("delete", tl!("Delete Step")),
    ];
    let menu = Menu::context(tl!("Pattern Step"), &out.response).pick(ui, &entries);
    match menu.picked.as_ref() {
        Some(&"rename") => request_rename(ui.ctx(), list_id, &id),
        Some(&"merge") => run(app, "schnitt.stepMerge", json!({ "step": line.index })),
        Some(&"delete") => remove(app, line.index),
        _ => {}
    }
    if menu.picked.is_some() || menu.closed.is_some() {
        ui.data_mut(|d| d.remove::<u32>(menu_id));
    }
}

/// Delete the step `index`; the one before it is shown then.
fn remove(app: &mut VectorcraftApp, index: usize) {
    run(app, "schnitt.stepRemove", json!({ "step": index }));
    let boards = app.session.active().map_or(0, |st| st.doc.artboards.len());
    if let Some(v) = app.view_mut()
        && v.artboard >= index
        && boards > 0
    {
        v.artboard = v.artboard.saturating_sub(1).min(boards - 1);
    }
}

/// What the Pattern Cutting panel shows for the Steps tool: the step that pieces go into.
pub(super) fn section(app: &mut VectorcraftApp, ui: &mut Ui) {
    let chosen = app.session.tool_options()["step"].as_u64().and_then(|id| u32::try_from(id).ok());
    show_switch(app, ui);
    let lines = Lines::of(app);
    match chosen.and_then(|id| lines.with(id)) {
        None => {
            Text::new(tl!("Click the name of a step, on the canvas or in the list, or one of its pieces.")).show(ui);
        }
        Some(line) => {
            Text::new(crate::i18n::fmt(tl!("Pieces go into step {n}:"), &[("n", &line.number.to_string())])).show(ui);
            Text::new(line.name.clone()).role(TypeRole::BodyStrong).show(ui);
            Text::new(tl!("Click a piece, or drag a frame around several. With Alt copies go into the step and the pieces stay where they are."))
                .show(ui);
            if clicked(&Button::new(tl!("Choose Another Step")).show(ui)) {
                super::set_options(app, step::ID, Some(json!({ "step": Value::Null })));
            }
        }
    }
}
