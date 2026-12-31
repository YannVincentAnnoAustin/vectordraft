//! Pattern cutting in the interface: the three areas of the work ([`areas`]), the Pattern Cutting
//! menu and the panel of the same name, which holds the active tool's values and buttons. Values go
//! to the tool through `tool.setOption`; the tool turns the piece at once.

pub mod areas;
pub mod book;
mod cloth;

use std::borrow::Cow;

use craft::behavior::IconId;
use craft::host::{PickRequest, Picked};
use craft::menu::Node;
use craft::ui::buttons::{Button, ToggleButton};
use craft::ui::canvas::{ViewCommands, ViewRequest};
use craft::ui::choice::Checkbox;
use craft::ui::contract::{Bind, Entry, Props as _, Scroll, Show as _, ShowContainer as _, Sizing, clicked};
use craft::ui::display::{Divider, Icon, Text};
use craft::ui::form::Field;
use craft::ui::layout_components::{Row, Stack};
use craft::ui::pickers::Select;
use craft::ui::primitives::IconSpec;
use craft::ui::runtime::env::Env;
use craft::ui::style::{TypeRole, Variant};
use craft::ui::text::{NumberField, NumberKeys};
use egui::Ui;
use serde_json::{Value, json};
use vectorcraft_tools::Overlay;
use vectorcraft_tools::schnitt::{TOOLS, allowance, copy, facing, marks, placket, seams, sleeve, split, spread, turn, unfold};

use self::areas::Area;
use crate::VectorcraftApp;
use crate::file_asks::{self, Owner};
use crate::menus::{Sep, c, cp};

pub(crate) mod draft;
pub mod dxf;
pub mod export;
mod label;
mod lapel;
pub mod layout;
pub mod macro_menu;
pub mod macro_order;
pub mod macro_window;
pub(crate) mod mappe;
pub(crate) mod notice;
pub(crate) mod overlap;
mod pocket;
mod points;
pub mod profiles;
mod smooth;
pub(crate) mod step;
pub(crate) mod step_marks;
pub mod steps_panel;
mod which;
use label::label_section;
use lapel::lapel_section;
use layout::layout_section;
pub(crate) use notice::reason;
use pocket::pocket_section;
use points::{curve_section, point_section};
use smooth::smooth_section;

/// The panel's id (`window.panel {panel: "schnitt"}`).
pub const ID: &str = "schnitt";
/// The panel's and the menu's name.
pub const NAME: &str = "Pattern Cutting";
/// Chooses a pattern-cutting tool and shows the panel.
pub const COMMAND: &str = "schnitt.tool";

/// Asks for a pattern file; a block of it is then inserted, or listed in the panel to choose from.
pub const CHOOSE_BLOCK: &str = "schnitt.chooseBlock";

/// The Pattern Cutting menu; `line_profiles` are the names of the saved line profiles.
pub fn menu(line_profiles: &[String]) -> Vec<Node> {
    let mut items: Vec<Node> = TOOLS.iter().map(|t| cp(t.label, COMMAND, json!({ "tool": t.id }))).collect();
    items.extend([
        Sep,
        c("New Step", "schnitt.step"),
        c(steps_panel::EVERY_CHANGE, steps_panel::AUTO),
        c(steps_panel::SHOW_COLORS, steps_panel::COLORS),
        c("Lay Out Pieces", layout::LAY_OUT),
        c("Save Sheets as PDF…", layout::SAVE_PDF),
        c("Print Sheets…", layout::PRINT),
        c("Insert Test Piece", "schnitt.testPiece"),
        Sep,
        profiles::submenu(line_profiles),
        Sep,
        cp("Pattern Cutting Panel", "window.panel", json!({ "panel": ID })),
        cp("Pattern Steps Panel", "window.panel", json!({ "panel": steps_panel::ID })),
    ]);
    items
}

/// `schnitt.tool {tool, kind?}`: choose the tool, with one of its functions, and show the panel with its values.
pub fn open(app: &mut VectorcraftApp, p: &Value) -> Result<Value, String> {
    let tool = p.get("tool").and_then(Value::as_str).unwrap_or(turn::ID);
    if !TOOLS.iter().any(|t| t.id == tool) {
        return Err(format!("`{tool}` is not a pattern-cutting tool"));
    }
    app.try_select_tool(tool)?;
    if let Some(kind) = p.get("kind").filter(|k| !k.is_null()) {
        run(app, "tool.setOption", json!({ "tool": tool, "values": { "kind": kind } }));
    }
    // What had the keys in the panel goes with the tool before; Enter is for the new one.
    if let Some(ctx) = &app.ui_ctx
        && let Some(id) = ctx.memory(|m| m.focused())
    {
        ctx.memory_mut(|m| m.surrender_focus(id));
    }
    crate::panel_docking::reveal_panel(app, ID)
}

/// The pattern file chosen last, and its draft blocks as `schnitt.blocks` lists them.
#[derive(Clone)]
struct Blocks {
    /// What names the file to the commands: `path`, or its text as `data`.
    source: Value,
    file: String,
    blocks: Vec<Value>,
}

