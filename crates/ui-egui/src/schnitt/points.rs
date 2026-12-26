//! The Set Point and the Curve tool's parts of the panel.

use craft::ui::contract::Show as _;
use craft::ui::display::Text;
use egui::Ui;
use serde_json::json;
use vectorcraft_tools::schnitt::point::ID;

use super::{number, set_options};
use crate::VectorcraftApp;

pub fn point_section(app: &mut VectorcraftApp, ui: &mut Ui) {
    Text::new(tl!("Point at a line: the orange number is the distance from the nearest corner. Click to put the point there.")).show(ui);
    let o = app.session.tool_options();
    let set = number(ui, "Distance (cm)", o["distance"].as_f64(), 2).map(|v| json!({ "distance": v }));
    Text::new(tl!("Or type the distance while you point at the line, and press Enter.")).show(ui);
    kinds(ui);
    set_options(app, ID, set);
}

pub fn curve_section(ui: &mut Ui) {
    Text::new(tl!("Click a line to see its handles. Drag a round point or a handle to bend the line.")).show(ui);
    kinds(ui);
}

/// What the two kinds of point are, and how one becomes the other.
fn kinds(ui: &mut Ui) {
    Text::new(tl!("A square point divides the line. A round one only shapes the curve; only the Curve tool shows and moves it.")).show(ui);
    Text::new(tl!("Right-click a point to change it from one to the other.")).show(ui);
}
