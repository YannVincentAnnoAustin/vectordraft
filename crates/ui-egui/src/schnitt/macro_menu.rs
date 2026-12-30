//! The Macro menu: the basic blocks of the folder the Macro window remembers, each by the name its
//! file gives it, those of a subfolder in a submenu ([`super::macro_order`]). A click opens the
//! window with that block.
//!
//! As File › Scripts does with its folder, the folder is read when the app starts, when its window
//! becomes the active one and when a menu opens, never on every frame: a new file shows up without a
//! restart.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use craft::host::{PickRequest, Picked};
use craft::menu::Node;
use serde_json::{Value, json};

use super::macro_order::{self, Block};
use super::macro_window::{self, BLOCKS, look};
use crate::VectorcraftApp;
use crate::file_asks::{self, Owner};
use crate::menus::{Sep, c, named};

/// The menu's name.
pub const NAME: &str = "Macro";
/// `schnitt.macroBlock {path}`: the Macro window with that block.
pub const BLOCK: &str = "schnitt.macroBlock";
/// `schnitt.macroFolder {path?}`: choose the folder the menu lists.
pub const FOLDER: &str = "schnitt.macroFolder";

/// What the folder held when it was read last.
#[derive(Clone, Debug, Default)]
pub struct Listing {
    folder: Option<PathBuf>,
    pub(crate) blocks: Vec<Block>,
    /// The names read before, with the time and size the file had then: a file is read again only
    /// when it was saved anew.
    names: BTreeMap<PathBuf, (Option<SystemTime>, u64, String)>,
    /// Moves on when the list changes, so that the menus are built again.
    pub(crate) revision: u64,
}

/// The menu's items: the listed blocks, then what opens the window and what chooses the folder.
pub fn menu(blocks: &[Block]) -> Vec<Node> {
    let item = |b: &Block| Some(named(b.label.clone(), BLOCK, json!({ "path": b.start()?.to_string_lossy() })));
    let mut items: Vec<Node> = vec![];
    for group in blocks.chunk_by(|a, b| a.group == b.group) {
        let all = group.iter().filter_map(item);
        match group.first().and_then(|b| b.group.clone()) {
            Some(name) => items.push(Node::submenu(name, all.collect())),
            None => items.extend(all),
        }
    }
    if !items.is_empty() {
        items.push(Sep);
    }
    items.extend([c("Macro…", macro_window::OPEN), c("Folder of Basic Blocks…", FOLDER)]);
    items
}

/// Once per pass: read the folder when another one is remembered than was read, and when the window
/// became the active one.
pub(crate) fn poll(app: &mut VectorcraftApp, ctx: &egui::Context) {
    if app.ui.macro_blocks.folder != app.ui.schnitt_macro.block_folder
        || ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::WindowFocused(true))))
    {
        refresh(app);
    }
}

/// Read the folder again.
pub(crate) fn refresh(app: &mut VectorcraftApp) {
    let folder = app.ui.schnitt_macro.block_folder.clone();
    let blocks = folder.as_deref().map(|f| read(app, f)).unwrap_or_default();
    let listing = &mut app.ui.macro_blocks;
    if listing.blocks != blocks {
        listing.revision += 1;
        listing.blocks = blocks;
    }
    listing.folder = folder;
}

/// The blocks below `folder` in their order, by the names their files give them.
pub(super) fn read(app: &mut VectorcraftApp, folder: &Path) -> Vec<Block> {
    let mut before = std::mem::take(&mut app.ui.macro_blocks.names);
    let mut names = BTreeMap::new();
    let mut found = vec![];
    for file in look(folder, &BLOCKS, macro_order::is_put_away) {
        let meta = std::fs::metadata(&file.path).ok();
        let stamp = (meta.as_ref().and_then(|m| m.modified().ok()), meta.map_or(0, |m| m.len()));
        let name = match before.remove(&file.path) {
            Some((time, size, name)) if (time, size) == stamp => name,
            _ => block_name(app, &file.path),
        };
        names.insert(file.path.clone(), (stamp.0, stamp.1, name.clone()));
        found.push((file, name));
    }
    app.ui.macro_blocks.names = names;
    macro_order::blocks(found)
}

/// The name a pattern file gives its first draft block, else the file's own.
fn block_name(app: &mut VectorcraftApp, path: &Path) -> String {
    let listed = app.session.execute("schnitt.blocks", &json!({ "path": path.to_string_lossy() })).unwrap_or_default();
    match listed["blocks"][0]["name"].as_str().map(str::trim).filter(|n| !n.is_empty()) {
        Some(name) => name.to_owned(),
        None => path.file_stem().map(|s| s.to_string_lossy().replace('_', " ")).unwrap_or_default(),
    }
}

/// `schnitt.macroBlock`.
pub fn open_block(app: &mut VectorcraftApp, p: &Value) -> Result<Value, String> {
    let path = p["path"].as_str().ok_or_else(|| "`path` must be a pattern file".to_owned())?;
    macro_window::open(app, &json!({ "path": path }))
}

/// `schnitt.macroFolder`: the folder `path`, or ask for one.
pub fn choose_folder(app: &mut VectorcraftApp, p: &Value) -> Result<Value, String> {
    if let Some(path) = p["path"].as_str() {
        return set_folder(app, Path::new(path));
    }
    Ok(file_asks::ask(app, PickRequest::folder("schnitt-macro-blocks"), Owner::Free, |app, picked| match picked {
        Picked::Cancelled => Ok(Value::Null),
        Picked::Failed(e) => Err(e),
        picked => {
            let path = picked.first_path().ok_or("cancelled")?;
            set_folder(app, &path)
        }
    }))
}

fn set_folder(app: &mut VectorcraftApp, folder: &Path) -> Result<Value, String> {
    vectorcraft_engine::file_access::check_read(&folder.to_string_lossy())?;
    if !folder.is_dir() {
        return Err(tl!("This folder cannot be opened").to_owned());
    }
    app.ui.schnitt_macro.block_folder = Some(folder.to_path_buf());
    refresh(app);
    let count = app.ui.macro_blocks.blocks.len();
    let text = if count == 0 {
        crate::i18n::fmt(tl!("No basic block (.sm2d) in {folder}."), &[("folder", &folder.to_string_lossy())])
    } else {
        tl!("The basic blocks of this folder are now in the Macro menu.").to_owned()
    };
    app.status(text);
    Ok(json!({ "folder": folder.to_string_lossy(), "blocks": count }))
}

#[cfg(test)]
#[path = "macro_menu/tests.rs"]
mod tests;
