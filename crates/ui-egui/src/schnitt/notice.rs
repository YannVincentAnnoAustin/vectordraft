//! What a pattern-cutting tool has to say: why a click did nothing, or what to do next. The status bar
//! shows it small and other messages take its place, so it stands beside the pointer, too, and at the
//! top of the panel until the tool does something.

use craft::theme::variant::Tone;
use craft::ui::contract::{Politeness, Show as _};
use craft::ui::notices::{Notice, NoticeLayout};
use egui::{Pos2, Rect, Ui, vec2};
use vectorcraft_tools::schnitt::TOOLS;

use crate::VectorcraftApp;

/// How long the message stays beside the pointer (seconds); in the panel it stays.
const STAYS: f64 = 8.0;
/// Where it is beside the pointer, and how wide it is at most (points).
const OFFSET: egui::Vec2 = vec2(18.0, 18.0);
const WIDEST: f32 = 300.0;

/// What the active pattern-cutting tool said last, in the interface's language.
fn said(app: &VectorcraftApp) -> Option<String> {
    let id = app.session.tool_id();
    let text = app.session.tool_said().filter(|_| TOOLS.iter().any(|t| t.id == id))?;
    Some(crate::i18n::msg(reason(text)))
}

/// An error without the name of the command: the user asked for nothing by that name.
pub(super) fn reason(text: &str) -> &str {
    text.strip_prefix("invalid parameters for `schnitt.").and_then(|t| t.split_once("`: ")).map_or(text, |(_, why)| why)
}

/// The message at the top of the panel.
pub(super) fn in_panel(app: &VectorcraftApp, ui: &mut Ui) {
    if let Some(text) = said(app) {
        Notice::new(Tone::Warn, text).layout(NoticeLayout::Card).announce(Politeness::Polite).show(ui);
    }
}

/// Where the message is shown beside the pointer, and since when.
#[derive(Clone)]
struct Shown {
    text: String,
    at: Pos2,
    since: f64,
}

/// The message beside the place on the canvas `rect` that was clicked.
pub(crate) fn beside_pointer(app: &VectorcraftApp, ui: &Ui, rect: Rect) {
    let id = egui::Id::unique("schnitt.notice");
    let Some(text) = said(app) else {
        ui.data_mut(|d| d.remove::<Shown>(id));
        return;
    };
    let (now, pointer, clicked) = ui.input(|i| (i.time, i.pointer.latest_pos(), i.pointer.any_pressed() || i.pointer.any_released()));
    let old = ui.data(|d| d.get_temp::<Shown>(id)).filter(|s| s.text == text);
    let pointer = pointer.filter(|p| rect.contains(*p));
    let shown = match (old, pointer) {
        // Said again: beside the new place.
        (Some(_), Some(at)) if clicked => Shown { text, at, since: now },
        (Some(old), _) => old,
        (None, Some(at)) => Shown { text, at, since: now },
        // The panel or a key brought it up; the panel shows it.
        (None, None) => return,
    };
    ui.data_mut(|d| d.insert_temp(id, shown.clone()));
    let left = shown.since + STAYS - now;
    if left <= 0.0 {
        return;
    }
    ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(left));
    egui::Area::new(id.with("area")).order(egui::Order::Foreground).interactable(false).fixed_pos(shown.at + OFFSET).constrain_to(rect).show(
        ui.ctx(),
        |ui| {
            ui.set_max_width(WIDEST);
            Notice::new(Tone::Warn, shown.text).layout(NoticeLayout::Card).show(ui);
        },
    );
}
