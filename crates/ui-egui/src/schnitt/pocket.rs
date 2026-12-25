//! The Pocket tool in the panel: the kind first, then what belongs to it, then the measures that matter.

use craft::ui::choice::Checkbox;
use craft::ui::contract::{Bind, Entry, Show as _, ShowContainer as _};
use craft::ui::display::Text;
use craft::ui::form::Field as Row;
use craft::ui::pickers::Select;
use egui::Ui;
use schnitt_kern::pocket::{Field, Kind, Tick};
use serde_json::{Value, json};
use vectorcraft_tools::schnitt::pocket::ID;

use super::{buttons, decimal, number, set_options};
use crate::VectorcraftApp;

/// What the panel calls the kinds.
pub(super) fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Welt => "Welt Pocket",
        Kind::SingleWelt => "Single-Welt Pocket",
        Kind::Flap => "Flap Pocket",
        Kind::Slant => "Front Opening, Slanted",
        Kind::Trousers => "Trouser Pocket, Slanted",
        Kind::Round => "Front Opening, Round",
        Kind::Square => "Front Opening, Square",
        Kind::Jeans => "Jeans Pocket at the Front",
        Kind::Patch => "Patch Pocket",
        Kind::InSeam => "Pocket in the Seam",
    }
}

pub(super) fn field_name(kind: Kind, field: Field) -> &'static str {
    match field {
        Field::Length if kind == Kind::Patch => "Width at the Top (cm)",
        Field::Length => "Length of the Opening (cm)",
        Field::Welt if kind == Kind::SingleWelt => "Width of the Broad Welt (cm)",
        Field::Welt => "Width of a Welt (cm)",
        Field::Depth => "Depth of the Bag (cm)",
        Field::Beyond => "Past the Opening (cm)",
        Field::Strip => "Width of the Strip (cm)",
        Field::FlapHeight => "Height of the Flap (cm)",
        Field::Point => "Point in the Middle, 0 for None (cm)",
        Field::Rounding => "Round Corners by (cm)",
        Field::Waist => "At the Waist, from the Corner (cm)",
        Field::Side => "At the Side Seam, from the Corner (cm)",
        Field::Curve => "Roundness of the Opening (%)",
        Field::Drop => "Straight Down (cm)",
        Field::Past => "Bag Past the Opening at the Waist (cm)",
        Field::Below => "Bag Below the Opening (cm)",
        Field::Centre => "Bag Down the Centre Front (cm)",
        Field::FromCentre => "Small Bag off the Centre Front (cm)",
        Field::TurnInWidth => "Width of the Turn-In (cm)",
        Field::FacingWidth => "Width of the Facing (cm)",
        Field::ClothWidth => "Cloth Behind the Opening (cm)",
        Field::CoinWidth => "Coin Pocket: Width (cm)",
        Field::CoinHeight => "Coin Pocket: Height (cm)",
        Field::CoinDown => "Coin Pocket: Below the Waist (cm)",
        Field::CoinSide => "Coin Pocket: off the Side Seam (cm)",
        Field::Bottom => "Width at the Bottom (cm)",
        Field::Height => "Height in the Middle (cm)",
        Field::Top => "From the Upper End of the Seam (cm)",
        Field::Wide => "Width of the Bag (cm)",
    }
}

pub(super) fn tick_name(tick: Tick) -> &'static str {
    match tick {
        Tick::Bag => "Pocket Bag",
        Tick::Strips => "Strip for the Welts",
        Tick::WeltPiece => "Welt to Be Cut",
        Tick::Doubled => "Welt Cut Double, with a Fold",
        Tick::Flap => "Pocket Flap",
        Tick::Upright => "Ends Run with the Grain",
        Tick::Flip => "Bag on the Other Side",
        Tick::SmallBag => "Small Pocket Bag",
        Tick::LargeBag => "Large Pocket Bag",
        Tick::TurnIn => "Turn-In at the Opening",
        Tick::Facing => "Facing Along the Opening",
        Tick::Cloth => "Cloth on the Large Bag",
        Tick::Coin => "Coin Pocket",
        Tick::Pieces => "Draw the Pieces Beside It",
    }
}

/// What to do next.
fn hint(kind: Kind, o: &Value) -> &'static str {
    match (o["placed"] == true, o["first"] == true) {
        (true, _) if kind.is_front() => tl!("Drag an end of the opening or type how far it is from the corner. Enter draws the pocket."),
        (true, _) => tl!("Change the measures until it is right. Enter draws the pocket."),
        (_, true) => tl!("Now click the side seam where the opening ends."),
        _ if kind == Kind::InSeam => tl!("Click the seam the pocket goes into."),
        _ if kind.is_front() => {
            tl!(
                "Click the waist where the opening begins, then the side seam where it ends. Or drag from one to the other. A click on the corner takes the measures typed here."
            )
        }
        _ => tl!("Press where the opening begins and drag the way it runs. Shift keeps it straight."),
    }
}

pub(super) fn pocket_section(app: &mut VectorcraftApp, ui: &mut Ui) {
    let o = app.session.tool_options();
    let kind = o["kind"].as_str().and_then(Kind::from_key).unwrap_or_default();
    let mut set = None;
    let kinds: Vec<Entry<&str>> = Kind::ALL.iter().map(|k| Entry::new(k.key(), tl!(kind_name(*k)).to_owned())).collect();
    Row::new(tl!("Kind of Pocket")).show(ui, |ui, _| {
        if let Some(kind) = Select::new(tl!("Kind of Pocket"), Bind::given(kind.key()), &kinds).show(ui).events.committed() {
            set = Some(json!({ "kind": kind }));
            // Chosen with the mouse, the list lets go of the keys, so that Enter draws the pocket
            // and does not open the list again.
            if ui.input(|i| i.pointer.any_released())
                && let Some(id) = ui.memory(|m| m.focused())
            {
                ui.memory_mut(|m| m.surrender_focus(id));
            }
        }
    });
    Text::new(hint(kind, &o)).show(ui);
    for (tick, _) in kind.ticks() {
        let key = tick.key();
        let on = Checkbox::new(Bind::given(o[key] == true)).label(tl!(tick_name(*tick))).show(ui).value().copied();
        set = on.map(|on| json!({ key: on })).or(set);
    }
    // The tool tells only the measures that matter with what is ticked.
    for (field, ..) in kind.fields() {
        let key = field.key();
        if let Some(now) = o[key].as_f64() {
            let digits = if *field == Field::Curve { 0 } else { 2 };
            set = number(ui, field_name(kind, *field), Some(now), digits).map(|v| json!({ key: v })).or(set);
        }
    }
    if !kind.is_drawn() {
        let placed = o["placed"] == true;
        let some = placed || o["first"] == true;
        let ready = placed && o["error"].is_null();
        set = buttons(ui, &[("Draw Pocket", json!({ "do": "draw" }), ready), ("Clear Selection", json!({ "do": "clear" }), some)]).or(set);
    }
    if let Some(open) = o["opening"].as_f64() {
        Text::new(crate::i18n::fmt(tl!("Length of the opening: {n} cm"), &[("n", &decimal(ui, open, 2))])).show(ui);
    }
    // The tool said it once; it stays true while the measures change.
    for text in ["error", "warning"].iter().filter_map(|key| o[*key].as_str()) {
        if app.session.tool_said() != Some(text) {
            Text::new(crate::i18n::msg(text)).show(ui);
        }
    }
    set_options(app, ID, set);
}

#[cfg(test)]
mod tests;
