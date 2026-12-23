//! Pattern cutting in the interface: the Pattern Cutting menu and the panel of the same name, which
//! chooses the tools and holds the active one's values and buttons. Values go to the tool through
//! `tool.setOption`; the tool turns the piece at once.

use std::borrow::Cow;

use craft::behavior::IconId;
use craft::menu::Node;
use craft::ui::buttons::{Button, ToggleButton};
use craft::ui::choice::Checkbox;
use craft::ui::contract::{Bind, Entry, Props as _, Scroll, Show as _, ShowContainer as _, Sizing, clicked};
use craft::ui::display::{Divider, Text};
use craft::ui::form::Field;
use craft::ui::layout_components::{Row, Stack};
use craft::ui::pickers::Select;
use craft::ui::runtime::env::Env;
use craft::ui::style::Variant;
use craft::ui::text::{NumberField, TextField};
use egui::Ui;
use serde_json::{Value, json};
use vectorcraft_tools::Overlay;
use vectorcraft_tools::schnitt::{TOOLS, allowance, copy, facing, marks, placket, pocket, seams, split, spread, turn, unfold};

use crate::VectorcraftApp;
use crate::menus::{Sep, c, cp};

/// The panel's id (`window.panel {panel: "schnitt"}`).
pub const ID: &str = "schnitt";
/// The panel's and the menu's name.
pub const NAME: &str = "Pattern Cutting";
/// Chooses a pattern-cutting tool and shows the panel.
pub const COMMAND: &str = "schnitt.tool";

/// The Pattern Cutting menu.
pub fn menu() -> Vec<Node> {
    let mut items: Vec<Node> = TOOLS.iter().map(|t| cp(t.label, COMMAND, json!({ "tool": t.id }))).collect();
    items.extend([
        Sep,
        c("New Step", "schnitt.step"),
        c("Lay Out Pieces", "schnitt.layout"),
        c("Insert Test Piece", "schnitt.testPiece"),
        Sep,
        cp("Pattern Cutting Panel", "window.panel", json!({ "panel": ID })),
    ]);
    items
}

/// `schnitt.tool {tool}`: choose the tool and show the panel with its values.
pub fn open(app: &mut VectorcraftApp, p: &Value) -> Result<Value, String> {
    let tool = p.get("tool").and_then(Value::as_str).unwrap_or(turn::ID);
    if !TOOLS.iter().any(|t| t.id == tool) {
        return Err(format!("`{tool}` is not a pattern-cutting tool"));
    }
    app.try_select_tool(tool)?;
    crate::panel_docking::reveal_panel(app, ID)
}

fn run(app: &mut VectorcraftApp, id: &str, p: Value) {
    if let Err(e) = app.run(id, p) {
        app.status(e);
    }
}

/// Show the artboard that command `id` made: the next step, the first sheet laid out, or a test piece's.
pub(crate) fn follow(app: &mut VectorcraftApp, id: &str, done: &Value) {
    let index = match id {
        "schnitt.step" | "schnitt.testPiece" => &done["index"],
        "schnitt.layout" => &done["artboards"][0]["index"],
        _ => return,
    };
    if index.is_u64() && app.view().is_some() {
        crate::menus::run_ui_command(app, "view.goToArtboard", &json!({ "index": index }));
    }
}

pub fn show(app: &mut VectorcraftApp, ui: &mut Ui) {
    Stack::new().label(tl!("Pattern Cutting")).fill().scroll(Scroll::vertical()).show(ui, |ui, _| body(app, ui));
}

