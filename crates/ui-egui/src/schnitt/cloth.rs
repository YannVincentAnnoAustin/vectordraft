//! How much cloth the pieces need, and the list of the pieces for the booklet.

use craft::ui::buttons::Button;
use craft::ui::choice::Checkbox;
use craft::ui::contract::{Bind, Props as _, Show as _, clicked};
use craft::ui::display::{Divider, Text};
use craft::ui::style::TypeRole;
use egui::Ui;
use serde_json::{Value, json};

use super::{decimal, number, which};
use crate::VectorcraftApp;

/// The document's state and the chosen step that something was worked out for.
type Asked = (u64, u64, Option<usize>);

/// What is asked and what came of it, with the document it was worked out for.
#[derive(Clone)]
struct Cloth {
    width: f64,
    nap: bool,
    said: Option<(Asked, Value)>,
}

impl Default for Cloth {
    fn default() -> Self {
        Self { width: 140.0, nap: false, said: None }
    }
}

pub(super) fn section(app: &mut VectorcraftApp, ui: &mut Ui) {
    let id = egui::Id::unique("schnitt.cloth");
    let mut now: Cloth = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    Divider::horizontal().show(ui);
    Text::new(tl!("Cloth Needed")).role(TypeRole::BodyStrong).show(ui);
    if let Some(v) = number(ui, "Cloth Width (cm)", Some(now.width), 1) {
        (now.width, now.said) = (v.clamp(10.0, 1000.0), None);
    }
    if let Some(on) = Checkbox::new(Bind::given(now.nap)).label(tl!("All Pieces the Same Way Up (Nap, Pattern)")).show(ui).value().copied() {
        (now.nap, now.said) = (on, None);
    }
    let step = which::chosen(app);
    let at = app.session.active().map(|d| (d.uid, d.revision, step));
    let p = which::with_step(app, json!({ "width": now.width, "nap": now.nap }));
    if clicked(&Button::new(tl!("Work Out the Cloth")).enabled(at.is_some()).show(ui)) {
        let said = app.run("schnitt.cloth", p.clone()).unwrap_or_else(|e| json!({ "error": e }));
        now.said = at.map(|at| (at, said));
        super::let_go_after_click(ui);
    }
    let said = now.said.as_ref().filter(|(when, _)| Some(*when) == at).map(|(_, said)| said.clone());
    if let Some(e) = said.as_ref().and_then(|s| s["error"].as_str()) {
        Text::new(crate::i18n::msg(super::notice::reason(e))).show(ui);
    }
    for m in said.iter().flat_map(|s| s["materials"].as_array().into_iter().flatten()) {
        let of = |key: &str| m[key].as_f64().unwrap_or_default();
        // Cloth is bought in steps of 5 cm.
        let metres = decimal(ui, (of("length") / 5.0 - 1e-6).ceil() * 0.05, 2);
        let (width, pieces) = (decimal(ui, of("width"), 1), of("pieces").to_string());
        let args = [("material", m["material"].as_str().unwrap_or_default()), ("m", metres.as_str()), ("w", width.as_str()), ("n", pieces.as_str())];
        Text::new(crate::i18n::fmt(tl!("{material}: {m} m, {w} cm wide ({n} cut pieces)"), &args)).show(ui);
    }
    Text::new(tl!("In one layer. Each piece counts as often as its label says; one on the fold counts whole.")).show(ui);
    if clicked(&Button::new(tl!("Parts List on a Page of Its Own")).enabled(at.is_some()).show(ui)) {
        super::run(app, "schnitt.partsList", p);
        super::let_go_after_click(ui);
    }
    ui.data_mut(|d| d.insert_temp(id, now));
}