/// Where the blocks of the file chosen last are kept while the program runs.
fn blocks_id() -> egui::Id {
    egui::Id::unique("schnitt.blocks")
}

/// `schnitt.chooseBlock`: the pattern file `path`, or ask for one.
pub fn choose_block(app: &mut VectorcraftApp, p: &Value) -> Result<Value, String> {
    if let Some(path) = p["path"].as_str() {
        return file_blocks(app, std::path::Path::new(path));
    }
    let request = PickRequest::open("schnitt-block").filter(tl!("Pattern File"), &["sm2d", "val"]);
    Ok(file_asks::ask(app, request, Owner::Free, |app, picked| match picked {
        Picked::Cancelled => Ok(Value::Null),
        Picked::Failed(e) => Err(e),
        Picked::Contents(files) => {
            let (name, bytes) = files.into_iter().next().ok_or("cancelled")?;
            let text = String::from_utf8(bytes).map_err(|_| "This is not a pattern file".to_owned())?;
            blocks_of(app, name, json!({ "data": text }))
        }
        picked => {
            let path = picked.first_path().ok_or("cancelled")?;
            file_blocks(app, &path)
        }
    }))
}

fn file_blocks(app: &mut VectorcraftApp, path: &std::path::Path) -> Result<Value, String> {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    blocks_of(app, name, json!({ "path": path.to_string_lossy() }))
}

/// The only draft block of a file is inserted at once; of several the panel lists the names.
fn blocks_of(app: &mut VectorcraftApp, file: String, source: Value) -> Result<Value, String> {
    let listed = app.run("schnitt.blocks", source.clone()).map_err(|e| notice::reason(&e).to_owned())?;
    let blocks = listed["blocks"].as_array().cloned().unwrap_or_default();
    if blocks.is_empty() {
        return Err(tl!("The file has no draft block").to_owned());
    }
    // Blocks that hang on formulas are worked out with measures, which the Macro window asks for.
    if blocks.iter().all(|b| b["free"] != true) && app.session.execute("schnitt.macroPreview", &source).is_ok_and(|p| p["parametric"] == true) {
        let mut p = source;
        p["name"] = json!(file);
        return macro_window::open(app, &p);
    }
    let only = blocks.len() == 1;
    if let Some(ctx) = &app.ui_ctx {
        let id = blocks_id();
        ctx.data_mut(|d| {
            if only {
                d.remove::<Blocks>(id);
            } else {
                d.insert_temp(id, Blocks { source: source.clone(), file, blocks });
            }
        });
    }
    if !only {
        show_blocks(app)?;
    }
    crate::panel_docking::reveal_panel(app, ID)?;
    if only { app.run("schnitt.insertBlock", source) } else { Ok(listed) }
}

/// Make the panel show the list of blocks: it is in Drafting, while no pattern-cutting tool is chosen.
fn show_blocks(app: &mut VectorcraftApp) -> Result<(), String> {
    if app.ui.toolbar_area.is_some_and(|area| area != Area::Drafting) {
        crate::workspaces::switch(app, Area::Drafting.name())?;
    }
    if TOOLS.iter().any(|t| t.id == app.session.tool_id()) {
        app.try_select_tool("selection")?;
    }
    Ok(())
}

/// The blocks of the file chosen last, each with a button that inserts it.
fn blocks_section(app: &mut VectorcraftApp, ui: &mut Ui) {
    let _ = Row::new().wrap(true).show(ui, |ui, _| {
        if clicked(&Button::new(tl!("Insert Basic Block…")).show(ui))
            && let Err(e) = choose_block(app, &Value::Null)
        {
            app.status(e);
        }
        if clicked(&Button::new(tl!("Macro…")).show(ui)) {
            run(app, macro_window::OPEN, json!({}));
        }
    });
    let id = blocks_id();
    let Some(Blocks { source, file, blocks }) = ui.data(|d| d.get_temp::<Blocks>(id)) else { return };
    Text::new(crate::i18n::fmt(tl!("Draft blocks in {file}. A click inserts one:"), &[("file", &file)])).show(ui);
    let mut chosen = None;
    let mut dependent = false;
    let _ = Row::new().wrap(true).show(ui, |ui, _| {
        for b in &blocks {
            let free = b["free"] == true;
            dependent |= !free;
            let name = b["name"].as_str().filter(|n| !n.is_empty()).unwrap_or("–").to_owned();
            if clicked(&Button::new(name).enabled(free).show(ui)) {
                chosen = b["index"].as_u64();
            }
        }
    });
    if dependent {
        Text::new(tl!("Grey ones hang on formulas: insert them with Macro… and a file of measures.")).show(ui);
    }
    if clicked(&Button::new(tl!("Close List")).show(ui)) {
        ui.data_mut(|d| d.remove::<Blocks>(id));
    }
    if let Some(index) = chosen {
        let mut p = source;
        p["block"] = json!(index);
        run(app, "schnitt.insertBlock", p);
    }
}

