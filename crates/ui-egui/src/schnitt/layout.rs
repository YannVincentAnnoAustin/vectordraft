//! Laying pieces out: the sheet's settings, what came of it, and the way to paper: a PDF of the
//! sheets in true size, or the Print dialog.

use craft::ui::buttons::{Button, ToggleButton};
use craft::ui::choice::Checkbox;
use craft::ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _, clicked};
use craft::ui::display::Text;
use craft::ui::form::Field;
use craft::ui::layout_components::Row;
use craft::ui::pickers::Select;
use craft::ui::style::Variant;
use egui::Ui;
use serde_json::{Value, json};
use vectorcraft_pdf::{Media, PrintArtboards, PrintScale, PrintScaling, PrintSettings};

use super::{decimal, number, which};
use crate::VectorcraftApp;

/// Lays the pieces out with the panel's settings.
pub const LAY_OUT: &str = "schnitt.layOut";
/// Saves the sheets, and nothing else, as a PDF in true size.
pub const SAVE_PDF: &str = "schnitt.savePdf";
/// Opens the Print dialog on the sheets.
pub const PRINT: &str = "schnitt.print";

/// The sheets to lay pieces out on; the last three have measures of their own.
const SHEETS: [&str; 7] = ["A0", "A1", "A2", "A3", "roll", "own", "cloth"];
/// How far printed parts of a sheet lie on each other to be glued (pt): 1 cm.
const GLUE: f64 = 72.0 / 2.54;
const PT_PER_CM: f64 = 72.0 / 2.54;

/// What is chosen for laying out, kept while the program runs.
#[derive(Clone, Copy, PartialEq)]
struct Paper {
    sheet: usize,
    landscape: bool,
    /// The widths of the roll and of the cloth, the size of a sheet of one's own (cm).
    roll: f64,
    cloth: f64,
    own: (f64, f64),
    margin: f64,
    gap: f64,
    check: bool,
    add: bool,
}

impl Default for Paper {
    fn default() -> Self {
        Self { sheet: 0, landscape: false, roll: 84.1, cloth: 140.0, own: (100.0, 150.0), margin: 1.0, gap: 0.5, check: true, add: false }
    }
}

impl Paper {
    fn id() -> egui::Id {
        egui::Id::unique("schnitt.paper")
    }

    fn name(&self) -> &'static str {
        SHEETS.get(self.sheet).copied().unwrap_or("A0")
    }

    /// The parameters of `schnitt.layout`.
    fn params(&self) -> Value {
        let mut p = match self.name() {
            "roll" => json!({ "width": self.roll }),
            "cloth" => json!({ "width": self.cloth, "turns": "half" }),
            "own" => json!({ "width": self.own.0, "length": self.own.1 }),
            size => json!({ "sheet": size, "landscape": self.landscape }),
        };
        for (key, value) in [("margin", json!(self.margin)), ("gap", json!(self.gap)), ("check", json!(self.check)), ("add", json!(self.add))] {
            p[key] = value;
        }
        p
    }
}

/// The pieces the last layout left out, and the sheets it made.
#[derive(Clone)]
struct LeftOut {
    names: String,
    boards: Value,
}

fn left_out_id() -> egui::Id {
    egui::Id::unique("schnitt.leftOut")
}

