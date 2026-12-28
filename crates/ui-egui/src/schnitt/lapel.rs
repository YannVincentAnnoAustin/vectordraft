//! The panel's section for the Lapel Collar tool.

use craft::ui::contract::{Bind, Entry, Show as _, ShowContainer as _};
use craft::ui::display::Text;
use craft::ui::form::Field;
use craft::ui::pickers::Select;
use egui::Ui;
use serde_json::json;
use vectorcraft_tools::schnitt::lapel;

use super::{buttons, decimal, let_go_after_click, number, set_options};
use crate::VectorcraftApp;

/// The shapes of a lapel by the names the panel gives them.
pub(super) const SHAPES: [(&str, &str); 2] = [("notched", "Falling Lapel"), ("peaked", "Peaked Lapel")];

/// The measures in the order of the panel.
pub(super) const FIELDS: [(&str, &str); 16] = [
    ("Lapel Begins Below the Neck (cm)", "at"),
    ("Overlap (cm)", "overlap"),
    ("Lapel Width (cm)", "width"),
    ("Lapel's Upper Edge (cm)", "notch"),
    ("Collar Seam Below the Shoulder (cm)", "gorge"),
    ("Collar Height (cm)", "collar"),
    ("Stand Height (cm)", "stand"),
    ("Collar's Front Edge (cm)", "point"),
    ("Longer Outer Edge by (cm)", "spring"),
    ("Roll Allowance (cm)", "roll"),
    ("Rounded Corners (cm)", "round"),
    ("Widen the Neck by (cm)", "wider"),
    ("Width of the Facing (cm)", "facing"),
    ("Facing on the Shoulder (cm)", "shoulder"),
    ("Between Buttons (cm)", "spacing"),
    ("Buttonhole (cm)", "hole"),
];

pub(super) fn lapel_section(app: &mut VectorcraftApp, ui: &mut Ui) {
    let o = app.session.tool_options();
    let (neck, ready) = (o["neck"].as_f64(), o["ready"] == true);
    let step = match (neck, ready) {
        (None, _) => tl!("Click the neck of the back. It tells how long the collar is."),
        (Some(_), false) => tl!("Now click the straight front edge where the lapel begins."),
        _ => tl!("Set the measures. Enter draws lapel, collar and facing."),
    };
    Text::new(step).show(ui);
    let mut set = None;
    let shape = SHAPES.iter().map(|(key, _)| *key).find(|key| o["shape"] == *key).unwrap_or("notched");
    let shapes: Vec<Entry<&str>> = SHAPES.iter().map(|(key, name)| Entry::new(*key, tl!(name).to_owned())).collect();
    Field::new(tl!("Kind of Lapel")).show(ui, |ui, _| {
        if let Some(shape) = Select::new(tl!("Kind of Lapel"), Bind::given(shape), &shapes).show(ui).events.committed() {
            set = Some(json!({ "shape": shape }));
            let_go_after_click(ui);
        }
    });
    for (label, key) in FIELDS {
        if key == "spacing"
            && let Some(v) = number(ui, "Buttons", o["buttons"].as_f64(), 0)
        {
            set = Some(json!({ "buttons": v }));
        }
        if let Some(v) = number(ui, label, o[key].as_f64(), 2) {
            set = Some(json!({ key: v }));
        }
    }
    let all = [("Draw Lapel Collar", json!({ "do": "draw" }), ready), ("Clear Selection", json!({ "do": "clear" }), neck.is_some())];
    set = buttons(ui, &all).or(set);
    for (text, v) in [(tl!("Half of the back neck: {n} cm"), neck), (tl!("Collar seam, half: {n} cm"), o["seam"].as_f64())] {
        if let Some(v) = v {
            Text::new(crate::i18n::fmt(text, &[("n", &decimal(ui, v, 1))])).show(ui);
        }
    }
    if let Some(e) = o["error"].as_str().filter(|text| app.session.tool_said() != Some(text)) {
        Text::new(crate::i18n::msg(e)).show(ui);
    }
    set_options(app, lapel::ID, set);
}
