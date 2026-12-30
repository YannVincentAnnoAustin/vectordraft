//! The Macro window: choose a basic block that hangs on formulas and a file of measures, look at
//! what comes out, and insert it. The work is `schnitt.macroPreview` and `schnitt.macro`; the files
//! are read when the window opens, when one is chosen or saved anew, never on every frame.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use craft::host::{PickKind, PickRequest, Picked};
use craft::theme::variant::Tone;
use craft::ui::buttons::Button;
use craft::ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _, clicked};
use craft::ui::dialog::{Dialog, DialogId, DialogResult, DialogStack, StackDialog, dialog_id};
use craft::ui::display::Text;
use craft::ui::layout_components::Row;
use craft::ui::pickers::Select;
use craft::ui::runtime::env::Env;
use craft::ui::sections::{DialogRole, FooterButton, Section};
use craft::ui::style::{StyleCx, TypeRole};
use craft::ui::text::NumberField;
use egui::{Pos2, Sense, Stroke, Ui, pos2, vec2};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::macro_order::{self, Block, Fitting};
use super::{decimal, macro_menu};
use crate::VectorcraftApp;
use crate::file_asks::{self, Owner};

/// `schnitt.macroWindow {path?, measures?, block?}`: open the window.
pub const OPEN: &str = "schnitt.macroWindow";
const KIND: &str = "schnittMacro";
/// How deep below the folder chosen files are looked for, how many entries are looked at, and how
/// many files are offered.
const DEPTH: usize = 3;
const MOST_LOOKED: usize = 5000;
const MOST_FILES: usize = 300;
/// The measure files that are offered.
const TABLES: [&str; 2] = ["xlsx", "smis"];
pub(super) const BLOCKS: [&str; 2] = ["sm2d", "val"];

/// What the window remembers from one time to the next, kept with the preferences.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Memory {
    pub block_folder: Option<PathBuf>,
    pub measure_folder: Option<PathBuf>,
    pub block: Option<PathBuf>,
    pub measures: Option<PathBuf>,
    /// The measure file somebody chose for a block, by the block's file. None in preferences from before
    /// it was kept.
    pub chosen: Option<BTreeMap<String, PathBuf>>,
}

/// A chosen file: a path, or in the browser its name and bytes.
#[derive(Clone, Debug, PartialEq)]
enum Source {
    File(PathBuf),
    Bytes(String, Arc<Vec<u8>>),
}

impl Source {
    fn name(&self) -> String {
        match self {
            Source::File(path) => path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            Source::Bytes(name, _) => name.clone(),
        }
    }

    fn path(&self) -> Option<&Path> {
        match self {
            Source::File(path) => Some(path),
            Source::Bytes(..) => None,
        }
    }
}

/// A file offered in a list.
#[derive(Clone, Debug)]
pub(super) struct Offered {
    pub(super) path: PathBuf,
    pub(super) label: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    BlockFolder,
    BlockFile,
    MeasureFolder,
    MeasureFile,
    Reload,
    Insert,
}

struct MacroDialog {
    memory: Memory,
    block: Option<Source>,
    measures: Option<Source>,
    blocks: Vec<Block>,
    tables: Vec<Offered>,
    /// The number of the draft block of a file that has several.
    draft: usize,
    /// Measures changed by hand for this insertion (cm).
    changes: BTreeMap<String, f64>,
    /// The block's own numbers changed by hand for this insertion.
    numbers: BTreeMap<String, f64>,
    /// These are shown.
    numbers_open: bool,
    preview: Option<Result<Value, String>>,
    /// Excel has the measure file open, so that it may not be saved yet.
    open_in_excel: bool,
    /// The files are to be read again, the lists too.
    stale: bool,
    rescan: bool,
    /// The block is new: the measures that go with it are still to be chosen.
    choose_measures: bool,
    /// The measure file was chosen by somebody: it stays with the block.
    by_hand: bool,
    /// The block has another shape now: of what was changed only what it asks for stays.
    reshaped: bool,
    /// A measure file for just this shape, while another one is in use.
    better: Option<PathBuf>,
    /// Why the last insertion did not happen.
    refused: Option<String>,
    act: Option<Act>,
    /// Folders can be picked and looked through; the browser only picks files.
    folders: bool,
    focused: bool,
}

/// `schnitt.macroWindow`.
pub fn open(app: &mut VectorcraftApp, p: &Value) -> Result<Value, String> {
    let file = |key: &str| p[key].as_str().map(PathBuf::from);
    let block = file("path").map(Source::File);
    let data = p["data"].as_str().map(|text| Source::Bytes(p["name"].as_str().unwrap_or_default().to_owned(), Arc::new(text.as_bytes().to_vec())));
    show(app, block.or(data), file("measures").map(Source::File), p["block"].as_u64().and_then(|i| usize::try_from(i).ok()))
}