fn body(app: &mut VectorcraftApp, ui: &mut Ui) {
    let active = app.session.tool_id().to_owned();
    for t in TOOLS {
        let button = ToggleButton::new(tl!(t.label), Bind::given(active == t.id)).icon(IconId::new(t.icon)).sizing(Sizing::FillWidth);
        if button.show(ui).value().is_some() {
            run(app, "tool.select", json!({ "tool": t.id }));
        }
    }
    Divider::horizontal().show(ui);
    match active.as_str() {
        turn::ID => turn_section(app, ui),
        copy::ID => copy_section(app, ui),
        split::ID => split_section(app, ui),
        spread::ID => spread_section(app, ui),
        unfold::ID => {
            Text::new(tl!("Click the straight edge that lies on the fold: the half piece becomes a whole one.")).show(ui);
        }
        seams::ID => seams_section(app, ui),
        allowance::ID => allowance_section(app, ui),
        marks::ID => marks_section(app, ui),
        facing::ID => facing_section(app, ui),
        placket::ID => placket_section(app, ui),
        pocket::ID => pocket_section(app, ui),
        _ => {
            Text::new(tl!("Choose a tool.")).show(ui);
        }
    }
    Divider::horizontal().show(ui);
    if clicked(&Button::new(tl!("New Step")).show(ui)) {
        run(app, "schnitt.step", json!({}));
    }
    Text::new(tl!("Copies the artboard, so that you go on beside the step before.")).show(ui);
    Divider::horizontal().show(ui);
    layout_section(app, ui);
}

/// The sheets to lay pieces out on; the last two take the width typed.
const SHEETS: [&str; 6] = ["A0", "A1", "A2", "A3", "roll", "cloth"];

/// What is chosen for laying out, kept while the program runs.
#[derive(Clone, Copy, PartialEq)]
struct Paper {
    sheet: usize,
    /// The widths of the roll and of the cloth (cm).
    roll: f64,
    cloth: f64,
}

fn layout_section(app: &mut VectorcraftApp, ui: &mut Ui) {
    let id = egui::Id::unique("schnitt.paper");
    let before = ui.data(|d| d.get_temp(id)).unwrap_or(Paper { sheet: 0, roll: 84.1, cloth: 140.0 });
    let mut paper = before;
    let entries: Vec<Entry<usize>> = SHEETS
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let name = match *s {
                "roll" => tl!("Paper Roll").to_owned(),
                "cloth" => tl!("Cloth, Grain Lengthwise").to_owned(),
                size => size.to_owned(),
            };
            Entry::new(i, name)
        })
        .collect();
    Field::new(tl!("Sheet")).show(ui, |ui, _| {
        let out = Select::new(tl!("Sheet"), Bind::given(paper.sheet), &entries).show(ui);
        if let Some(i) = out.events.committed() {
            paper.sheet = *i;
        }
    });
    let width = match SHEETS.get(paper.sheet) {
        Some(&"roll") => Some(&mut paper.roll),
        Some(&"cloth") => Some(&mut paper.cloth),
        _ => None,
    };
    if let Some(width) = width
        && let Some(v) = number(ui, "Sheet Width (cm)", Some(*width), 1)
    {
        *width = v;
    }
    if paper != before {
        ui.data_mut(|d| d.insert_temp(id, paper));
    }
    if clicked(&Button::new(tl!("Lay Out Pieces")).show(ui)) {
        let p = match SHEETS.get(paper.sheet) {
            Some(&"roll") => json!({ "width": paper.roll }),
            Some(&"cloth") => json!({ "width": paper.cloth, "turns": "half" }),
            size => json!({ "sheet": size }),
        };
        run(app, "schnitt.layout", p);
    }
    Text::new(tl!("Takes the pieces you selected, or all of the artboard. They are copied onto new artboards.")).show(ui);
}

/// Hand `values` to the tool, when the panel changed any.
fn set_options(app: &mut VectorcraftApp, tool: &str, values: Option<Value>) {
    if let Some(values) = values {
        run(app, "tool.setOption", json!({ "tool": tool, "values": values }));
    }
}

