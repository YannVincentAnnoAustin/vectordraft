//! The Round Out Lines tool's part of the panel: how round, and how long before and after.

use craft::ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _};
use craft::ui::display::Text;
use craft::ui::form::{Field, SliderField, SliderFieldLayout};
use craft::ui::pickers::Select;
use egui::Ui;
use serde_json::{Value, json};
use vectorcraft_tools::schnitt::smooth::{ID, WAYS};

use super::{buttons, decimal, set_options};
use crate::VectorcraftApp;

/// What the ways are called, in the order of [`WAYS`].
pub(super) const WAY_NAMES: [&str; 3] = ["Automatic", "One After the Other", "Beside Each Other"];

pub fn smooth_section(app: &mut VectorcraftApp, ui: &mut Ui) {
    let o = app.session.tool_options();
    let picked = o["picked"].as_u64().unwrap_or(0);
    let hint = match picked {
        0 => tl!("Click two lines. One rounded line takes their place."),
        1 => tl!("Now click the second line."),
        _ => tl!("The green line is the new one. Enter puts it there."),
    };
    Text::new(hint).show(ui);
    let mut set = None;
    let names: Vec<Entry<&str>> = WAYS.iter().zip(WAY_NAMES).map(|(way, name)| Entry::new(*way, tl!(name).to_owned())).collect();
    let now = WAYS.into_iter().find(|w| o["way"] == *w).unwrap_or(WAYS[0]);
    Field::new(tl!("The Lines Lie")).show(ui, |ui, _| {
        if let Some(way) = Select::new(tl!("The Lines Lie"), Bind::given(now), &names).show(ui).events.committed() {
            set = Some(json!({ "way": way }));
            super::let_go_after_click(ui);
        }
    });
    // Between two lines there is only one middle.
    let along = o["found"] != "between" && now != "between";
    let roundness = o["roundness"].as_f64().unwrap_or_default();
    let label = tl!("Roundness");
    let events = Field::new(label).id_salt("schnitt-roundness").enabled(along).show(ui, |ui, _| {
        let slider = SliderField::new(label, Bind::given(roundness), 0.0..=100.0).layout(SliderFieldLayout::Inline).step(1.0);
        slider.enabled(along).show(ui).edit.events
    });
    if let Some(v) = events.inner.and_then(|e| e.value().copied()) {
        set = Some(json!({ "roundness": v }));
    }
    Text::new(tl!("Low keeps the line near the old ones, high makes it rounder.")).show(ui);
    let lengths: Vec<f64> = o["lengths"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
    if let (&[a, b], Some(after)) = (lengths.as_slice(), o["after"].as_f64()) {
        let [a, b, sum, after] = [a, b, a + b, after].map(|v| decimal(ui, v, 2));
        let before = if o["found"] == "between" {
            crate::i18n::fmt(tl!("Before: {a} cm and {b} cm"), &[("a", &a), ("b", &b)])
        } else {
            crate::i18n::fmt(tl!("Before: {n} cm"), &[("n", &sum)])
        };
        Text::new(before).show(ui);
        Text::new(crate::i18n::fmt(tl!("After: {n} cm"), &[("n", &after)])).show(ui);
    }
    let all = [("Done", json!({ "do": "apply" }), picked > 1), ("Clear Selection", json!({ "do": "clear" }), picked > 0)];
    set = buttons(ui, &all).or(set);
    set_options(app, ID, set);
}

/// `text` as our tool writes it on the canvas ("Before: 12.30 cm"), in the interface language; `number`
/// writes the length.
pub(super) fn length_text(text: &str, number: impl Fn(&str) -> Option<String>) -> Option<String> {
    let (what, length) = text.split_once(": ")?;
    let n = number(length.strip_suffix(" cm")?)?;
    let said = match what {
        "Before" => tl!("Before: {n} cm"),
        "After" => tl!("After: {n} cm"),
        _ => return None,
    };
    Some(crate::i18n::fmt(said, &[("n", &n)]))
}