fn show(app: &mut VectorcraftApp, block: Option<Source>, measures: Option<Source>, draft: Option<usize>) -> Result<Value, String> {
    let folders = !crate::io::is_web(app) && file_asks::can(app, PickKind::Folder);
    let mut memory = app.ui.schnitt_macro.clone();
    let block = block.or_else(|| memory.block.clone().filter(|p| p.is_file()).map(Source::File));
    if let Some(folder) = block.as_ref().and_then(Source::path).and_then(Path::parent)
        && !memory.block_folder.as_ref().is_some_and(|f| block.as_ref().and_then(Source::path).is_some_and(|p| p.starts_with(f)))
    {
        memory.block_folder = Some(folder.to_path_buf());
    }
    if memory.chosen.is_none() {
        let last = memory.block.as_deref().map(path_key).zip(memory.measures.clone());
        memory.chosen = Some(last.into_iter().collect());
    }
    let choose_measures = measures.is_none();
    let dialog = MacroDialog {
        memory,
        block,
        measures,
        blocks: vec![],
        tables: vec![],
        draft: draft.unwrap_or(0),
        changes: BTreeMap::new(),
        numbers: BTreeMap::new(),
        numbers_open: false,
        preview: None,
        open_in_excel: false,
        stale: true,
        rescan: true,
        choose_measures,
        by_hand: !choose_measures,
        reshaped: false,
        better: None,
        refused: None,
        act: None,
        folders,
        focused: true,
    };
    app.dialogs().ok_or_else(|| tl!("No window is open.").to_owned())?.with(|host| host.open(dialog));
    Ok(json!({ "dialog": KIND }))
}

