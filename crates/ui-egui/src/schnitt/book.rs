//! The panel's section for the functions of the pattern books, and the menu that lists them all. What a
//! function asks for and which values it has comes from [`schnitt_kern::book`], so that a new one needs nothing
//! here but its texts in the other languages.

use craft::menu::Node;
use craft::ui::buttons::ToggleButton;
use craft::ui::contract::{Bind, Entry, FieldLayout, LabelKind, Props as _, Show as _, ShowContainer as _, SideLabel, Sizing};
use craft::ui::display::{Divider, Text};
use craft::ui::form::Field;
use craft::ui::pickers::Select;
use craft::ui::runtime::env::Env;
use craft::ui::style::TypeRole;
use craft::ui::text::{NumberField, NumberKeys};
use egui::Ui;
use schnitt_kern::book::{self, Group, Kind, Pick, Unit, Values};
use serde_json::{Value, json};
use vectorcraft_tools::schnitt::book::{TOOLS, read};

use super::{COMMAND, buttons, decimal, let_go_after_click, set_options, tick};
use crate::VectorcraftApp;
use crate::menus::{cp, sub};

/// The menu's name.
pub const NAME: &str = "Functions";

/// The group of functions the tool `id` has.
pub(super) fn group_of(id: &str) -> Option<&'static Group> {
    TOOLS.iter().find(|(tool, _)| *tool == id).and_then(|(_, key)| Group::of(key))
}

/// Has the tool `id` functions to choose from? Any tool but one for a group that has none yet.
pub(super) fn has_functions(id: &str) -> bool {
    group_of(id).is_none_or(|g| !g.kinds.is_empty())
}

/// Every function under its group and chapter, without groups that have none. A click chooses the tool
/// with that function.
pub fn menu() -> Vec<Node> {
    let of = |tool: &'static str, group: &'static Group| {
        let item = |k: &'static Kind| cp(k.label, COMMAND, json!({ "tool": tool, "kind": k.key }));
        let chapters = chapters(group);
        if let [_] = chapters.as_slice() {
            return sub(group.label, group.kinds.iter().map(item).collect());
        }
        let chapter = |name: &&'static str| sub(name, group.kinds.iter().filter(|k| k.chapter == *name).map(item).collect());
        sub(group.label, chapters.iter().map(chapter).collect())
    };
    TOOLS.iter().filter(|(tool, _)| has_functions(tool)).filter_map(|(tool, key)| Some(of(tool, Group::of(key)?))).collect()
}

/// The chapters of a group in their order.
fn chapters(group: &'static Group) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = vec![];
    group.kinds.iter().for_each(|k| {
        if !out.contains(&k.chapter) {
            out.push(k.chapter);
        }
    });
    out
}

pub(super) fn book_section(app: &mut VectorcraftApp, ui: &mut Ui, tool: &str, group: &'static Group) {
    let o = app.session.tool_options();
    let Some(kind) = o["kind"].as_str().and_then(|k| group.kind(k)) else { return };
    let mut set = kinds(ui, group, kind);
    Text::new(tl!(kind.about)).show(ui);
    set = asks(ui, kind, &o).or(set);
    let mut values = Values::default();
    for f in &kind.fields {
        if let Ok(v) = read(f, &o[f.key]) {
            values.set(f, v);
        }
    }
    for f in kind.fields.iter().filter(|f| kind.shows(f, &values)) {
        // One that is as it starts is not set, so that it goes along when the choice it follows changes.
        let own = |v: Value| if read(f, &v).is_ok_and(|v| (v - values.start(f)).abs() < 1e-9) { Value::Null } else { v };
        set = value(ui, f, &o[f.key]).map(|v| json!({ (f.key): own(v) })).or(set);
    }
    let any = o["taken"].as_array().is_some_and(|t| t.iter().any(|n| n.as_u64() > Some(0)));
    let all = [("Draw It", json!({ "do": "draw" }), o["ready"] == true), ("Take Back the Last Click", json!({ "do": "back" }), any)];
    set = buttons(ui, &all).or(set);
    said(app, ui, &o);
    set_options(app, tool, set);
}

