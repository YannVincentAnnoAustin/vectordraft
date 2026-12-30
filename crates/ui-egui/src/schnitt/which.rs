//! Which pieces the windows take in a pattern kept in steps: the newest state of every piece, or those of one step.

use craft::ui::contract::{Bind, Entry, Show as _, ShowContainer as _};
use craft::ui::form::Field;
use craft::ui::pickers::Select;
use egui::Ui;
use serde_json::{Value, json};
use vectorcraft_tools::schnitt::steps;

use crate::VectorcraftApp;

/// A step that can be chosen.
pub(super) struct Choice {
    /// The id of its artboard, which stays when steps come and go.
    pub id: u32,
    pub index: usize,
    /// Its number and name.
    pub name: String,
}

/// The steps of the active document that can be chosen: all but the hidden ones. None without steps.
pub(super) fn steps_of(app: &VectorcraftApp) -> Vec<Choice> {
    let Some(st) = app.session.active() else { return vec![] };
    let choice = |(n, (index, step)): (usize, (usize, vectorcraft_doc::Step))| {
        let board = st.doc.artboards.get(index).filter(|_| !step.hidden)?;
        Some(Choice { id: board.id, index, name: format!("{}. {}", n + 1, board.name) })
    };
    steps::steps(&st.doc).enumerate().filter_map(choice).collect()
}

/// The steps to choose from. With a single one there is no choice: it has the newest state of every piece.
pub(super) fn choices(app: &VectorcraftApp) -> Vec<Choice> {
    let all = steps_of(app);
    if all.len() > 1 { all } else { vec![] }
}

/// Where the step chosen in the panel is kept while the program runs, with the document it is in.
fn id() -> egui::Id {
    egui::Id::unique("schnitt.which")
}

/// The index of the artboard of the step chosen in the panel; none for the newest state of every piece.
pub(super) fn chosen(app: &VectorcraftApp) -> Option<usize> {
    let doc = app.session.active()?.uid;
    let (of, board) = app.ui_ctx.as_ref()?.data(|d| d.get_temp::<(u64, u32)>(id()))?;
    steps_of(app).into_iter().find(|c| of == doc && c.id == board).map(|c| c.index)
}

/// `p` with the step chosen in the panel, when it names none.
pub(super) fn with_step(app: &VectorcraftApp, mut p: Value) -> Value {
    if p.get("step").is_none()
        && let Some(step) = chosen(app)
    {
        p["step"] = json!(step);
    }
    p
}

/// The field that chooses, in a document with steps.
pub(super) fn field(app: &mut VectorcraftApp, ui: &mut Ui) {
    let all = choices(app);
    let Some(doc) = app.session.active().map(|d| d.uid).filter(|_| !all.is_empty()) else { return };
    let now = chosen(app);
    let at = now.and_then(|step| all.iter().position(|c| c.index == step)).map_or(0, |i| i + 1);
    let mut entries = vec![Entry::new(0, tl!("Newest State of Every Piece").to_owned())];
    entries.extend(all.iter().enumerate().map(|(i, c)| Entry::new(i + 1, c.name.clone())));
    Field::new(tl!("Pieces")).show(ui, |ui, _| {
        let out = Select::new(tl!("Pieces"), Bind::given(at), &entries).show(ui);
        if let Some(i) = out.events.committed() {
            let board = i.checked_sub(1).and_then(|i| all.get(i)).map(|c| c.id);
            ui.data_mut(|d| match board {
                Some(board) => {
                    d.insert_temp(id(), (doc, board));
                }
                None => d.remove::<(u64, u32)>(id()),
            });
        }
    });
}