fn run(app: &mut VectorcraftApp, id: &str, p: Value) {
    if let Err(e) = app.run(id, p) {
        app.status(e);
    }
}

/// Show the artboard that command `id` made: the next step, the first sheet laid out, or a test piece's.
pub(crate) fn follow(app: &mut VectorcraftApp, id: &str, done: &Value) {
    // The message of the step before is over; a warning of this one is shown after.
    if id.starts_with("schnitt.") && !done["warning"].is_string() {
        app.status("");
    }
    let made = done["pieces"].as_array().is_some_and(|p| !p.is_empty());
    if !done["warning"].is_string() && made {
        match id {
            "schnitt.insertBlock" | "schnitt.macro" => app.status(tl!("The pieces are ready to be changed. The draft stays beside them.")),
            "schnitt.take" => app.status(tl!("The pieces were taken from the draft. The draft stays beside them.")),
            _ => {}
        }
    }
    if matches!(id, "schnitt.insertBlock" | "schnitt.macro") {
        // New pieces to work on: what the tool said was about others.
        app.session.forget_tool_said();
    }
    if matches!(id, "edit.undo" | "edit.redo") {
        if app.session.tool_said().is_some() {
            app.status("");
        }
        app.session.forget_tool_said();
    }
    if id == "edit.undo" {
        draft::undone(app);
    }
    let came = step::came(app);
    if came == step::Came::Along {
        return;
    }
    let index = match id {
        "schnitt.step" | "schnitt.testPiece" | "schnitt.insertBlock" | "schnitt.macro" | "schnitt.copyOut" => &done["index"],
        "schnitt.layout" => {
            layout::laid_out(app, done);
            if !done["warning"].is_string() {
                app.status(layout::notice_lines(done).join(" · "));
            }
            &done["artboards"][0]["index"]
        }
        "schnitt.partsList" => &done["artboard"],
        // A press on a draft moves the view itself.
        "schnitt.take" => return,
        _ => {
            if let step::Came::New(around) = came {
                reveal(app, around);
            }
            return;
        }
    };
    if let Some(index) = index.as_u64().and_then(|i| usize::try_from(i).ok()) {
        show_board(app, index);
    }
}

/// Zoom to `around` unless all of it is in view.
pub(crate) fn reveal(app: &mut VectorcraftApp, around: craft_geom::Rect) {
    if !in_view(app, around) {
        draft::leave(app);
        zoom_to(app, around);
    }
}

fn in_view(app: &VectorcraftApp, around: craft_geom::Rect) -> bool {
    let scaling = app.ui_scaling();
    app.view().is_some_and(|v| {
        let cv = v.canvas(scaling, v.rect);
        [(around.x0, around.y0), (around.x1, around.y0), (around.x0, around.y1), (around.x1, around.y1)]
            .iter()
            .all(|p| v.rect.contains(cv.to_screen((*p).into())))
    })
}

fn zoom_to(app: &mut VectorcraftApp, around: craft_geom::Rect) {
    let margin = 0.04 * around.width().max(around.height());
    app.request_view(ViewRequest::Command(ViewCommands::FitLayers), Some(around.inflate(margin, margin)));
}

/// A tool drew on the artboard `index`: show it. The Steps tool leaves the view where the pieces are.
pub(crate) fn drawn_on(app: &mut VectorcraftApp, index: usize) {
    if app.session.tool_id() == vectorcraft_tools::schnitt::step::ID {
        crate::panels::artboards::select(app, index);
    } else {
        show_board(app, index);
    }
}

pub(crate) fn show_board(app: &mut VectorcraftApp, index: usize) {
    // The command may have made the document, too, which has no view yet and is still behind the Home
    // screen: Go to Artboard is off then.
    app.sync_views();
    crate::panels::artboards::select(app, index);
    app.request_view(ViewRequest::Command(ViewCommands::FitArtboard), None);
}

pub fn show(app: &mut VectorcraftApp, ui: &mut Ui) {
    Stack::new().label(tl!("Pattern Cutting")).fill().scroll(Scroll::vertical()).show(ui, |ui, _| body(app, ui));
}

