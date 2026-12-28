//! The Set Point and the Curve tool's parts of the panel.

use crate::VectorcraftApp;
use craft::ui::contract::Show as _;
use craft::ui::display::Text;
use egui::Ui;

pub fn point_section(app: &VectorcraftApp, ui: &mut Ui) {
    let step = match app.session.tool_options()["step"].as_str() {
        Some("at") => tl!("2. Click the line, about where the new point goes."),
        Some("distance") => tl!("3. Type the distance beside the pointer and press Enter. Esc cancels."),
        _ => tl!("1. Click where the distance is measured from."),
    };
    Text::new(step).show(ui);
    Text::new(tl!("The distance runs along the line, past its corners, too.")).show(ui);
    Text::new(tl!("Both clicks catch on points, ends and crossings. A free point or a crossing on the line becomes a point of the line.")).show(ui);
    kinds(ui);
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