/// Keep what `schnitt.layout` said for the panel.
pub(super) fn laid_out(app: &VectorcraftApp, done: &Value) {
    let Some(ctx) = &app.ui_ctx else { return };
    let names: Vec<&str> = done["tooLargeNames"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let left = LeftOut { names: names.join(", "), boards: done["artboards"].clone() };
    ctx.data_mut(|d| d.insert_temp(left_out_id(), left));
}

/// What an answer of `schnitt.sheets` holds for: the document's state, artboard and selection.
type Asked = ((u64, u64), Option<u32>, Vec<vectorcraft_doc::NodeId>, Option<usize>);

/// What `schnitt.sheets` says of the document, asked again when that has changed, or when other
/// pieces would be laid out: those of the active artboard, or the selected ones.
fn sheets(app: &mut VectorcraftApp) -> Value {
    // The view knows which artboard was gone to; the document learns it only now.
    crate::io::remember_active_artboard(app);
    let step = which::chosen(app);
    let Some(at) = app.session.active().map(|d| ((d.uid, d.revision), d.active_artboard, d.selection.objects.clone(), step)) else {
        return Value::Null;
    };
    let id = egui::Id::unique("schnitt.sheets");
    let known = app.ui_ctx.as_ref().and_then(|ctx| ctx.data(|d| d.get_temp::<(Asked, Value)>(id)));
    if let Some((_, known)) = known.filter(|(when, _)| *when == at) {
        return known;
    }
    let now = app.session.execute("schnitt.sheets", &which::with_step(app, json!({}))).unwrap_or_default();
    if let Some(ctx) = &app.ui_ctx {
        ctx.data_mut(|d| d.insert_temp(id, (at, now.clone())));
    }
    now
}

/// `schnitt.layOut`: `schnitt.layout` with the panel's settings, and `p` over them.
pub fn lay_out(app: &mut VectorcraftApp, p: &Value) -> Result<Value, String> {
    let paper = app.ui_ctx.as_ref().and_then(|ctx| ctx.data(|d| d.get_temp::<Paper>(Paper::id()))).unwrap_or_default();
    let mut all = paper.params();
    for (key, value) in p.as_object().into_iter().flatten() {
        all[key] = value.clone();
    }
    let all = which::with_step(app, all);
    app.run("schnitt.layout", all)
}

/// The numbers of the sheets' artboards.
fn range(app: &mut VectorcraftApp) -> Result<String, String> {
    let range = sheets(app)["range"].as_str().unwrap_or_default().to_owned();
    if range.is_empty() { Err("Lay the pieces out first".to_owned()) } else { Ok(range) }
}

/// `schnitt.savePdf {path?}`: the sheets as a PDF, a page each.
pub fn save_pdf(app: &mut VectorcraftApp, p: &Value) -> Result<Value, String> {
    // Without the document inside, which would hold the other artboards, too. A page longer than
    // 200 inches says so in the file, so that readers do not cut it off.
    let mut params = json!({ "range": range(app)?, "preserveEditing": false, "longPagesInPoints": false });
    if let Some(path) = p["path"].as_str() {
        params["path"] = json!(path);
    }
    crate::io::export_pdf(app, params)
}

/// `schnitt.print`: the Print dialog on the sheets at 100 %. A sheet larger than the paper comes in
/// parts to glue together.
pub fn print(app: &mut VectorcraftApp) -> Result<Value, String> {
    let range = range(app)?;
    let boards = sheets(app)["artboards"].as_array().cloned().unwrap_or_default();
    let fresh = app.session.prefs.last_print_paper.is_empty() && app.session.active().is_some_and(|d| d.doc.print_setup.is_none());
    crate::dialogs::print::open_with(app, |set: &mut PrintSettings| {
        if fresh {
            set.media = Media::A4;
        }
        let (w, h) = set.media.size().unwrap_or((set.width, set.height));
        let side = |b: &Value, key: &str| b[key].as_f64().unwrap_or_default() * PT_PER_CM - 1.0;
        let fits = |b: &Value| {
            let (x, y) = (side(b, "width"), side(b, "length"));
            (x <= w && y <= h) || (x <= h && y <= w)
        };
        set.artboards = PrintArtboards::Range;
        set.range = range;
        set.skip_blank = false;
        set.scale = PrintScale::default();
        if boards.iter().all(fits) {
            set.scaling = PrintScaling::None;
        } else {
            (set.scaling, set.overlap, set.tile_range) = (PrintScaling::TileFull, GLUE, String::new());
        }
    })
}

pub fn layout_section(app: &mut VectorcraftApp, ui: &mut Ui) {
    let before = ui.data(|d| d.get_temp(Paper::id())).unwrap_or_default();
    let mut paper: Paper = before;
    which::field(app, ui);
    sheet_fields(ui, &mut paper);
    let made = sheets(app);
    // Said before the layout, and again after it: these follow the pieces as they are now.
    for line in notice_lines(&made) {
        Text::new(line).show(ui);
    }
    let any = made["artboards"].as_array().is_some_and(|b| !b.is_empty());
    if any && let Some(on) = checkbox(ui, "Keep the Earlier Sheets, Too", paper.add) {
        paper.add = on;
    }
    if paper != before {
        ui.data_mut(|d| d.insert_temp(Paper::id(), paper));
    }
    if clicked(&Button::new(tl!("Lay Out Pieces")).variant(Variant::PRIMARY).show(ui)) {
        super::run(app, "schnitt.layout", which::with_step(app, paper.params()));
    }
    let takes = if which::steps_of(app).is_empty() {
        tl!("Takes the pieces you selected, or all of the artboard. They are copied onto new artboards.")
    } else if which::chosen(app).is_some() {
        tl!("Takes the pieces of this step. They are copied onto new sheets.")
    } else {
        tl!("Takes the pieces you selected, or the newest state of every piece. They are copied onto new sheets.")
    };
    Text::new(takes).show(ui);
    if any {
        let made = sheets(app);
        for line in result(ui, &made) {
            Text::new(line).show(ui);
        }
        Text::new(tl!("When you change a piece afterwards, lay the pieces out again. The new sheets take the place of these.")).show(ui);
    }
    let mut asked = None;
    let _ = Row::new().wrap(true).show(ui, |ui, _| {
        if clicked(&Button::new(tl!("Save Sheets as PDF…")).enabled(any).show(ui)) {
            asked = Some(save_pdf(app, &Value::Null));
        }
        if clicked(&Button::new(tl!("Print Sheets…")).enabled(any).show(ui)) {
            asked = Some(print(app));
        }
    });
    if let Some(Err(e)) = asked {
        app.status(e);
    }
    let note = if any {
        tl!("Print at 100 %. Then measure the check square: each side must be 10 cm long.")
    } else {
        tl!("Once the pieces are laid out, you can save or print the sheets here.")
    };
    Text::new(note).show(ui);
}

/// The first five names of a list, and how many more there are.
fn names_of(names: &[String]) -> String {
    let mut out = names.iter().take(5).cloned().collect::<Vec<_>>().join(", ");
    let more = names.len().saturating_sub(5);
    if more > 0 {
        out.push_str(", ");
        out.push_str(&crate::i18n::fmt(tl!("and {n} more"), &[("n", &more.to_string())]));
    }
    out
}

/// What a layout would leave out, from what `schnitt.sheets` gives: finished pieces on other
/// pages, and pieces without seam allowance.
pub(super) fn notice_lines(made: &Value) -> Vec<String> {
    let mut out = vec![];
    let elsewhere: Vec<String> = made["elsewhere"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|e| format!("{} ({})", e["name"].as_str().unwrap_or_default(), e["artboard"].as_str().unwrap_or_default()))
        .collect();
    if !elsewhere.is_empty() {
        let (one, other) = if made["byStep"] == true {
            ("{n} other piece is not laid out: {names}", "{n} other pieces are not laid out: {names}")
        } else {
            ("{n} piece on another page is not laid out: {names}", "{n} pieces on other pages are not laid out: {names}")
        };
        let line = crate::i18n::tn(elsewhere.len() as u64, one, other);
        out.push(crate::i18n::fmt(&line, &[("names", &names_of(&elsewhere))]));
    }
    let without: Vec<String> = made["without_allowance"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
    if !without.is_empty() {
        out.push(crate::i18n::fmt(tl!("Without seam allowance: {names}"), &[("names", &names_of(&without))]));
    }
    let crossed: Vec<String> = made["crossed"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
    if !crossed.is_empty() {
        out.push(crate::i18n::fmt(tl!("The outline crosses itself, correct it before you cut: {names}"), &[("names", &names_of(&crossed))]));
    }
    out
}

fn checkbox(ui: &mut Ui, label: &'static str, on: bool) -> Option<bool> {
    Checkbox::new(Bind::given(on)).label(tl!(label)).show(ui).value().copied()
}

/// The fields that say what the pieces are laid out on.
fn sheet_fields(ui: &mut Ui, paper: &mut Paper) {
    let name = |s: &str| match s {
        "roll" => tl!("Paper Roll").to_owned(),
        "own" => tl!("Own Size").to_owned(),
        "cloth" => tl!("Cloth, Grain Lengthwise").to_owned(),
        size => size.to_owned(),
    };
    let entries: Vec<Entry<usize>> = SHEETS.iter().enumerate().map(|(i, s)| Entry::new(i, name(s))).collect();
    Field::new(tl!("Sheet")).show(ui, |ui, _| {
        let out = Select::new(tl!("Sheet"), Bind::given(paper.sheet), &entries).show(ui);
        if let Some(i) = out.events.committed() {
            paper.sheet = *i;
        }
    });
    let size = |ui: &mut Ui, label: &'static str, value: &mut f64| {
        if let Some(v) = number(ui, label, Some(*value), 1) {
            *value = v;
        }
    };
    match paper.name() {
        "roll" => {
            size(ui, "Sheet Width (cm)", &mut paper.roll);
            Text::new(tl!("As long as the pieces need. 84.1 cm is the width of A0.")).show(ui);
        }
        "cloth" => size(ui, "Sheet Width (cm)", &mut paper.cloth),
        "own" => {
            size(ui, "Sheet Width (cm)", &mut paper.own.0);
            size(ui, "Sheet Length (cm)", &mut paper.own.1);
        }
        _ => {
            let _ = Row::new().show(ui, |ui, _| {
                for (label, landscape) in [("Portrait", false), ("Landscape", true)] {
                    if ToggleButton::new(tl!(label), Bind::given(paper.landscape == landscape)).show(ui).value().is_some() {
                        paper.landscape = landscape;
                    }
                }
            });
        }
    }
    size(ui, "Sheet Margin (cm)", &mut paper.margin);
    size(ui, "Between the Pieces (cm)", &mut paper.gap);
    if let Some(on) = checkbox(ui, "Check Square of 10 cm", paper.check) {
        paper.check = on;
    }
}

/// How many sheets there are and how large, and what was left out of them.
fn result(ui: &Ui, made: &Value) -> Vec<String> {
    let boards = made["artboards"].as_array().map(Vec::as_slice).unwrap_or_default();
    let mut sizes: Vec<(String, String, u64)> = vec![];
    for b in boards {
        let of = |key: &str| decimal(ui, b[key].as_f64().unwrap_or_default(), 1);
        let (w, l) = (of("width"), of("length"));
        match sizes.last_mut().filter(|s| s.0 == w && s.1 == l) {
            Some(same) => same.2 += 1,
            None => sizes.push((w, l, 1)),
        }
    }
    let line = |(w, l, n): &(String, String, u64)| {
        let n = n.to_string();
        let args = [("n", n.as_str()), ("w", w.as_str()), ("l", l.as_str())];
        let text = if n == "1" { tl!("1 sheet, {w} cm wide and {l} cm long") } else { tl!("{n} sheets, each {w} cm wide and {l} cm long") };
        crate::i18n::fmt(text, &args)
    };
    let mut out: Vec<String> = sizes.iter().map(line).collect();
    // It counts as long as the sheets it was said of are there.
    let left = ui.data(|d| d.get_temp::<LeftOut>(left_out_id())).filter(|l| !l.names.is_empty());
    let there = |l: &LeftOut| l.boards.as_array().is_some_and(|all| all.iter().all(|b| boards.contains(b)));
    if let Some(left) = left.filter(there) {
        out.push(crate::i18n::fmt(tl!("Fits on no sheet: {names}"), &[("names", &left.names)]));
    }
    out
}