fn body(app: &mut VectorcraftApp, ui: &mut Ui) {
    let active = app.session.tool_id().to_owned();
    let Some(tool) = TOOLS.iter().find(|t| t.id == active) else { return area_section(app, ui) };
    Row::new().show(ui, |ui, _| {
        Icon::new(IconSpec::svg(IconId::new(tool.icon))).show(ui);
        Text::new(tl!(tool.label)).role(TypeRole::BodyStrong).show(ui);
    });
    notice::in_panel(app, ui);
    match active.as_str() {
        turn::ID => turn_section(app, ui),
        copy::ID => copy_section(app, ui),
        vectorcraft_tools::schnitt::point::ID => point_section(app, ui),
        vectorcraft_tools::schnitt::curve::ID => curve_section(ui),
        vectorcraft_tools::schnitt::step::ID => steps_panel::section(app, ui),
        split::ID => split_section(app, ui),
        spread::ID => spread_section(app, ui),
        unfold::ID => {
            Text::new(tl!("Click the straight edge that lies on the fold: the half piece becomes a whole one.")).show(ui);
            Text::new(tl!("If the edge bends, the straight stretch under the pointer is the fold. The rest of the edge stays.")).show(ui);
        }
        seams::ID => seams_section(app, ui),
        vectorcraft_tools::schnitt::smooth::ID => smooth_section(app, ui),
        allowance::ID => allowance_section(app, ui),
        marks::ID => marks_section(app, ui),
        vectorcraft_tools::schnitt::label::ID => label_section(app, ui),
        facing::ID => facing_section(app, ui),
        placket::ID => placket_section(app, ui),
        vectorcraft_tools::schnitt::lapel::ID => lapel_section(app, ui),
        sleeve::ID => sleeve_section(app, ui),
        vectorcraft_tools::schnitt::pocket::ID => pocket_section(app, ui),
        id => {
            if let Some(group) = book::group_of(id) {
                book::book_section(app, ui, id, group);
            }
        }
    }
}

/// What the panel shows while no pattern-cutting tool is chosen: what comes next in the area. In a
/// workspace of the user's own, which has no area, everything.
fn area_section(app: &mut VectorcraftApp, ui: &mut Ui) {
    let area = app.ui.toolbar_area;
    if area == Some(Area::Pieces) {
        Text::new(tl!("Choose a tool on the left. Its settings show here.")).show(ui);
    }
    if matches!(area, None | Some(Area::Drafting)) {
        blocks_section(app, ui);
    }
    if areas::has_steps(&app.ui) {
        Divider::horizontal().show(ui);
        if clicked(&Button::new(tl!("New Step")).show(ui)) {
            run(app, "schnitt.step", json!({}));
        }
        Text::new(tl!("Copies the artboard, so that you go on beside the step before.")).show(ui);
    }
    if area.is_none() {
        Divider::horizontal().show(ui);
    }
    if matches!(area, None | Some(Area::Layout)) {
        layout_section(app, ui);
        cloth::section(app, ui);
    }
    if area != Some(Area::Drafting) {
        Divider::horizontal().show(ui);
        export::section(app, ui);
    }
}