fn path_key(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// The files below `folder` that end in one of `ends`, with their paths from there as labels. Lock
/// files that Excel leaves beside an open workbook, hidden files and the folders that `skips` names
/// are left out.
pub(super) fn look(folder: &Path, ends: &[&str], skips: fn(&str) -> bool) -> Vec<Offered> {
    let mut out = vec![];
    let mut looked = 0;
    let mut waiting = vec![(folder.to_path_buf(), 0)];
    while let Some((dir, depth)) = waiting.pop() {
        if vectorcraft_engine::file_access::check_read(&dir.to_string_lossy()).is_err() {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            looked += 1;
            if looked > MOST_LOOKED || out.len() >= MOST_FILES {
                return sorted(out);
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || name.starts_with("~$") {
                continue;
            }
            // A linked folder is not followed: it may lead round in a circle.
            let Ok(kind) = entry.file_type() else { continue };
            let path = entry.path();
            if kind.is_dir() {
                if depth < DEPTH && !skips(&name) {
                    waiting.push((path, depth + 1));
                }
            } else if path.extension().is_some_and(|e| ends.iter().any(|end| e.eq_ignore_ascii_case(end))) {
                let label = path.strip_prefix(folder).unwrap_or(&path).to_string_lossy().into_owned();
                out.push(Offered { path, label });
            }
        }
    }
    sorted(out)
}

fn sorted(mut all: Vec<Offered>) -> Vec<Offered> {
    all.sort_by_cached_key(|o| o.label.to_lowercase());
    all
}

/// The measure file a pattern names, when it is there, or one of that name among those offered.
fn linked(block: &Source, named: &str, tables: &[Offered]) -> Option<PathBuf> {
    let named = named.replace('\\', "/");
    let here = block.path().and_then(Path::parent).map(|dir| dir.join(&named)).filter(|p| p.is_file());
    let stem = Path::new(&named).file_stem()?.to_os_string();
    here.or_else(|| tables.iter().find(|t| t.path.file_stem() == Some(stem.as_os_str())).map(|t| t.path.clone()))
}

impl MacroDialog {
    fn params(&self) -> Option<Value> {
        let mut p = match self.block.as_ref()? {
            Source::File(path) => json!({ "path": path.to_string_lossy() }),
            Source::Bytes(_, bytes) => json!({ "data": String::from_utf8_lossy(bytes) }),
        };
        match &self.measures {
            Some(Source::File(path)) => p["measures"] = json!(path.to_string_lossy()),
            Some(Source::Bytes(name, bytes)) => {
                p["measuresData"] = json!(vectorcraft_svg::base64_encode(bytes));
                p["measuresName"] = json!(name);
            }
            None => {}
        }
        p["block"] = json!(self.draft);
        let object = |all: &BTreeMap<String, f64>| Value::Object(all.iter().map(|(k, v)| (k.clone(), json!(v))).collect::<Map<_, _>>());
        p["values"] = object(&self.changes);
        p["variables"] = object(&self.numbers);
        Some(p)
    }

    fn set_block(&mut self, block: Source) {
        if self.block.as_ref() != Some(&block) {
            self.block = Some(block);
            self.draft = 0;
            self.changes.clear();
            self.numbers.clear();
            self.measures = None;
            self.choose_measures = true;
            self.refused = None;
            self.stale = true;
        }
    }

    /// Another shape of the same block: the measures and what was changed stay.
    fn set_shape(&mut self, path: PathBuf) {
        let block = Some(Source::File(path));
        if self.block != block {
            self.block = block;
            self.draft = 0;
            self.reshaped = true;
            self.choose_measures = self.measures.is_none();
            self.refused = None;
            self.stale = true;
        }
    }

    /// The listed block that the chosen file is of.
    fn listed(&self) -> Option<&Block> {
        let path = self.block.as_ref()?.path()?;
        self.blocks.iter().find(|b| b.has(path))
    }

    fn set_measures(&mut self, measures: Source) {
        self.changes.clear();
        self.measures = Some(measures);
        self.choose_measures = false;
        self.by_hand = true;
        self.refused = None;
        self.stale = true;
    }

    fn scan(&mut self, app: &mut VectorcraftApp) {
        self.rescan = false;
        let Some(folder) = self.memory.block_folder.clone().filter(|_| self.folders) else { return };
        self.blocks = macro_menu::read(app, &folder);
        let folder = self.memory.measure_folder.clone().unwrap_or(folder);
        self.tables = look(&folder, &TABLES, |_| false);
    }

    /// Keep the measure file in use for the block, in all its shapes.
    fn note_choice(&mut self) {
        let (Some(block), Some(file)) = (self.block.as_ref().and_then(Source::path), self.measures.as_ref().and_then(Source::path)) else { return };
        let shapes = self.listed().map(|b| b.shapes.iter().map(|s| path_key(&s.path)).collect()).unwrap_or_else(|| vec![path_key(block)]);
        let file = file.to_path_buf();
        self.memory.chosen.get_or_insert_default().extend(shapes.into_iter().map(|s| (s, file.clone())));
    }

    /// The measure file that goes with the block by its name.
    fn fitting(&self) -> Option<Fitting> {
        macro_order::measures_for(self.block.as_ref()?.path()?, &self.blocks, &self.tables)
    }

    /// Let go of the changes that the block in its new shape has no use for.
    fn keep_needed(&mut self, app: &mut VectorcraftApp) {
        let (changes, numbers) = (std::mem::take(&mut self.changes), std::mem::take(&mut self.numbers));
        if changes.is_empty() && numbers.is_empty() {
            return;
        }
        let Some(out) = self.params().and_then(|p| app.session.execute("schnitt.macroPreview", &p).ok()) else { return };
        let kept = |all: BTreeMap<String, f64>, key: &str| {
            let has = |name: &str| out[key].as_array().into_iter().flatten().any(|n| n["name"] == name);
            all.into_iter().filter(|(name, _)| has(name)).collect()
        };
        (self.changes, self.numbers) = (kept(changes, "needs"), kept(numbers, "variables"));
    }

    /// Read the files again and work the block out.
    fn work(&mut self, app: &mut VectorcraftApp) {
        self.stale = false;
        if std::mem::take(&mut self.reshaped) {
            self.keep_needed(app);
        }
        if std::mem::take(&mut self.by_hand) {
            self.note_choice();
        }
        let Some(p) = self.params() else {
            self.preview = None;
            self.better = None;
            return;
        };
        let mut preview = app.session.execute("schnitt.macroPreview", &p).map_err(|e| e.to_string());
        if std::mem::take(&mut self.choose_measures)
            && let (Ok(out), Some(block)) = (&preview, &self.block)
        {
            let named = out["linkedMeasures"].as_str().and_then(|n| linked(block, n, &self.tables));
            let same = self.memory.block.as_deref() == block.path() && block.path().is_some();
            let last = self.memory.measures.clone().filter(|p| p.is_file());
            // What somebody chose for the block goes first, then the file that is called like it.
            let own = block.path().and_then(|p| self.memory.chosen.as_ref()?.get(&path_key(p))).filter(|p| p.is_file()).cloned();
            let chosen = own.or_else(|| Some(self.fitting()?.path)).or(if same { last.or(named) } else { named.or(last) });
            if let Some(path) = chosen {
                self.measures = Some(Source::File(path));
                if let Some(p) = self.params() {
                    preview = app.session.execute("schnitt.macroPreview", &p).map_err(|e| e.to_string());
                }
            }
        }
        // A value given for something that the block does not ask for any more.
        if let Err(e) = &preview
            && !(self.changes.is_empty() && self.numbers.is_empty())
            && (e.contains("does not ask for the measure") || e.contains("has no value of its own"))
        {
            self.changes.clear();
            self.numbers.clear();
            self.stale = true;
        }
        self.preview = Some(preview);
        let used = self.measures.as_ref().and_then(Source::path);
        self.better = self.fitting().filter(|f| f.for_shape && used != Some(f.path.as_path())).map(|f| f.path);
        // Excel keeps a lock file beside a workbook it has open.
        self.open_in_excel = self
            .measures
            .as_ref()
            .and_then(Source::path)
            .is_some_and(|path| path.file_name().is_some_and(|name| path.with_file_name(format!("~${}", name.to_string_lossy())).exists()));
        self.memory.block = self.block.as_ref().and_then(Source::path).map(Path::to_path_buf).or(self.memory.block.take());
        self.memory.measures = self.measures.as_ref().and_then(Source::path).map(Path::to_path_buf).or(self.memory.measures.take());
    }

    /// Why nothing can be inserted now.
    fn blocked(&self) -> Option<String> {
        if self.block.is_none() {
            return Some(tl!("Choose a basic block first.").to_owned());
        }
        let out = match &self.preview {
            None => return Some(tl!("Choose a basic block first.").to_owned()),
            Some(Err(e)) => return Some(crate::i18n::msg(e)),
            Some(Ok(out)) => out,
        };
        if out["ready"] == true {
            return None;
        }
        if let Some(why) = out["measuresError"].as_str() {
            return Some(crate::i18n::msg(why));
        }
        let missing: Vec<String> = out["missing"].as_array().into_iter().flatten().map(named).collect();
        if !missing.is_empty() {
            return Some(crate::i18n::fmt(tl!("These measures are missing: {names}"), &[("names", &missing.join(", "))]));
        }
        if out["parametric"] == true && self.measures.is_none() {
            return Some(tl!("Choose a file of measures first.").to_owned());
        }
        if out["unsolved"].as_array().is_some_and(|u| !u.is_empty()) {
            return Some(tl!("Parts of the basic block could not be worked out.").to_owned());
        }
        Some(tl!("This draft block has nothing to insert.").to_owned())
    }
}

/// A measure as it is named to people.
fn named(m: &Value) -> String {
    let (name, full) = (m["name"].as_str().unwrap_or_default(), m["fullName"].as_str().unwrap_or_default());
    if full.is_empty() { name.to_owned() } else { format!("{name} ({full})") }
}

impl StackDialog for MacroDialog {
    type Result = ();

    fn id(&self) -> DialogId {
        dialog_id(KIND)
    }

    fn key(&self) -> Option<&str> {
        Some(KIND)
    }

    fn show(&mut self, ui: &mut Ui, _: &DialogStack) -> Option<DialogResult<()>> {
        let blocked = self.blocked();
        let insert = FooterButton::new(tl!("Insert").to_owned(), DialogRole::Accept).enabled(blocked.is_none()).stays_open(true);
        let insert = match &blocked {
            Some(why) => insert.disabled_reason(why.clone()),
            None => insert,
        };
        let shown = Dialog::new(tl!("Macro"))
            .buttons([FooterButton::new(tl!("Cancel").to_owned(), DialogRole::Cancel), insert])
            .show(ui, |ui, _| self.body(ui, blocked.as_deref()));
        if shown.output.picked == Some(1) {
            self.act = Some(Act::Insert);
        }
        shown.output.closed.map(|_| DialogResult::Cancel)
    }

    fn confirm(&mut self, _: &egui::Context) -> Option<()> {
        if self.blocked().is_none() {
            self.act = Some(Act::Insert);
        }
        None
    }
}

impl MacroDialog {
    fn body(&mut self, ui: &mut Ui, blocked: Option<&str>) {
        let screen = ui.ctx().content_rect().size();
        // Within what the window leaves a dialog, so that nothing is cut off at the side.
        let width = (screen.x - 360.0).clamp(320.0, 920.0);
        ui.set_width(width);
        self.chooser(ui, true);
        self.shape_choice(ui);
        self.chooser(ui, false);
        self.better_choice(ui);
        if let Some(refused) = &self.refused {
            Text::new(crate::i18n::msg(refused)).tone(Tone::Bad).show(ui);
        }
        let Some(out) = self.preview.clone() else {
            Text::new(tl!("Choose a basic block and a file of measures. The pieces show here before you insert them.")).show(ui);
            return;
        };
        let out = match out {
            Ok(out) => out,
            Err(e) => {
                Text::new(crate::i18n::msg(&e)).tone(Tone::Bad).show(ui);
                return;
            }
        };
        self.draft_choice(ui, &out);
        notes(ui, &out, blocked, self.open_in_excel);
        // The choice of the shape and the hint take their place from the table, so that all still fits the window.
        let shapes = self.listed().is_some_and(|b| b.shapes.len() > 1);
        let taken = 60.0 * f32::from(u8::from(shapes) + u8::from(self.better.is_some()));
        let room = (screen.y - 440.0 - taken).clamp(160.0, 460.0);
        if width < 800.0 {
            self.values(ui, &out, room);
            picture(ui, &out, vec2(width, 260.0));
        } else {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(width * 0.62);
                    self.values(ui, &out, room);
                });
                ui.vertical(|ui| picture(ui, &out, vec2(ui.available_width(), room)));
            });
        }
    }

    /// The list of blocks or of measure files, and the buttons that look somewhere else.
    fn chooser(&mut self, ui: &mut Ui, blocks: bool) {
        let (title, current) = if blocks { (tl!("Basic Block"), self.block.clone()) } else { (tl!("Measures"), self.measures.clone()) };
        Text::new(title).role(TypeRole::BodyStrong).show(ui);
        let path = current.as_ref().and_then(Source::path);
        // A block stands in the list by the shape that is in use, else by the one it starts with.
        let offered: Vec<(&Path, String)> = if blocks {
            self.blocks.iter().filter_map(|b| Some((path.filter(|p| b.has(p)).or_else(|| b.start())?, b.full_label()))).collect()
        } else {
            self.tables.iter().map(|o| (o.path.as_path(), o.label.clone())).collect()
        };
        let mut entries: Vec<Entry<String>> = offered.iter().map(|(path, label)| Entry::new(path_key(path), label.clone())).collect();
        let mut chosen = path.map(path_key).unwrap_or_default();
        // A file from somewhere else heads the list.
        if let Some(current) = current.as_ref().filter(|_| !offered.iter().any(|(p, _)| Some(*p) == path)) {
            entries.insert(0, Entry::new(chosen.clone(), current.name()));
        }
        if current.is_none() {
            entries.insert(0, Entry::new(String::new(), tl!("Choose…")));
        }
        let mut picked = None;
        let mut act = None;
        let empty = offered.is_empty();
        let folder =
            if blocks { self.memory.block_folder.as_ref() } else { self.memory.measure_folder.as_ref().or(self.memory.block_folder.as_ref()) };
        let folders = self.folders;
        let _ = Row::new().wrap(true).show(ui, |ui, _| {
            if folders {
                ui.scope(|ui| {
                    ui.set_width(360.0_f32.min(ui.available_width()));
                    let shown = Select::new(title, Bind::given(chosen.clone()), &entries).id_salt(("macro", blocks)).show(ui);
                    picked = shown.events.committed().filter(|p| !p.is_empty()).cloned();
                });
                let label = if blocks { tl!("Folder of Basic Blocks…") } else { tl!("Folder of Measures…") };
                if clicked(&Button::new(label).show(ui)) {
                    act = Some(if blocks { Act::BlockFolder } else { Act::MeasureFolder });
                }
            } else if let Some(current) = &current {
                Text::new(current.name()).show(ui);
            }
            let label = if blocks { tl!("Basic Block File…") } else { tl!("Measure File…") };
            if clicked(&Button::new(label).show(ui)) {
                act = Some(if blocks { Act::BlockFile } else { Act::MeasureFile });
            }
            if !blocks && clicked(&Button::new(tl!("Reload")).show(ui)) {
                act = Some(Act::Reload);
            }
        });
        if folders
            && empty
            && let Some(folder) = folder
        {
            let text = if blocks { tl!("No basic block (.sm2d) in {folder}.") } else { tl!("No measure file (.xlsx or .smis) in {folder}.") };
            Text::new(crate::i18n::fmt(text, &[("folder", &folder.to_string_lossy())])).show(ui);
        }
        chosen.clear();
        if let Some(path) = picked {
            let source = Source::File(PathBuf::from(path));
            if blocks { self.set_block(source) } else { self.set_measures(source) }
        }
        self.act = act.or(self.act);
    }

    /// The shapes of the block, when it has several.
    fn shape_choice(&mut self, ui: &mut Ui) {
        let Some(block) = self.listed().filter(|b| b.shapes.len() > 1) else { return };
        let entries: Vec<Entry<String>> = block.shapes.iter().map(|s| Entry::new(path_key(&s.path), s.name.clone())).collect();
        let now = self.block.as_ref().and_then(Source::path).map(path_key).unwrap_or_default();
        Text::new(tl!("Shape")).role(TypeRole::BodyStrong).show(ui);
        let picked = ui.scope(|ui| {
            ui.set_width(360.0_f32.min(ui.available_width()));
            Select::new(tl!("Shape"), Bind::given(now), &entries).id_salt("macro-shape").show(ui).events.committed().cloned()
        });
        if let Some(path) = picked.inner {
            self.set_shape(PathBuf::from(path));
        }
    }

    /// Offers the measure file that is for just this shape.
    fn better_choice(&mut self, ui: &mut Ui) {
        let Some(path) = self.better.clone() else { return };
        let file = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut take = false;
        let _ = Row::new().wrap(true).show(ui, |ui, _| {
            Text::new(crate::i18n::fmt(tl!("There is a file of measures for this shape: {file}"), &[("file", &file)])).show(ui);
            take = clicked(&Button::new(tl!("Take This File")).show(ui));
        });
        if take {
            self.set_measures(Source::File(path));
        }
    }

    fn draft_choice(&mut self, ui: &mut Ui, out: &Value) {
        let blocks: Vec<Entry<usize>> = out["blocks"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|b| b["empty"] != true)
            .filter_map(|b| Some(Entry::new(usize::try_from(b["index"].as_u64()?).ok()?, b["name"].as_str().unwrap_or_default().to_owned())))
            .collect();
        if blocks.len() < 2 {
            return;
        }
        let shown = Select::new(tl!("Draft Block"), Bind::given(self.draft), &blocks).show(ui);
        if let Some(draft) = shown.events.committed() {
            self.draft = *draft;
            self.stale = true;
        }
    }

    /// The measures, and below them the block's own numbers when they are opened.
    fn values(&mut self, ui: &mut Ui, out: &Value, room: f32) {
        const HEAD: f32 = 36.0;
        let own = out["variables"].as_array().is_some_and(|v| !v.is_empty());
        if !own {
            self.table(ui, out, room);
            return;
        }
        let room = room - HEAD;
        self.table(ui, out, if self.numbers_open { 0.42 * room } else { room });
        let mut open = self.numbers_open;
        Section::new(tl!("Eases and Values")).open(Bind::bound(&mut open)).show(ui, |ui, _| self.numbers(ui, out, 0.58 * room));
        self.numbers_open = open;
    }

    /// The numbers the block brings itself, each with what the file says about it.
    fn numbers(&mut self, ui: &mut Ui, out: &Value, room: f32) {
        let numbers = &mut self.numbers;
        let mut again = false;
        egui::ScrollArea::vertical().id_salt("schnitt-macro-numbers").max_height(room).auto_shrink([false, true]).show(ui, |ui| {
            egui::Grid::new("schnitt-macro-numbers-table").num_columns(4).striped(true).show(ui, |ui| {
                for head in [tl!("Short Name"), tl!("What It Is"), tl!("Value"), tl!("Note")] {
                    Text::new(head).role(TypeRole::BodyStrong).show(ui);
                }
                ui.end_row();
                for v in out["variables"].as_array().into_iter().flatten() {
                    let name = v["name"].as_str().unwrap_or_default();
                    let (shown, about) = (name.replace('_', " "), v["description"].as_str().unwrap_or_default());
                    let (value, start) = (v["value"].as_f64(), v["start"].as_f64().unwrap_or_default());
                    ui.scope(|ui| {
                        ui.set_max_width(120.0);
                        Text::new(shown.clone()).show(ui);
                    });
                    ui.scope(|ui| {
                        ui.set_max_width(200.0);
                        Text::new(about.to_owned()).show(ui);
                    });
                    ui.horizontal(|ui| {
                        ui.set_max_width(110.0);
                        let field = NumberField::new(format!("{shown} {about}"), Bind::given(value)).max_decimals(3).id_salt(("macro-number", name));
                        if let Some(v) = field.show(ui).events.landed().copied().flatten()
                            && value.is_none_or(|old| (old - v).abs() > 1e-9)
                        {
                            // As the file has it: not changed.
                            if (v - start).abs() > 1e-9 {
                                numbers.insert(name.to_owned(), v)
                            } else {
                                numbers.remove(name)
                            };
                            again = true;
                        }
                    });
                    ui.vertical(|ui| {
                        if !numbers.contains_key(name) {
                            return;
                        }
                        ui.scope(|ui| {
                            ui.set_max_width(150.0);
                            let text = tl!("changed, this time only; the basic block has {n}");
                            Text::new(crate::i18n::fmt(text, &[("n", &decimal(ui, start, digits(start)))])).tone(Tone::Accent).show(ui);
                        });
                        let label = crate::i18n::fmt(tl!("Reset {name}"), &[("name", &shown)]);
                        if clicked(&Button::new(label).id_salt(("macro-number-reset", name)).show(ui)) {
                            numbers.remove(name);
                            again = true;
                        }
                    });
                    ui.end_row();
                }
            });
        });
        self.stale |= again;
    }

    /// The measures the block asks for, each with its value to change and what there is to say.
    fn table(&mut self, ui: &mut Ui, out: &Value, room: f32) {
        let list = |key: &str| out[key].as_array().map(Vec::as_slice).unwrap_or_default();
        let needs = list("needs");
        if needs.is_empty() {
            Text::new(tl!("This basic block needs no measures.")).show(ui);
            return;
        }
        // Measures to be entered in the table itself, which others are worked out from.
        let others: Vec<&Value> = list("missing").iter().filter(|m| needs.iter().all(|n| n["name"] != m["name"])).collect();
        let changes = &mut self.changes;
        let mut again = false;
        egui::ScrollArea::vertical().id_salt("schnitt-macro-measures").max_height(room).auto_shrink([false, true]).show(ui, |ui| {
            egui::Grid::new("schnitt-macro-table").num_columns(4).striped(true).show(ui, |ui| {
                for head in [tl!("Short Name"), tl!("Name"), tl!("Value (cm)"), tl!("Note")] {
                    Text::new(head).role(TypeRole::BodyStrong).show(ui);
                }
                ui.end_row();
                for need in needs {
                    let name = need["name"].as_str().unwrap_or_default();
                    let full = need["fullName"].as_str().unwrap_or_default();
                    Text::new(name.to_owned()).show(ui);
                    ui.scope(|ui| {
                        ui.set_max_width(200.0);
                        Text::new(full.to_owned()).show(ui);
                    });
                    // Where the block takes its own value, that is what the field shows.
                    let own = list("replaced").iter().find(|r| r["name"] == need["name"]).and_then(|r| r["value"].as_f64());
                    let value = own.filter(|_| !changes.contains_key(name)).or_else(|| need["value"].as_f64());
                    ui.horizontal(|ui| {
                        ui.set_max_width(150.0);
                        // Two decimals only where the measure has them.
                        let digits = if value.is_some_and(|v| (v * 10.0 - (v * 10.0).round()).abs() > 1e-6) { 2 } else { 1 };
                        let label = format!("{name} {full} (cm)");
                        let field = NumberField::new(label, Bind::given(value)).fixed_decimals(digits).id_salt(("macro-value", name));
                        if let Some(v) = field.show(ui).events.landed().copied().flatten()
                            && value.is_none_or(|old| (old - v).abs() > 1e-9)
                        {
                            changes.insert(name.to_owned(), v);
                            again = true;
                        }
                    });
                    // The button stands below the words: beside them it would be cut off.
                    ui.vertical(|ui| {
                        let (text, tone) = remark(ui, out, need, changes);
                        ui.scope(|ui| {
                            ui.set_max_width(230.0);
                            let text = Text::new(text);
                            if tone == Tone::Neutral { text } else { text.tone(tone) }.show(ui);
                        });
                        if changes.contains_key(name) {
                            let label = crate::i18n::fmt(tl!("Reset {name}"), &[("name", name)]);
                            if clicked(&Button::new(label).show(ui)) {
                                changes.remove(name);
                                again = true;
                            }
                        }
                    });
                    ui.end_row();
                }
                for m in others {
                    Text::new(m["name"].as_str().unwrap_or_default().to_owned()).show(ui);
                    Text::new(m["fullName"].as_str().unwrap_or_default().to_owned()).show(ui);
                    Text::new("–").show(ui);
                    Text::new(tl!("missing: enter it in the file of measures")).tone(Tone::Bad).show(ui);
                    ui.end_row();
                }
            });
        });
        self.stale |= again;
    }
}

