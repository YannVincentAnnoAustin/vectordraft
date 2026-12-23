//! The Label tool's part of the panel: what stands on a piece.

use craft::ui::buttons::ToggleButton;
use craft::ui::contract::{Bind, Props as _, Show as _, ShowContainer as _};
use craft::ui::display::Text;
use craft::ui::form::Field;
use craft::ui::layout_components::Row;
use craft::ui::text::{NumberField, TextField};
use egui::Ui;
use serde_json::{Value, json};
use vectorcraft_tools::schnitt::label::ID;

use super::{buttons, set_options};
use crate::VectorcraftApp;

/// Names and materials to choose from.
pub(super) const NAMES: [&str; 7] = ["Front Piece", "Back Piece", "Sleeve", "Facing", "Collar", "Waistband", "Pocket Piece"];
pub(super) const MATERIALS: [&str; 3] = ["Outer Fabric", "Lining Fabric", "Interfacing"];
/// The usual ways to cut a piece: how often, and how it is laid.
pub(super) const CUTS: [(&str, u64, &str); 4] =
    [("1x", 1, "plain"), ("2x", 2, "plain"), ("1x on the Fold", 1, "fold"), ("2x Mirrored", 2, "mirrored")];

pub fn label_section(app: &mut VectorcraftApp, ui: &mut Ui) {
    let o = app.session.tool_options();
    let labelled = o["label"] == true;
    let hint = if labelled {
        tl!("What you change here changes this label. Drag the label to move it. A click beside the piece lets go of it.")
    } else if o["piece"] == true {
        tl!("Choose a name for the piece. Then the label goes where you clicked.")
    } else {
        tl!("Click into a piece to label it. Click a piece that has a label to change it.")
    };
    Text::new(hint).show(ui);
    let mut set = text(ui, "Name of the Piece", "name", &o, 1);
    set = choices(ui, "name", &o, &NAMES).or(set);
    Text::new(tl!("How it is cut")).show(ui);
    let _ = Row::new().wrap(true).show(ui, |ui, _| {
        for (label, count, cut) in CUTS {
            let on = o["count"] == count && o["cut"] == cut;
            if ToggleButton::new(tl!(label), Bind::given(on)).show(ui).value().is_some() {
                set = Some(json!({ "count": count, "cut": cut }));
            }
        }
    });
    set = number(ui, "How Many Times", o["count"].as_f64(), 0).map(|v| json!({ "count": v.clamp(0.0, 99.0).round() as u64 })).or(set);
    set = text(ui, "Material of the Piece", "material", &o, 1).or(set);
    set = choices(ui, "material", &o, &MATERIALS).or(set);
    set = text(ui, "Garment Size", "garmentSize", &o, 1).or(set);
    set = text(ui, "Garment Model", "model", &o, 1).or(set);
    set = text(ui, "More Lines", "note", &o, 2).or(set);
    set = number(ui, "Height of the Letters (cm)", o["height"].as_f64(), 2).map(|v| json!({ "height": v.clamp(0.1, 20.0) })).or(set);
    set = buttons(ui, &[("Remove Label", json!({ "do": "remove" }), labelled)]).or(set);
    set_options(app, ID, set);
}

/// A field for the text `key`. It goes on the piece when the field is left or Enter is pressed;
/// until then the tool only knows it, so that a click on the canvas takes it along.
fn text(ui: &mut Ui, label: &'static str, key: &'static str, o: &Value, lines: usize) -> Option<Value> {
    let was = o[key].as_str().unwrap_or_default().to_owned();
    let field = |ui: &mut Ui| {
        let field = TextField::new(tl!(label), Bind::given(was.clone())).limit(200).id_salt(key);
        let events = if lines > 1 { field.lines(lines).show(ui).events } else { field.show(ui).events };
        let done = events.ended().is_some();
        events.landed().filter(|now| done || **now != was).map(|now| json!({ key: now, "typing": !done }))
    };
    Field::new(tl!(label)).id_salt(key).show(ui, |ui, _| field(ui)).inner.flatten()
}

/// Buttons that put a usual value into the text `key`; the one it has is pressed, and lets go of it.
fn choices(ui: &mut Ui, key: &'static str, o: &Value, all: &[&'static str]) -> Option<Value> {
    let mut set = None;
    let _ = Row::new().wrap(true).show(ui, |ui, _| {
        for label in all {
            let value = tl!(label);
            let on = o[key] == value;
            if ToggleButton::new(value, Bind::given(on)).show(ui).value().is_some() {
                set = Some(json!({ key: if on { "" } else { value } }));
            }
        }
    });
    set
}

/// A number that counts once the field is left: every value on the way would be a step to undo.
fn number(ui: &mut Ui, label: &'static str, value: Option<f64>, digits: usize) -> Option<f64> {
    let field = |ui: &mut Ui| {
        let field = NumberField::new(tl!(label), Bind::given(value)).fixed_decimals(digits).id_salt(label);
        field.show(ui).events.committed().copied().flatten()
    };
    Field::new(tl!(label)).id_salt(label).show(ui, |ui, _| field(ui)).inner.flatten()
}