/// Hand `values` to the tool, when the panel changed any.
fn set_options(app: &mut VectorcraftApp, tool: &str, values: Option<Value>) {
    if let Some(values) = values {
        app.session.take_option_requests();
        run(app, "tool.setOption", json!({ "tool": tool, "values": values }));
        // A message, or the artboard the tool drew on.
        let asks = app.session.take_option_requests();
        if !asks.is_empty() {
            crate::canvas::apply_requests(app, Ok(asks));
        }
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
    let whole = o["pick"] == "whole";
    Text::new(tl!("Choose By")).role(TypeRole::BodyStrong).show(ui);
    for (label, pick) in [("Lines", "lines"), ("Whole Piece", "whole")] {
        if ToggleButton::new(tl!(label), Bind::given(o["pick"] == pick)).sizing(Sizing::FillWidth).show(ui).value().is_some() {
            set = Some(json!({ "pick": pick }));
        }
    }
    if whole {
        Text::new(tl!("Click the pieces you want, or drag across them. With Alt you take single areas, which make one piece together. Enter copies them onto a new step.")).show(ui);
    } else if o["picked"] == 0 {
        Text::new(tl!("Click the first line of the piece. Lines may cross and stick out: they are cut where they meet.")).show(ui);
    } else {
        Text::new(tl!("Right-click every further line. A right-click on a picked line takes it off again.")).show(ui);
        Text::new(tl!("Once the piece is tinted, click anywhere to copy it onto a new step. Red rings show where the outline is still open."))
            .show(ui);
    }
    let lines = o["lines"] == true;
    if let Some(on) = tick(ui, lines, tl!("Copy the Lines Inside Too")) {
        set = Some(json!({ "lines": on }));
    }
    let some = o[if whole { "areas" } else { "picked" }].as_u64().unwrap_or(0) > 0;
    set = buttons(ui, &[("Copy Out", json!({ "do": "copy" }), some), ("Clear Selection", json!({ "do": "clear" }), some)]).or(set);
    set_options(app, copy::ID, set);
}

fn split_section(app: &mut VectorcraftApp, ui: &mut Ui) {
    let o = app.session.tool_options();
    Text::new(tl!("Drag from edge to edge, or click a line that you drew over the piece from edge to edge.")).show(ui);
    Text::new(tl!("Let go inside the piece to go on: every click adds a corner, the edge or Enter ends the line. Shift keeps it straight.")).show(ui);
    Text::new(tl!("Through the tips of a waist dart, each part gets its own leg as its edge.")).show(ui);
    let mut set = number(ui, "Distance Apart (cm)", o["gap"].as_f64(), 2).map(|v| json!({ "gap": v }));
    let sewn = o["sewn"].as_array().cloned().unwrap_or_default();
    if let [a, b] = sewn.as_slice() {
        set = sewn_section(app, ui, &o, [a, b]).or(set);
    }
    set_options(app, split::ID, set);
}

/// The two seams a division made: how long they are, and what comes next.
fn sewn_section(app: &mut VectorcraftApp, ui: &mut Ui, o: &Value, sewn: [&Value; 2]) -> Option<Value> {
    Divider::horizontal().show(ui);
    Text::new(tl!("New Seams")).role(TypeRole::BodyStrong).show(ui);
    let mut lengths = [0.0; 2];
    for ((seam, length), text) in sewn
        .iter()
        .zip(&mut lengths)
        .zip([[tl!("Part 1: {n} cm"), tl!("Part 1: {n} cm, before {m} cm")], [tl!("Part 2: {n} cm"), tl!("Part 2: {n} cm, before {m} cm")]])
    {
        *length = seam["length"].as_f64().unwrap_or_default();
        let was = seam["was"].as_f64();
        let [now, both] = text;
        let values = [("n", decimal(ui, *length, 2)), ("m", decimal(ui, was.unwrap_or_default(), 2))];
        let line = crate::i18n::fmt(if was.is_some() { both } else { now }, &values.each_ref().map(|(k, v)| (*k, v.as_str())));
        Text::new(line).show(ui);
    }
    let apart = (lengths[0] - lengths[1]).abs();
    let text = crate::i18n::fmt(tl!("Difference: {n} cm"), &[("n", &decimal(ui, apart, 2))]);
    Text::new(text).show(ui);
    if clicked(&Button::new(tl!("Go On to Match Seams")).show(ui)) {
        match_seams(app, sewn);
        return None;
    }
    let mut set = number(ui, "Round Corners by (cm)", o["round"].as_f64(), 2).map(|v| json!({ "round": v }));
    let some = |i: usize| sewn.get(i).is_some_and(|s| s["corners"].as_u64().unwrap_or(0) > 0);
    let all = [("Round Part 1", json!({ "do": "round1" }), some(0)), ("Round Part 2", json!({ "do": "round2" }), some(1))];
    set = buttons(ui, &all).or(set);
    Text::new(tl!("Or click a single corner of a new seam.")).show(ui);
    set
}

/// Choose the Match Seams tool with both new seams taken, as clicks on them take them.
fn match_seams(app: &mut VectorcraftApp, sewn: [&Value; 2]) {
    let places: Vec<Vec<craft_geom::Point>> = sewn
        .iter()
        .map(|s| {
            let all = s["clicks"].as_array().into_iter().flatten();
            all.filter_map(|p| Some(craft_geom::Point::new(p[0].as_f64()?, p[1].as_f64()?))).collect()
        })
        .collect();
    if let Err(e) = app.try_select_tool(seams::ID) {
        return app.status(e);
    }
    let view = app.view_info();
    for (i, p) in places.iter().flat_map(|all| all.iter().enumerate()) {
        let mods = vectorcraft_tools::Mods { shift: i > 0, ..Default::default() };
        for kind in [vectorcraft_tools::PointerKind::Down, vectorcraft_tools::PointerKind::Up] {
            let ev = vectorcraft_tools::PointerEvent::new(kind, p.x, p.y).with_mods(mods);
            let done = app.session.pointer(&ev, view);
            crate::canvas::apply_requests(app, done);
        }
    }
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
    let round = tick(ui, o["round"] == true, tl!("Round the Edge Across the Gaps"));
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
    Text::new(tl!("Click the first seam, then the second. Shift-click adds the seam beside it, also beyond a dart.")).show(ui);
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
    for (label, kind) in [("Notch", "notch"), ("Grain Line", "grain")] {
        if ToggleButton::new(tl!(label), Bind::given(o["kind"] == kind)).sizing(Sizing::FillWidth).show(ui).value().is_some() {
            set = Some(json!({ "kind": kind }));
        }
    }
    if o["kind"] == "grain" {
        Text::new(tl!("Arrow Points")).role(TypeRole::BodyStrong).show(ui);
        for (label, arrow) in [("Down", "down"), ("Up", "up"), ("Both Ways", "both")] {
            if ToggleButton::new(tl!(label), Bind::given(o["arrow"] == arrow)).sizing(Sizing::FillWidth).show(ui).value().is_some() {
                set = Some(json!({ "arrow": arrow }));
            }
        }
        Text::new(tl!("Click a grain line to turn its arrow this way.")).show(ui);
    }
    let text = match o["kind"].as_str() {
        Some("grain") => tl!("Click inside a piece: the grain line runs lengthwise. Drag to give it another direction."),
        _ => tl!("Click a seam to set a notch. Click a notch to take it away."),
    };
    Text::new(text).show(ui);
    if o["kind"] == "notch" {
        set = number(ui, "Distance from the Corner (cm)", o["distance"].as_f64(), 2).map(|v| json!({ "distance": v })).or(set);
        Text::new(tl!("Counted from the nearer end of the seam. 0 puts the notch where you click.")).show(ui);
    }
    set_options(app, marks::ID, set);
}

fn facing_section(app: &mut VectorcraftApp, ui: &mut Ui) {
    let o = app.session.tool_options();
    Text::new(tl!("Click a seam: the strip along it becomes a facing of its own. The piece stays as it is.")).show(ui);
    Text::new(tl!("A dart on the way counts as closed.")).show(ui);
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
    let on = tick(ui, o["attached"] == true, tl!("Facing Cut in One"));
    field(ui, "Buttons", "buttons", 0);
    field(ui, "First Button from the Top (cm)", "first", 2);
    field(ui, "Between Buttons (cm)", "spacing", 2);
    field(ui, "Buttonhole (cm)", "hole", 2);
    let set = on.map(|on| json!({ "attached": on })).or(set);
    set_options(app, placket::ID, set);
}

/// The kinds of sleeves by the names the panel gives them.
const SLEEVES: [(&str, &str); 6] = [
    ("half", "Half Wide, One Seam"),
    ("narrow", "Narrow, One Seam"),
    ("twoSeams", "Upper and Under Sleeve"),
    ("cuff", "Wide with a Cuff"),
    ("short", "Short Sleeve"),
    ("elbow", "Elbow-Length Sleeve"),
];

fn sleeve_section(app: &mut VectorcraftApp, ui: &mut Ui) {
    let o = app.session.tool_options();
    let lengths: Vec<f64> = o["lengths"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
    Text::new(tl!("Click the front armhole, then the back one. Enter draws the sleeve on an artboard of its own.")).show(ui);
    let fmt = |ui: &Ui, text: &str, v: f64, w: f64| crate::i18n::fmt(text, &[("n", &decimal(ui, v, 1)), ("m", &decimal(ui, w, 1))]);
    let mut facts = vec![];
    if let [front] = lengths.as_slice() {
        facts.push(fmt(ui, tl!("Front armhole: {n} cm"), *front, 0.0));
    }
    let kind = SLEEVES.iter().map(|(key, _)| *key).find(|key| o["kind"] == *key).unwrap_or("half");
    let c = &o["check"];
    let mut set = None;
    let kinds: Vec<Entry<&str>> = SLEEVES.iter().map(|(key, name)| Entry::new(*key, tl!(name).to_owned())).collect();
    Field::new(tl!("Kind of Sleeve")).show(ui, |ui, _| {
        if let Some(kind) = Select::new(tl!("Kind of Sleeve"), Bind::given(kind), &kinds).show(ui).events.committed() {
            set = Some(json!({ "kind": kind }));
            let_go_after_click(ui);
        }
    });
    let mut field = |ui: &mut Ui, label: &'static str, key: &'static str| {
        if let Some(v) = number(ui, label, o[key].as_f64(), 2) {
            set = Some(json!({ key: v }));
        }
    };
    field(ui, "Sleeve Length (cm)", "length");
    // Without a dart, and where it comes out by itself, there is no hem to be typed.
    if o["dart"] != false && o["hem"].is_number() {
        field(ui, "Hem Width (cm)", "hem");
    }
    match kind {
        "cuff" => {
            field(ui, "Cuff Around the Wrist (cm)", "cuff");
            field(ui, "Cuff Height (cm)", "cuffHeight");
            field(ui, "Overlap at Each End (cm)", "overlap");
            field(ui, "Slit (cm)", "slit");
        }
        "twoSeams" => field(ui, "Back Seam Bends Out by (cm)", "bend"),
        _ => {}
    }
    // The width there is now; another one moves the cap up or down.
    if let Some(arm) = c["arm"].as_f64()
        && let Some(v) = number(ui, "Upper Arm Width (cm)", Some(arm), 1)
    {
        set = Some(json!({ "arm": v }));
    }
    let mut field = |ui: &mut Ui, label: &'static str, key: &'static str| {
        if let Some(v) = number(ui, label, o[key].as_f64(), 2) {
            set = Some(json!({ key: v }));
        }
    };
    field(ui, "Flatter Cap by (cm)", "lower");
    field(ui, "Less Ease by (cm)", "less");
    let switches = [("Elbow Dart", "dart"), ("Hem Width Comes Out by Itself", "freeHem"), ("Marks on the Armholes, Too", "marks")];
    for (label, key) in switches.into_iter().filter(|(_, key)| o[*key].is_boolean()) {
        let on = tick(ui, o[key] == true, tl!(label));
        set = on.map(|on| json!({ key: on })).or(set);
    }
    let of = |key: &str| c[key].as_f64().unwrap_or_default();
    if c.is_object() {
        facts.push(fmt(ui, tl!("Around the armhole: {n} cm"), of("round"), 0.0));
        facts.push(fmt(ui, tl!("Ease: {n} cm, that is {m} % (usual: 8 to 10)"), of("ease"), 100.0 * of("ease") / of("round").max(1.0)));
        facts.push(fmt(ui, tl!("Sleeve width folded: {n} cm, {m} more than the armhole (usual: 4 to 6)"), of("width"), of("width") - of("across")));
        facts.push(fmt(ui, tl!("Cap height: {n} cm, {m} less than the width (usual: 1.5 to 3)"), of("cap"), of("width") - of("cap")));
        facts.push(fmt(ui, tl!("Upper arm: {n} cm, hem: {m} cm"), of("arm"), of("hem")));
        if kind != "half" && of("elbow") > 0.0 {
            facts.push(fmt(ui, tl!("Around the elbow: {n} cm"), of("elbow"), 0.0));
        }
        if kind == "cuff" {
            facts.push(fmt(
                ui,
                tl!("Cuff: {n} cm long with both laps. {m} cm of the hem are gathered or pleated into it."),
                of("cuff"),
                of("gather"),
            ));
            facts.push(
                tl!("The sleeve length counts down to the lower edge of the cuff. Half the cuff's height stays on the sleeve, which falls over it.")
                    .to_owned(),
            );
        }
        if kind == "narrow" || kind == "twoSeams" {
            facts.push(fmt(ui, tl!("Stretch the shorter edge of the front seam by {n} cm at the elbow."), of("stretch"), 0.0));
        }
        if kind == "twoSeams" {
            facts.push(fmt(ui, tl!("Ease the back seam of the upper sleeve in by {n} cm at the elbow."), of("backEase"), 0.0));
        }
    }
    // The tool said it once; it stays true while the measures change.
    for key in ["error", "warning"] {
        facts.extend(o[key].as_str().filter(|text| app.session.tool_said() != Some(text)).map(crate::i18n::msg));
    }
    let ready = c.is_object();
    let all = [("Draw Sleeve", json!({ "do": "draw" }), ready), ("Clear Selection", json!({ "do": "clear" }), !lengths.is_empty())];
    set = buttons(ui, &all).or(set);
    for fact in facts {
        Text::new(fact).show(ui);
    }
    set_options(app, sleeve::ID, set);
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
    let corner = corner_section(ui, &o);
    let hem = o["hem"] == true;
    let width = |v: f64, hem: bool| if hem { json!({ "hemWidth": v }) } else { json!({ "width": v }) };
    let mut set = number(ui, "Width (cm)", o["width"].as_f64(), 2).map(|v| width(v, hem));
    let folded = tick(ui, hem, tl!("Folded Over as a Hem"));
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
    if o["darts"] == true {
        let other = tick(ui, o["otherSide"] == true, tl!("Dart Lies to the Other Side"));
        set = other.map(|on| json!({ "otherSide": on })).or(set);
    }
    for note in o["notes"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        if app.session.tool_said() != Some(note) {
            Text::new(crate::i18n::msg(note)).show(ui);
        }
    }
    let drawn = o["drawn"] == true;
    let again = [("Draw Cutting Line", json!({ "do": "draw" }), true), ("Remove", json!({ "do": "remove" }), drawn)];
    set = buttons(ui, &again).or(set);
    set_options(app, allowance::ID, corner.or(set));
}

/// How the allowances meet at the corners taken, and the button for all sharp ones.
fn corner_section(ui: &mut Ui, o: &Value) -> Option<Value> {
    let mut set = None;
    if o["corners"].as_u64().unwrap_or(0) == 0 {
        Text::new(tl!("Click the small square at a corner to shape it. Shift-click takes more corners.")).show(ui);
    } else {
        Text::new(tl!("Corner")).role(TypeRole::BodyStrong).show(ui);
        let shapes = [
            ("Extended to a Point", "extend"),
            ("Squared", "square"),
            ("Mirrored for the Hem", "mirror"),
            ("Mitred Corner", "mitre"),
            ("Blunt Corner", "blunt"),
        ];
        if o["inner"] == true {
            Text::new(tl!("An inner corner: there is only one way here.")).show(ui);
        } else {
            let now = shapes.iter().find(|s| o["corner"] == s.1);
            if let Some((name, _)) = now {
                Text::new(crate::i18n::fmt(tl!("Now: {n}"), &[("n", tl!(name))])).show(ui);
            }
            let can = |kind: &str| o["possible"].as_array().is_some_and(|all| all.iter().any(|k| k == kind));
            let all = shapes.map(|(label, kind)| (label, json!({ "corner": kind }), can(kind) && o["corner"] != kind));
            set = buttons(ui, &all);
            if o["corner"] == "square" || o["corner"] == "mirror" {
                set = buttons(ui, &[("Other Seam First", json!({ "do": "swapCorner" }), o["swap"] == true)]).or(set);
            }
        }
    }
    let sharp = [("Square All Sharp Corners", json!({ "do": "squareSharp" }), o["sharp"] == true)];
    buttons(ui, &sharp).or(set)
}

/// A tick with a label; whether it is on now when this pass changed it.
fn tick(ui: &mut Ui, on: bool, label: &'static str) -> Option<bool> {
    let now = Checkbox::new(Bind::given(on)).label(label).show(ui).value().copied();
    if now.is_some() {
        let_go_after_click(ui);
    }
    now
}

/// Chosen with the mouse, a list or a tick lets go of the keys, so that Enter goes to the tool and does
/// not open the list or change the tick again.
fn let_go_after_click(ui: &Ui) {
    if ui.input(|i| i.pointer.any_released())
        && let Some(id) = ui.memory(|m| m.focused())
    {
        ui.memory_mut(|m| m.surrender_focus(id));
    }
}

/// A number field with a label; the value typed or stepped to this pass.
fn number(ui: &mut Ui, label: &'static str, value: Option<f64>, digits: usize) -> Option<f64> {
    number_named(ui, tl!(label).to_owned(), label, value, digits)
}

/// The same with a label that is translated already; `id` tells the fields apart. Enter takes the value and leaves the
/// field, so that the next Enter draws.
fn number_named(ui: &mut Ui, label: String, id: &'static str, value: Option<f64>, digits: usize) -> Option<f64> {
    let field = |ui: &mut Ui| {
        let field = NumberField::new(label.clone(), Bind::given(value)).fixed_decimals(digits).id_salt(id).keys(NumberKeys::Bar);
        field.show(ui).events.landed().copied().flatten()
    };
    Field::new(label.clone()).id_salt(id).show(ui, |ui, _| field(ui)).inner.flatten()
}

fn turn_section(app: &mut VectorcraftApp, ui: &mut Ui) {
    let o = app.session.tool_options();
    if o["cut"] != true {
        Text::new(tl!("Drag a line from the edge of the piece to the tip of the dart.")).show(ui);
        Text::new(tl!("Or click a line you drew there before, straight or curved: the cut runs exactly along it.")).show(ui);
        Text::new(tl!("Shift keeps it upright, level or at 45 degrees.")).show(ui);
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
    if o["bends"] == true {
        Text::new(tl!("For a curved cut, drag the line itself by its round point before you turn.")).show(ui);
    }
    Text::new(tl!("Click the part that turns: the dart closes. Drag it to turn it only so far.")).show(ui);
    Divider::horizontal().show(ui);
    for line in facts(ui, &o) {
        Text::new(line).show(ui);
    }
    set_options(app, turn::ID, set);
}

/// `overlays` with the lengths our tools write on the canvas as the interface language writes numbers.
/// With `measuring`, the Measure tool's readouts are put into its words, too.
pub(crate) fn localized<'a>(ui: &Ui, overlays: &'a [Overlay], measuring: bool) -> Cow<'a, [Overlay]> {
    let number = |text: &str| {
        let digits = text.rsplit_once('.')?.1.len();
        Some(decimal(ui, text.parse().ok()?, digits))
    };
    let written = |text: &str| {
        // The drawing tools tell distance and angle in the same way. (A lone "D" is a circle's diameter.)
        if measuring || (text.starts_with("D: ") && text.contains("\nAngle: ")) {
            return Some(readout(ui, text)).filter(|new| new != text);
        }
        match text.strip_suffix(" cm").and_then(number) {
            Some(n) => Some(format!("{n} cm")),
            None => smooth::length_text(text, number),
        }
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

/// The Measure tool's readout, a `name: value` line each, in the interface language.
fn readout(ui: &Ui, text: &str) -> String {
    let line = |line: &str| {
        let Some((name, value)) = line.split_once(": ") else { return line.to_owned() };
        let name = match name {
            "Length" => tl!("Length"),
            "Segment" => tl!("Segment"),
            "Whole seam" => tl!("Whole seam"),
            "D" => tl!("Distance"),
            "Angle" => tl!("Angle"),
            other => other,
        };
        // The number ends before its unit, or before the degree sign.
        let end = value.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-'))).unwrap_or(value.len());
        let (number, unit) = value.split_at(end);
        let digits = number.split_once('.').map_or(0, |(_, after)| after.len());
        let number = number.parse().map_or_else(|_| number.to_owned(), |v| decimal(ui, v, digits));
        format!("{name}: {number}{unit}")
    };
    text.lines().map(line).collect::<Vec<_>>().join("\n")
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
    if dart["evened"] == true {
        // Two digits: what is evened out is less than a millimetre.
        if step >= 0.005 {
            let (all, half) = (decimal(ui, step, 2), decimal(ui, 0.5 * step, 2));
            let text = tl!("The dart's legs differ by {n} mm. Closing it evens that out at the seam, {m} mm on each side.");
            out.push(crate::i18n::fmt(text, &[("n", &all), ("m", &half)]));
        }
    } else if step >= 0.05 {
        out.push(fmt(tl!("The dart's legs differ by {n} mm: a small step stays at the seam."), step, 1));
    }
    if dart["straight"] == false {
        out.push(tl!("The dart's legs are curved: both stay as lines.").to_owned());
    }
    out
}

#[cfg(test)]
mod tests;