/// How many decimals `v` has, up to three.
fn digits(v: f64) -> usize {
    (0..3).find(|d| (v * 10f64.powi(*d) - (v * 10f64.powi(*d)).round()).abs() < 1e-6).unwrap_or(3) as usize
}

/// What there is to say about one measure.
fn remark(ui: &Ui, out: &Value, need: &Value, changes: &BTreeMap<String, f64>) -> (String, Tone) {
    let name = &need["name"];
    let of = |key: &str| out[key].as_array().into_iter().flatten().find(|m| m["name"] == *name);
    if let Some(missing) = of("missing") {
        let why = missing["why"].as_str().map(|w| format!(": {}", crate::i18n::msg(w))).unwrap_or_default();
        return (format!("{}{why}", tl!("missing")), Tone::Bad);
    }
    if changes.contains_key(name.as_str().unwrap_or_default()) {
        return (tl!("changed, this time only").to_owned(), Tone::Accent);
    }
    let behind: Vec<&str> = need["from"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|n| changes.contains_key(*n)).collect();
    if !behind.is_empty() {
        return (crate::i18n::fmt(tl!("Does not follow {names}: change it here, too"), &[("names", &behind.join(", "))]), Tone::Warn);
    }
    if let Some(replaced) = of("replaced") {
        let text = match replaced["value"].as_f64() {
            Some(v) => crate::i18n::fmt(tl!("Substitute {n} from the basic block"), &[("n", &decimal(ui, v, 1))]),
            None => tl!("Empty: the basic block does without it").to_owned(),
        };
        return (text, Tone::Warn);
    }
    if let Some(doubt) = of("doubts") {
        let empty: Vec<&str> = doubt["empty"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        return (crate::i18n::fmt(tl!("Check: worked out with the empty {names}"), &[("names", &empty.join(", "))]), Tone::Warn);
    }
    (String::new(), Tone::Neutral)
}

/// What stands above the table and the picture.
fn notes(ui: &mut Ui, out: &Value, blocked: Option<&str>, open_in_excel: bool) {
    if open_in_excel {
        Text::new(tl!("The file is open in Excel: what was saved last is read. Save it there, then choose Reload.")).show(ui);
    }
    if let Some(why) = blocked {
        Text::new(why.to_owned()).tone(Tone::Bad).show(ui);
    }
    let unsolved: Vec<String> = out["unsolved"]
        .as_array()
        .into_iter()
        .flatten()
        .take(6)
        .map(|u| format!("{}: {}", u["object"].as_str().unwrap_or_default(), crate::i18n::msg(u["why"].as_str().unwrap_or_default())))
        .collect();
    if !unsolved.is_empty() {
        Text::new(unsolved.join("\n")).show(ui);
    }
}

/// The pieces fitted into `room`, and how large they are together. A file without pieces shows its
/// draft.
fn picture(ui: &mut Ui, out: &Value, room: egui::Vec2) {
    let (Some(width), Some(height)) = (out["width"].as_f64(), out["height"].as_f64()) else { return };
    let size = crate::i18n::fmt(tl!("All together: {w} × {h} cm"), &[("w", &decimal(ui, width, 1)), ("h", &decimal(ui, height, 1))]);
    let points = |v: &Value| -> Vec<Pos2> {
        v.as_array().into_iter().flatten().filter_map(|p| Some(pos2(p[0].as_f64()? as f32, p[1].as_f64()? as f32))).collect()
    };
    let drawing = &out["drawing"];
    let pieces: Vec<&Value> = drawing["pieces"].as_array().into_iter().flatten().collect();
    let strokes: Vec<(Vec<Pos2>, bool, bool)> = if pieces.is_empty() {
        drawing["lines"].as_array().into_iter().flatten().map(|l| (points(&l["points"]), l["dashed"] == true, false)).collect()
    } else {
        let of = |p: &&Value| {
            let inner = p["inner"].as_array().into_iter().flatten().map(|i| (points(&i["points"]), i["dashed"] == true, false));
            std::iter::once((points(&p["outline"]), false, true)).chain(inner).collect::<Vec<_>>()
        };
        pieces.iter().flat_map(of).collect()
    };
    let mut bounds = egui::Rect::NOTHING;
    for p in strokes.iter().flat_map(|s| &s.0) {
        bounds.extend_with(*p);
    }
    let env = Env::of(ui);
    let style = StyleCx::of_env(ui.ctx(), &env);
    let back = style.color(env.tokens.color.surface.canvas).egui();
    let ink = style.color(env.tokens.color.text.normal).egui();
    let faint = style.color(env.tokens.color.text.muted).egui();
    let (rect, response) = ui.allocate_exact_size(vec2(room.x.max(200.0), (room.y - 24.0).max(120.0)), Sense::hover());
    let label = crate::i18n::fmt(tl!("Preview of the pieces. {size}"), &[("size", &size)]);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, label.clone()));
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, back);
    if bounds.is_positive() {
        let inside = rect.shrink(12.0);
        let zoom = (inside.width() / bounds.width()).min(inside.height() / bounds.height());
        let place = |p: Pos2| inside.center() + (p - bounds.center()) * zoom;
        for (line, dashed, outline) in &strokes {
            let line: Vec<Pos2> = line.iter().map(|p| place(*p)).collect();
            let stroke = Stroke::new(if *outline { 1.5 } else { 1.0 }, if *outline { ink } else { faint });
            if *dashed {
                painter.extend(egui::Shape::dashed_line(&line, stroke, 5.0, 3.0));
            } else {
                painter.add(egui::Shape::line(line, stroke));
            }
        }
    }
    Text::new(size).show(ui);
}