/// The functions of the group under their chapters.
fn kinds(ui: &mut Ui, group: &'static Group, now: &'static Kind) -> Option<Value> {
    let chapters = chapters(group);
    let mut all: Vec<Entry<&'static str>> = vec![];
    for chapter in &chapters {
        if chapters.len() > 1 {
            all.push(Entry::heading(tl!(chapter).to_owned()));
        }
        all.extend(group.kinds.iter().filter(|k| k.chapter == *chapter).map(|k| Entry::new(k.key, tl!(k.label).to_owned())));
    }
    let chosen =
        Field::new(tl!("Function")).show(ui, |ui, _| Select::new(tl!("Function"), Bind::given(now.key), &all).show(ui).events.committed().copied());
    let chosen = chosen.inner.flatten()?;
    let_go_after_click(ui);
    Some(json!({ "kind": chosen }))
}

/// What a button keeps free of its text at both ends together (points).
const BUTTON_ENDS: f32 = 28.0;
/// What a choice and the label beside it keep free (points).
const SELECT_ENDS: f32 = 60.0;
/// What the label of a field keeps free (points).
const LABEL_END: f32 = 12.0;

/// Has `text` room on one line here, with `less` kept free?
fn fits(ui: &Ui, text: &str, less: f32) -> bool {
    let font = egui::FontId::proportional(Env::of(ui).tokens.tokens().typography.label.size);
    ui.painter().layout_no_wrap(text.to_owned(), font, ui.visuals().text_color()).size().x + less <= ui.available_width()
}

/// What has to be clicked, each a button that makes it the next: with a tick once it is.
fn asks(ui: &mut Ui, kind: &Kind, o: &Value) -> Option<Value> {
    if kind.asks.is_empty() {
        Text::new(tl!("Nothing to click. Enter draws it on the artboard.")).show(ui);
        return None;
    }
    let mut set = None;
    Text::new(tl!("Click One After the Other")).role(TypeRole::BodyStrong).show(ui);
    for (i, ask) in kind.asks.iter().enumerate() {
        let taken = o["taken"][i].as_u64().unwrap_or(0);
        let label = tl!(ask.label);
        let mut text = match taken {
            0 => label.to_owned(),
            1 if ask.most == 1 => format!("✓ {label}"),
            n => format!("✓ {label} ({n})"),
        };
        if taken == 0 && ask.least == 0 {
            text = crate::i18n::fmt(tl!("{what} (if you like)"), &[("what", &text)]);
        }
        let on = o["ask"] == json!(i);
        if ToggleButton::new(text.clone(), Bind::given(on)).id_salt(("ask", i)).sizing(Sizing::FillWidth).show(ui).value().is_some() {
            set = Some(json!({ "ask": i }));
            let_go_after_click(ui);
        }
        // The one that is waited for is read whole, even where the button cuts it off.
        if on && !fits(ui, &text, BUTTON_ENDS) {
            Text::new(text).show(ui);
        }
    }
    let now = o["ask"].as_u64().and_then(|i| usize::try_from(i).ok()).and_then(|i| kind.asks.get(i));
    let at = o["ask"].as_u64().and_then(|i| usize::try_from(i).ok()).unwrap_or_default();
    let waits = kind.asks.get(at + 1).is_some_and(|a| a.least > 0);
    if now.is_some_and(|a| a.most > 1) && waits
        || at > 0 && kind.asks.get(at - 1).is_some_and(|a| a.most > 1) && kind.asks.get(at).is_some_and(|a| a.least > 0)
    {
        Text::new(tl!("One click each. With Shift you take several seams for the same side.")).show(ui);
    } else if now.is_some_and(|a| a.most > 1) {
        Text::new(tl!("Click as many as you need. A click on one of them again lets it go.")).show(ui);
    } else if now.is_some_and(|a| a.what == Pick::Edge) {
        Text::new(tl!("Near a corner the click catches on the corner.")).show(ui);
    }
    set
}

