use super::{Ui, VectorcraftApp, json};
use crate::dialogs::new_document;
use craft::i18n::WordSet as _;
use craft::ui::buttons::LinkLook;
use craft::ui::contract::Bind;
use craft::ui::runtime::env::{Overrides, WordRows, WordsOverride, with_env};
use craft::ui::shell::{RecentFile, ShellWords, StartAction, StartLayout, StartScreen, Template};

/// The id of the card after the paper sizes, More Settings, which opens the New Document dialog (`file.newDialog`) for
/// a custom size and units. No paper has this name.
const NEW_DIALOG_CARD: &str = "file.newDialog";

/// The Home screen (`app.home`; with no document open, unless its preference is off).
///
/// VectorDraft: it offers the paper sizes a pattern is drawn on, and no Learn section, whose lessons teach
/// illustration. They stay in Help.
pub(super) fn home(app: &mut VectorcraftApp, ui: &mut Ui, rect: egui::Rect) {
    let recent: Vec<RecentFile> = crate::io::recent_files(app)
        .iter()
        .map(|path| {
            let name = std::path::Path::new(path).file_name().map_or_else(|| path.clone(), |n| n.to_string_lossy().into_owned());
            RecentFile::new(path, name)
        })
        .collect();
    let mut templates: Vec<Template> = new_document::paper()
        .into_iter()
        .map(|s| Template::new(s.name.clone(), s.name.clone(), new_document::paper_line(&s)).page(s.width, s.height))
        .collect();
    // The card shows an upright page, as the papers do; the dialog it opens sets the size.
    templates.push(Template::new(NEW_DIALOG_CARD, tl!("More Settings"), tl!("Custom size and units")).page(612.0, 792.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)));
    let words = recent_words(app.ui_language());
    // Links read in the accent alone, with no underline, and the recent files are headed "Recent Files".
    let set_env = |overrides: &mut Overrides| {
        overrides.values.set(LinkLook::Plain);
        if let Some(words) = words {
            overrides.words = Some(WordsOverride::Overlay(words));
        }
    };
    let start = StartScreen::new(Bind::bound(&mut app.ui.home_view), Bind::bound(&mut app.ui.home_sort), &recent)
        .layout(StartLayout::Column)
        .title(tl!("Welcome to VectorCraft"))
        .subtitle(tl!("Draw patterns, change them and print them."))
        .new_label(tl!("New file"))
        .open_label(tl!("Open"))
        .max_recent(6)
        .templates(&templates)
        .templates_title(tl!("Quickly start a new file"));
    let out = with_env(&mut child, set_env, |ui| start.show(ui));
    for action in out.actions {
        run_action(app, action);
    }
}

/// VectorCraft's heading for the Home screen's recent files, "Recent Files", over the framework's "Recent". Outside
/// English, a language whose catalog does not translate it keeps the framework's translation.
// Workaround for craft-libs#4890: once the craft-libs pin includes it, the start screen's `recent_title` heads the
// list, and this word row is removed.
fn recent_words(lang: crate::i18n::Lang) -> Option<WordRows> {
    const ENGLISH: &str = "Recent Files";
    let shown = crate::i18n::tr(lang, ENGLISH);
    let word = ShellWords::word("startScreen.recent")?;
    (lang == crate::i18n::Lang::EN || shown != ENGLISH).then(|| WordRows::new().row(word, shown))
}

/// What the start screen's user did. A command that fails says why in the status bar (#6160).
fn run_action(app: &mut VectorcraftApp, action: StartAction) {
    fn run(app: &mut VectorcraftApp, id: &str, params: serde_json::Value) {
        if let Err(e) = app.run(id, params) {
            app.status(e);
        }
    }
    match action {
        StartAction::New => run(app, "file.newDialog", json!({})),
        StartAction::Open => run(app, "file.open", json!({})),
        // A failure is reported to the user there.
        StartAction::OpenRecent(path) => drop(crate::io::open_reporting(app, &path.to_string_lossy())),
        StartAction::UseTemplate(name) if name == NEW_DIALOG_CARD => run(app, "file.newDialog", json!({})),
        StartAction::UseTemplate(name) => {
            if let Err(e) = new_document::create_paper(app, &name) {
                app.status(e);
            }
        }
        StartAction::ClearRecent => run(app, "file.clearRecent", json!({})),
        StartAction::RemoveRecent(path) => {
            app.ui.recent_files.retain(|recent| std::path::Path::new(recent) != path);
            app.ui.recent_keys.retain(|recent, _| std::path::Path::new(recent) != path);
        }
        StartAction::RevealRecent(path) => {
            // PLAN: `io::export` is a private module of `io`; `reveal_path` needs a re-export from io.rs (unowned).
            if let Err(e) = crate::io::export::reveal_path(app, &path.to_string_lossy()) {
                app.status(e);
            }
        }
        // The Home screen offers no pinned folders.
        _ => {}
    }
}