/// What the window asked for, done between its frames.
pub(crate) fn pump(app: &mut VectorcraftApp, ctx: &egui::Context) {
    let Some(dialogs) = app.dialogs() else { return };
    let id = dialog_id(KIND);
    if dialogs.with(|host| host.get_by_id::<MacroDialog>(id).is_none()) {
        return;
    }
    let focused = ctx.input(|i| i.focused);
    // The dialog is taken apart here, where the app can be asked for its files.
    let Some(act) = dialogs.with(|host| {
        host.get_mut_by_id::<MacroDialog>(id).map(|d| {
            // Coming back from another program, which may have saved the file anew.
            if focused && !d.focused {
                (d.stale, d.rescan) = (true, true);
            }
            d.focused = focused;
            d.act.take()
        })
    }) else {
        return;
    };
    match act {
        Some(Act::Reload) => edit(app, |d| (d.stale, d.rescan) = (true, true)),
        Some(Act::Insert) => insert(app, ctx),
        Some(act) => pick(app, act),
        None => {}
    }
    refresh(app);
}

fn edit(app: &VectorcraftApp, f: impl FnOnce(&mut MacroDialog)) {
    if let Some(dialogs) = app.dialogs() {
        dialogs.with(|host| {
            if let Some(d) = host.get_mut_by_id::<MacroDialog>(dialog_id(KIND)) {
                f(d);
            }
        });
    }
}