/// A row of buttons, each with what it asks the tool for; the one clicked in this pass.
fn buttons(ui: &mut Ui, all: &[(&'static str, Value, bool)]) -> Option<Value> {
    let mut set = None;
    let _ = Row::new().wrap(true).show(ui, |ui, _| {
        for (label, value, enabled) in all {
            if clicked(&Button::new(tl!(label)).enabled(*enabled).show(ui)) {
                set = Some(value.clone());
            }
        }
    });
    set
}

fn copy_section(app: &mut VectorcraftApp, ui: &mut Ui) {
    let o = app.session.tool_options();
    let mut set = None;
    Text::new(tl!("Click the areas that make the piece, or drag across them. Enter copies them out.")).show(ui);
    let lines = o["lines"] == true;
    if let Some(on) = Checkbox::new(Bind::given(lines)).label(tl!("Copy the Lines Inside Too")).show(ui).value().copied() {
        set = Some(json!({ "lines": on }));
    }
    let some = o["areas"].as_u64().unwrap_or(0) > 0;
    set = buttons(ui, &[("Copy Out", json!({ "do": "copy" }), some), ("Clear Selection", json!({ "do": "clear" }), some)]).or(set);
    set_options(app, copy::ID, set);
}

fn split_section(app: &mut VectorcraftApp, ui: &mut Ui) {
    let o = app.session.tool_options();
    Text::new(tl!("Drag from edge to edge, or click a line that you drew over the piece from edge to edge.")).show(ui);
    let set = number(ui, "Distance Apart (cm)", o["gap"].as_f64(), 2).map(|v| json!({ "gap": v }));
    set_options(app, split::ID, set);
}

fn spread_section(app: &mut VectorcraftApp, ui: &mut Ui) {
    let o = app.session.tool_options();
    let drawn = o["lines"].as_u64().unwrap_or(0);
    Text::new(tl!("Drag a line over the piece from edge to edge. Every further drag adds a line.")).show(ui);
    let mut set = number(ui, "Opening at the Start (cm)", o["atStart"].as_f64(), 2).map(|v| json!({ "atStart": v }));
    set = number(ui, "Opening at the End (cm)", o["atEnd"].as_f64(), 2).map(|v| json!({ "atEnd": v })).or(set);
    Text::new(tl!("0 is the point to turn around. Less than 0 lets the parts overlap.")).show(ui);
    if drawn == 2 {
        set = number(ui, "Lines, Evenly Spread", o["count"].as_f64(), 0).map(|v| json!({ "count": v })).or(set);
    }
    let round = Checkbox::new(Bind::given(o["round"] == true)).label(tl!("Round the Edge Across the Gaps")).show(ui).value().copied();
    if let Some(on) = round {
        set = Some(json!({ "round": on }));
    }
    let some = drawn > 0;
    let all = [
        ("Spread", json!({ "do": "open" }), some),
        ("Remove Last Line", json!({ "do": "back" }), some),
        ("Clear Selection", json!({ "do": "clear" }), some),
    ];
    set = buttons(ui, &all).or(set);
    if some {
        Text::new(tl!("Click the part that stays where it is. Enter opens the piece.")).show(ui);
    }
    set_options(app, spread::ID, set);
}

fn seams_section(app: &mut VectorcraftApp, ui: &mut Ui) {
    let o = app.session.tool_options();
    let lengths: Vec<f64> = o["lengths"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
    Text::new(tl!("Click the first seam, then the second. Shift-click adds the seam beside it.")).show(ui);
    let mut set = None;
    let fmt = |ui: &Ui, text: &str, v: f64| crate::i18n::fmt(text, &[("n", &decimal(ui, v, 2))]);
    if let Some(a) = lengths.first() {
        let text = fmt(ui, tl!("First seam: {n} cm"), *a);
        Text::new(text).show(ui);
    }
    if let (Some(a), Some(b)) = (lengths.first(), lengths.get(1)) {
        let second = fmt(ui, tl!("Second seam: {n} cm"), *b);
        Text::new(second).show(ui);
        let difference = fmt(ui, tl!("Difference: {n} cm"), (a - b).abs());
        Text::new(difference).show(ui);
        // The one that changes is named by what happens to it.
        let (longer, shorter) = if a > b { ("first", "second") } else { ("second", "first") };
        let differ = (a - b).abs() > 1e-6;
        let all = [("Lengthen the Shorter Seam", json!({ "do": shorter }), differ), ("Shorten the Longer Seam", json!({ "do": longer }), differ)];
        set = buttons(ui, &all);
    } else if let Some(a) = lengths.first() {
        set = number(ui, "New Length (cm)", Some(*a), 2).map(|v| json!({ "length": v }));
    }
    if !lengths.is_empty() {
        set = buttons(ui, &[("Move the Other End", json!({ "do": "flip" }), true), ("Clear Selection", json!({ "do": "clear" }), true)]).or(set);
        Text::new(tl!("The square marks the end that moves.")).show(ui);
    }
    set_options(app, seams::ID, set);
}

fn marks_section(app: &mut VectorcraftApp, ui: &mut Ui) {
    let o = app.session.tool_options();
    let mut set = None;
    for (label, kind) in [("Notch", "notch"), ("Grain Line", "grain"), ("Label", "label")] {
        if ToggleButton::new(tl!(label), Bind::given(o["kind"] == kind)).sizing(Sizing::FillWidth).show(ui).value().is_some() {
            set = Some(json!({ "kind": kind }));
        }
    }
    let text = match o["kind"].as_str() {
        Some("grain") => tl!("Click inside a piece: the grain line runs lengthwise. Drag to give it another direction."),
        Some("label") => tl!("Type the label and click where it goes on the piece. The first line names the piece."),
        _ => tl!("Click a seam to set a notch. Click a notch to take it away."),
    };
    Text::new(text).show(ui);
    if o["kind"] == "notch" {
        set = number(ui, "Distance from the Corner (cm)", o["distance"].as_f64(), 2).map(|v| json!({ "distance": v })).or(set);
        Text::new(tl!("Counted from the nearer end of the seam. 0 puts the notch where you click.")).show(ui);
    }
    if o["kind"] == "label" {
        let was = o["text"].as_str().unwrap_or_default();
        let mut now = was.to_owned();
        Field::new(tl!("Label")).show(ui, |ui, _| {
            TextField::new(tl!("Label"), Bind::bound(&mut now)).lines(3).show(ui);
        });
        if now != was {
            set = Some(json!({ "text": now }));
        }
        let presets = [
            ("Cut 2, Mirrored", json!({ "text": with_line(was, tl!("Cut 2, Mirrored")) }), true),
            ("Cut 1 on the Fold", json!({ "text": with_line(was, tl!("Cut 1 on the Fold")) }), true),
        ];
        set = buttons(ui, &presets).or(set);
    }
    set_options(app, marks::ID, set);
}

fn facing_section(app: &mut VectorcraftApp, ui: &mut Ui) {
    let o = app.session.tool_options();
    Text::new(tl!("Click a seam: the strip along it becomes a facing of its own. The piece stays as it is.")).show(ui);
    let set = number(ui, "Width (cm)", o["width"].as_f64(), 2).map(|v| json!({ "width": v }));
    set_options(app, facing::ID, set);
}

fn placket_section(app: &mut VectorcraftApp, ui: &mut Ui) {
    let o = app.session.tool_options();
    Text::new(tl!("Set the measures, then click the straight centre front.")).show(ui);
    let mut set = None;
    let mut field = |ui: &mut Ui, label: &'static str, key: &'static str, digits: usize| {
        if let Some(v) = number(ui, label, o[key].as_f64(), digits) {
            set = Some(json!({ key: v }));
        }
    };
    field(ui, "Overlap (cm)", "overlap", 2);
    field(ui, "Width of the Facing (cm)", "facing", 2);
    field(ui, "Facing on the Shoulder (cm)", "shoulder", 2);
    let on = Checkbox::new(Bind::given(o["attached"] == true)).label(tl!("Facing Cut in One")).show(ui).value().copied();
    field(ui, "Buttons", "buttons", 0);
    field(ui, "First Button from the Top (cm)", "first", 2);
    field(ui, "Between Buttons (cm)", "spacing", 2);
    field(ui, "Buttonhole (cm)", "hole", 2);
    let set = on.map(|on| json!({ "attached": on })).or(set);
    set_options(app, placket::ID, set);
}

fn pocket_section(app: &mut VectorcraftApp, ui: &mut Ui) {
    let o = app.session.tool_options();
    Text::new(tl!("Press where the opening begins and drag the way it runs. Shift keeps it straight.")).show(ui);
    let mut set = None;
    for (label, key) in [
        ("Length of the Opening (cm)", "length"),
        ("Width of a Welt (cm)", "welt"),
        ("Depth of the Bag (cm)", "depth"),
        ("Past the Opening (cm)", "beyond"),
        ("Width of the Strip (cm)", "strip"),
    ] {
        set = number(ui, label, o[key].as_f64(), 2).map(|v| json!({ key: v })).or(set);
    }
    for (label, key) in [("Bag on the Other Side", "flip"), ("Draw Bag and Strip as Pieces", "pieces")] {
        let on = Checkbox::new(Bind::given(o[key] == true)).label(tl!(label)).show(ui).value().copied();
        set = on.map(|on| json!({ key: on })).or(set);
    }
    set_options(app, pocket::ID, set);
}

/// `text` with `line` as its last one.
fn with_line(text: &str, line: &str) -> String {
    let text = text.trim_end();
    if text.is_empty() { line.to_owned() } else { format!("{text}\n{line}") }
}

fn allowance_section(app: &mut VectorcraftApp, ui: &mut Ui) {
    let o = app.session.tool_options();
    if o["piece"] != true {
        Text::new(tl!("Click a piece, then the seams that get another width. Shift-click takes more seams.")).show(ui);
        return;
    }
    let taken = o["seams"].as_u64().unwrap_or(0);
    if taken == 0 {
        Text::new(tl!("The width goes to all seams.")).show(ui);
    } else {
        let text = crate::i18n::fmt(tl!("The width goes to the seams you chose: {n}"), &[("n", &taken.to_string())]);
        Text::new(text).show(ui);
    }
    let hem = o["hem"] == true;
    let width = |v: f64, hem: bool| if hem { json!({ "hemWidth": v }) } else { json!({ "width": v }) };
    let mut set = number(ui, "Width (cm)", o["width"].as_f64(), 2).map(|v| width(v, hem));
    let folded = Checkbox::new(Bind::given(hem)).label(tl!("Folded Over as a Hem")).show(ui).value().copied();
    if let Some(on) = folded {
        set = Some(json!({ "hem": on }));
    }
    let presets = [
        ("Neck, Armhole 1 cm", width(1.0, false), true),
        ("Shoulder, Side 1.5 cm", width(1.5, false), true),
        ("Sleeve Hem 3 cm", width(3.0, true), true),
        ("Dress Hem 4 cm", width(4.0, true), true),
        ("Fold, None", width(0.0, false), taken > 0),
    ];
    set = buttons(ui, &presets).or(set);
    let drawn = o["drawn"] == true;
    let again = [("Draw Cutting Line", json!({ "do": "draw" }), true), ("Remove", json!({ "do": "remove" }), drawn)];
    set = buttons(ui, &again).or(set);
    set_options(app, allowance::ID, set);
}

/// A number field with a label; the value typed or stepped to this pass.
fn number(ui: &mut Ui, label: &'static str, value: Option<f64>, digits: usize) -> Option<f64> {
    let field = |ui: &mut Ui| {
        let field = NumberField::new(tl!(label), Bind::given(value)).fixed_decimals(digits).id_salt(label);
        field.show(ui).events.landed().copied().flatten()
    };
    Field::new(tl!(label)).id_salt(label).show(ui, |ui, _| field(ui)).inner.flatten()
}

fn turn_section(app: &mut VectorcraftApp, ui: &mut Ui) {
    let o = app.session.tool_options();
    if o["cut"] != true {
        Text::new(tl!("Drag a line from the edge of the piece to the tip of the dart.")).show(ui);
        Text::new(tl!("Without a dart, drag it to the opposite edge: the piece turns around its end.")).show(ui);
        return;
    }
    let mut set: Option<Value> = None;
    let dart = &o["dart"];
    if let Some(v) = number(ui, "Opening (cm)", o["opening"].as_f64(), 2) {
        set = Some(json!({ "cm": v }));
    }
    if !dart.is_null()
        && let Some(v) = number(ui, "Dart closed (%)", o["percent"].as_f64(), 1)
    {
        set = Some(json!({ "percent": v }));
    }
    let _ = Row::new().wrap(true).show(ui, |ui, _| {
        if clicked(&Button::new(tl!("Close Completely")).enabled(!dart.is_null()).show(ui)) {
            set = Some(json!({ "do": "close" }));
        }
        if clicked(&Button::new(tl!("Other Side")).show(ui)) {
            set = Some(json!({ "do": "flip" }));
        }
    });
    let _ = Row::new().wrap(true).show(ui, |ui, _| {
        if clicked(&Button::new(tl!("Done")).variant(Variant::PRIMARY).show(ui)) {
            set = Some(json!({ "do": "done" }));
        }
        if clicked(&Button::new(tl!("Cancel")).show(ui)) {
            set = Some(json!({ "do": "cancel" }));
        }
    });
    Divider::horizontal().show(ui);
    for line in facts(ui, &o) {
        Text::new(line).show(ui);
    }
    set_options(app, turn::ID, set);
}

/// `overlays` with the lengths our tools write on the canvas as the interface language writes numbers.
pub(crate) fn localized<'a>(ui: &Ui, overlays: &'a [Overlay]) -> Cow<'a, [Overlay]> {
    let written = |text: &str| {
        let number = text.strip_suffix(" cm").filter(|n| n.contains('.'))?;
        let digits = number.rsplit('.').next().map_or(0, str::len);
        Some(format!("{} cm", decimal(ui, number.parse().ok()?, digits)))
    };
    let of = |o: &Overlay| match o {
        Overlay::Measure { text, .. } | Overlay::Label { text, .. } => written(text),
        _ => None,
    };
    if !overlays.iter().any(|o| of(o).is_some()) {
        return Cow::Borrowed(overlays);
    }
    let changed = overlays.iter().cloned().map(|mut o| {
        if let Some(new) = of(&o)
            && let Overlay::Measure { text, .. } | Overlay::Label { text, .. } = &mut o
        {
            *text = new;
        }
        o
    });
    Cow::Owned(changed.collect())
}

/// `v` with `digits` decimals, as the interface language writes numbers.
fn decimal(ui: &Ui, v: f64, digits: usize) -> String {
    // No minus in front of a value that rounds to nothing.
    let v = if v.abs() < 0.5 * 10f64.powi(-(digits as i32)) { 0.0 } else { v };
    Env::of(ui).units().number_ungrouped(v, digits..=digits)
}

/// What the panel says about the cut: the new dart's length, the old dart, and its legs.
fn facts(ui: &Ui, o: &Value) -> Vec<String> {
    let fmt = |text: &str, v: f64, digits| crate::i18n::fmt(text, &[("n", &decimal(ui, v, digits))]);
    let mut out = vec![];
    if let Some(v) = o["cutLength"].as_f64() {
        out.push(fmt(tl!("New legs: {n} cm each"), v, 2));
    }
    let dart = &o["dart"];
    let (Some(a), Some(b)) = (dart["legs"][0].as_f64(), dart["legs"][1].as_f64()) else {
        out.push(tl!("There is no dart at the end of the line.").to_owned());
        return out;
    };
    if let Some(v) = dart["opening"].as_f64() {
        out.push(fmt(tl!("Closing the dart opens {n} cm."), v, 2));
    }
    let step = 10.0 * (a - b).abs();
    if step >= 0.05 {
        out.push(fmt(tl!("The dart's legs differ by {n} mm: a small step stays at the seam."), step, 1));
    }
    if dart["straight"] == false {
        out.push(tl!("The dart's legs are curved: both stay as lines.").to_owned());
    }
    out
}

#[cfg(test)]
mod tests;