/// The field for a value; what was set in this pass.
fn value(ui: &mut Ui, f: &book::Field, now: &Value) -> Option<Value> {
    match f.entry {
        book::Entry::Tick(_) => tick(ui, now == true, tl!(f.label)).map(|on| json!(on)),
        book::Entry::Choice(all) => {
            let entries: Vec<Entry<&str>> = all.iter().map(|(key, name)| Entry::new(*key, tl!(name).to_owned())).collect();
            let at = all.iter().map(|(key, _)| *key).find(|key| now == key).unwrap_or_default();
            // Beside a long label the longest choice would be cut off: then the label stands above.
            let longest = all.iter().map(|(_, name)| tl!(name)).max_by_key(|name| name.chars().count()).unwrap_or_default();
            let beside = fits(ui, &format!("{} {longest}", tl!(f.label)), SELECT_ENDS);
            let set = Field::new(tl!(f.label))
                .layout(if beside { FieldLayout::Beside } else { FieldLayout::Above })
                .id_salt(f.key)
                .show(ui, |ui, _| Select::new(tl!(f.label), Bind::given(at), &entries).id_salt(f.key).show(ui).events.committed().copied());
            let set = set.inner.flatten()?;
            let_go_after_click(ui);
            Some(json!(set))
        }
        book::Entry::Number { unit, .. } => {
            let digits = if unit == Unit::Count { 0 } else { 2 };
            measure(ui, f, unit, now.as_f64(), digits).map(|v| json!(v))
        }
    }
}

fn measure(ui: &mut Ui, f: &book::Field, unit: Unit, now: Option<f64>, digits: usize) -> Option<f64> {
    let name = tl!(f.label);
    let label = match unit {
        Unit::Cm => format!("{name} (cm)"),
        Unit::Degrees => format!("{name} (°)"),
        Unit::Percent => format!("{name} (%)"),
        Unit::Factor => crate::i18n::fmt(tl!("{what} (times)"), &[("what", name)]),
        Unit::Count => name.to_owned(),
    };
    if fits(ui, &label, LABEL_END) {
        return super::number_named(ui, label, f.key, now, digits).map(|v| f.clamped(v));
    }
    // A label longer than the panel is wide stands above, on as many lines as it takes.
    Text::new(format!("{label}:")).show(ui);
    let hidden = Field::new(label.clone()).side(SideLabel::new().kind(LabelKind::Hidden)).id_salt(f.key);
    let number = |ui: &mut Ui| {
        let field = NumberField::new(label.clone(), Bind::given(now)).fixed_decimals(digits).id_salt(f.key).keys(NumberKeys::Bar);
        field.show(ui).events.landed().copied().flatten()
    };
    let set = hidden.show(ui, |ui, _| number(ui));
    set.inner.flatten().map(|v| f.clamped(v))
}

/// The numbers and warnings that come with what is shown.
fn said(app: &VectorcraftApp, ui: &mut Ui, o: &Value) {
    let says = o["says"].as_array().map_or(&[][..], Vec::as_slice);
    if !says.is_empty() {
        Divider::horizontal().show(ui);
    }
    for s in says {
        let (label, unit) = (s["label"].as_str().unwrap_or_default(), s["unit"].as_str().unwrap_or_default());
        // Next to nothing is no "-0.00".
        let v = s["value"].as_f64().filter(|v| v.abs() >= 0.005).unwrap_or_default();
        let v = match unit {
            "cm" => format!("{} cm", decimal(ui, v, 2)),
            "degrees" => format!("{}°", decimal(ui, v, 1)),
            "percent" => format!("{} %", decimal(ui, v, 1)),
            "count" => decimal(ui, v, 0),
            _ => decimal(ui, v, 2),
        };
        Text::new(format!("{}: {v}", crate::i18n::msg(label))).show(ui);
    }
    for note in o["notes"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        Text::new(crate::i18n::msg(note)).show(ui);
    }
    if let Some(e) = o["error"].as_str().filter(|text| app.session.tool_said() != Some(text)) {
        Text::new(crate::i18n::msg(e)).show(ui);
    }
}