/// Read what is out of date. The files are small: read at once.
fn refresh(app: &mut VectorcraftApp) {
    let Some(dialogs) = app.dialogs() else { return };
    let id = dialog_id(KIND);
    // The dialog is moved out of the host's lock while the engine runs.
    if !dialogs.with(|host| host.get_by_id::<MacroDialog>(id).is_some_and(|d| d.stale || d.rescan)) {
        return;
    }
    let Some(mut work) = dialogs.with(|host| {
        host.get_mut_by_id::<MacroDialog>(id).map(|d| MacroDialog {
            memory: d.memory.clone(),
            block: d.block.clone(),
            measures: d.measures.clone(),
            blocks: std::mem::take(&mut d.blocks),
            tables: std::mem::take(&mut d.tables),
            changes: d.changes.clone(),
            numbers: d.numbers.clone(),
            better: d.better.take(),
            preview: d.preview.take(),
            refused: d.refused.take(),
            act: d.act,
            ..*d
        })
    }) else {
        return;
    };
    if work.rescan {
        work.scan(app);
    }
    if work.stale {
        work.work(app);
    }
    app.ui.schnitt_macro = work.memory.clone();
    edit(app, |d| *d = work);
    if let Some(ctx) = &app.ui_ctx {
        ctx.request_repaint();
    }
}

fn insert(app: &mut VectorcraftApp, ctx: &egui::Context) {
    let Some(dialogs) = app.dialogs() else { return };
    let id = dialog_id(KIND);
    let Some((p, memory)) = dialogs.with(|host| host.get_by_id::<MacroDialog>(id).and_then(|d| Some((d.params()?, d.memory.clone())))) else {
        return;
    };
    match app.run("schnitt.macro", p) {
        Ok(_) => {
            app.ui.schnitt_macro = memory;
            dialogs.with(|host| host.cancel_by_id(ctx, id));
        }
        Err(e) => edit(app, |d| {
            // The files may have changed since they were shown.
            d.refused = Some(e);
            d.stale = true;
        }),
    }
}

/// Ask for a folder or a file and give the answer to the window.
fn pick(app: &mut VectorcraftApp, act: Act) {
    let request = match act {
        Act::BlockFolder => PickRequest::folder("schnitt-macro-blocks"),
        Act::MeasureFolder => PickRequest::folder("schnitt-macro-measures"),
        Act::BlockFile => PickRequest::open("schnitt-macro-block").filter(tl!("Pattern File"), &BLOCKS),
        _ => PickRequest::open("schnitt-macro-measure").filter(tl!("Table of Measures"), &["xlsx", "smis", "vit"]),
    };
    file_asks::ask(app, request, Owner::Free, move |app, picked| {
        let source = match picked {
            Picked::Cancelled => return Ok(Value::Null),
            Picked::Failed(e) => return Err(e),
            Picked::Contents(files) => {
                let (name, bytes) = files.into_iter().next().ok_or("cancelled")?;
                Source::Bytes(name, Arc::new(bytes))
            }
            picked => Source::File(picked.first_path().ok_or("cancelled")?),
        };
        edit(app, |d| match act {
            Act::BlockFolder | Act::MeasureFolder => {
                let folder = source.path().map(Path::to_path_buf);
                if act == Act::BlockFolder {
                    d.memory.block_folder = folder;
                } else {
                    d.memory.measure_folder = folder;
                }
                (d.stale, d.rescan) = (true, true);
            }
            Act::BlockFile => d.set_block(source),
            _ => d.set_measures(source),
        });
        refresh(app);
        Ok(Value::Null)
    });
}

#[cfg(test)]
#[path = "macro_window/tests.rs"]
mod tests;
