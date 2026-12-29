//! Line profiles in the menus: a submenu gives the selected lines the look and the role of one
//! (`schnitt.profile`), a dialog saves the selected line's look as a new one, and a list changes,
//! renames and deletes them.

use craft::menu::Node;
use craft::ui::contract::Bind;
use craft::ui::patterns::form_dialogs::{DialogFields, HostedParamDialog, Param, ParamDialog, ParamKind, ParamResult};
use craft::ui::runtime::env::UnitKind;
use serde_json::{Map, Value, json};
use vectorcraft_doc::{NodeId, NodeKind};
use vectorcraft_engine::cmd::LineProfile;
use vectorcraft_tools::schnitt::profile::Role;

use super::notice;
use crate::VectorcraftApp;
use crate::dialogs::preset_manager::{self, Detail, ManagerAction, ManagerEvent, ManagerRow, Source};
use crate::dialogs::{form, host};
use crate::menus::{Sep, c, cp, named, sub};

/// The submenu's name.
pub const NAME: &str = "Line Profile";
/// `schnitt.profile {name}`: the lines take the profile.
pub const APPLY: &str = "schnitt.profile";
/// `schnitt.saveProfile {name?, ids?}`: the selected line's look as a new profile.
pub const SAVE: &str = "schnitt.saveProfile";
/// `schnitt.manageProfiles`: the list of the profiles.
pub const MANAGE: &str = "schnitt.manageProfiles";

/// The dialogs' keys.
const SAVE_KIND: &str = "schnittSaveProfile";
const MANAGE_KIND: &str = "schnittLineProfiles";

/// The built-in profiles by their role, as the commands call them.
const BUILT_IN: [&str; 3] = ["Main Line", "Construction Line", "Cutting Line"];

pub fn is_built_in(name: &str) -> bool {
    BUILT_IN.contains(&name)
}

/// The names of the saved profiles.
pub fn saved_names(app: &VectorcraftApp) -> Vec<String> {
    app.session.line_profiles().into_iter().filter(|p| !p.built_in).map(|p| p.name).collect()
}

/// The submenu: the built-in profiles, the ones called `saved`, then what makes and changes them.
pub fn submenu(saved: &[String]) -> Node {
    let mut items: Vec<Node> = BUILT_IN.iter().map(|name| cp(name, APPLY, json!({ "name": name }))).collect();
    if !saved.is_empty() {
        items.push(Sep);
        items.extend(saved.iter().map(|name| named(name.clone(), APPLY, json!({ "name": name }))));
    }
    items.extend([Sep, c("Save as New Line Profile…", SAVE), c("Manage Line Profiles…", MANAGE)]);
    sub(NAME, items)
}

/// The submenu in the canvas menu. After a right-click on a line of a group it is for that line alone, not for
/// all lines of the piece.
pub fn context_submenu(app: &VectorcraftApp) -> Node {
    let mut menu = submenu(&saved_names(app));
    let line = app.ui.context_line.filter(|(uid, id)| {
        app.session.active().is_some_and(|st| st.uid == *uid && st.doc.node(*id).is_some_and(|n| matches!(n.kind, NodeKind::Path { .. })))
    });
    if let (Some((_, id)), Node::Submenu { children, .. }) = (line, &mut menu) {
        for item in children {
            let Node::Item(item) = item else { continue };
            match (item.command.id.as_str(), &mut item.command.params) {
                (APPLY | SAVE, Value::Object(p)) => {
                    p.insert("ids".into(), json!([id.0]));
                }
                (SAVE, p) => *p = json!({ "ids": [id.0] }),
                _ => {}
            }
        }
    }
    menu
}

/// The lines that the params `p` name, if they do.
fn given(p: &Value) -> Option<Vec<NodeId>> {
    p["ids"].as_array().map(|ids| ids.iter().filter_map(Value::as_u64).map(NodeId).collect())
}

/// Do all the lines that a menu item with the params `p` is for have the profile that it gives?
pub fn is_current(app: &VectorcraftApp, p: &Value) -> bool {
    let now = match given(p) {
        Some(ids) => app.session.line_profile_of(&ids),
        None => app.session.line_profile_now(),
    };
    p["name"].as_str().is_some_and(|name| now.as_deref() == Some(name))
}

/// Run `id`; a refusal is told without the command's name.
fn run(app: &mut VectorcraftApp, id: &str, p: Value) -> Result<Value, String> {
    app.run(id, p).map_err(|e| notice::reason(&e).to_owned())
}

/// `schnitt.saveProfile {name?, ids?}`: with a name it saves, otherwise it asks for one.
pub fn save(app: &mut VectorcraftApp, p: &Value) -> Result<Value, String> {
    let lines = given(p);
    let params = {
        let lines = lines.clone();
        move |name: Value| match &lines {
            Some(ids) => json!({ "name": name, "ids": ids.iter().map(|i| i.0).collect::<Vec<_>>() }),
            None => json!({ "name": name }),
        }
    };
    if p["name"].is_string() {
        return run(app, "schnitt.profileSave", params(p["name"].clone()));
    }
    // What stops it is said before anything is asked.
    app.session.line_look(lines.as_deref())?;
    let rows = vec![
        Param::new("name", tl!("Name"), ParamKind::text("")),
        Param::read_only_text("__what", "", tl!("Colour, weight, dashes, caps and corners are taken from the selected line.")),
    ];
    let fields = form::fields_of(&rows, &Map::from_iter([("name".to_owned(), json!(""))]));
    let ok = move |app: &mut VectorcraftApp, result: &ParamResult| {
        let name = form::json_of(&[], &result.fields).remove("name").unwrap_or_default();
        let saved = run(app, "schnitt.profileSave", params(json!(name))).map_err(|e| crate::i18n::msg(&e))?;
        let name = saved["name"].as_str().unwrap_or_default();
        app.status(crate::i18n::fmt(tl!("Saved the line profile {name}"), &[("name", name)]));
        Ok(())
    };
    let opened = app.ui_ctx.clone().and_then(|ctx| {
        let dialog = HostedParamDialog::new(&ctx, SAVE_KIND, fields, move |f| {
            ParamDialog::new(SAVE_KIND, tl!("Save as New Line Profile"), rows.clone()).values(Bind::bound(f)).ok_label(tl!("Save").into())
        });
        host::open_held(app, dialog, ok)
    });
    if opened.is_none() {
        app.status(tl!("No window to show the dialog in.").to_string());
    }
    Ok(json!({ "dialog": SAVE_KIND }))
}

/// How the list of profiles reads and changes them.
pub(crate) static SOURCE: Source = Source {
    key: MANAGE_KIND,
    title: || tl!("Line Profiles").to_string(),
    actions: &[ManagerAction::Reset, ManagerAction::Delete],
    editor: false,
    renames: true,
    rows,
    stored: |app, name| find(app, name).map(|p| json!([p.look, p.role.key()])).unwrap_or_default(),
    detail,
    run: carry_out,
};

/// `schnitt.manageProfiles`: the list, on the profile that the selected lines have.
pub fn manage(app: &mut VectorcraftApp) -> Result<Value, String> {
    let now = app.session.line_profile_now().unwrap_or_default();
    preset_manager::open(app, &SOURCE, &now);
    Ok(json!({ "dialog": MANAGE_KIND }))
}

fn find(app: &VectorcraftApp, name: &str) -> Option<LineProfile> {
    app.session.line_profiles().into_iter().find(|p| p.name == name)
}

fn rows(app: &VectorcraftApp) -> Vec<ManagerRow> {
    let row = |p: LineProfile| {
        let label = if p.built_in { tl!(&p.name).to_owned() } else { p.name.clone() };
        ManagerRow { name: p.name, label, built_in: p.built_in }
    };
    app.session.line_profiles().into_iter().map(row).collect()
}

/// The rows of a profile's look.
fn look_rows() -> Vec<Param> {
    let choice = |all: [(&str, &str); 3]| ParamKind::choice(all.map(|(id, name)| (id.to_owned(), name.to_owned().into())).into(), None);
    let caps = [("butt", tl!("Butt Cap")), ("round", tl!("Round Cap")), ("square", tl!("Projecting Cap"))];
    let joins = [("miter", tl!("Miter Join")), ("round", tl!("Round Join")), ("bevel", tl!("Bevel Join"))];
    let length = |usual| ParamKind::number(Some(0.0), Some(1000.0), usual, 1.0, 2);
    vec![
        Param::new("color", tl!("Color:"), ParamKind::color(None)),
        Param::new("width", tl!("Weight:"), ParamKind::number(Some(0.05), Some(100.0), 1.0, 0.25, 2)).unit(UnitKind::Points),
        Param::new("dashed", tl!("Dashed Line"), ParamKind::bool(false)),
        Param::new("dash", tl!("Dash:"), length(6.0)).unit(UnitKind::Points).enabled_when("dashed", true),
        Param::new("gap", tl!("Gap:"), length(4.0)).unit(UnitKind::Points).enabled_when("dashed", true),
        Param::new("cap", tl!("Cap:"), choice(caps)),
        Param::new("join", tl!("Corner:"), choice(joins)),
    ]
}

/// The values of [`look_rows`] for `p`.
fn values(p: &LineProfile) -> Map<String, Value> {
    let pattern = p.look.dash.as_ref().map(|d| d.pattern.as_slice()).unwrap_or_default();
    let dash = pattern.first().copied().unwrap_or(6.0);
    // As the command and the rows have them.
    let id = |v: &Value| v.as_str().unwrap_or_default().to_lowercase();
    let v = json!({
        "color": p.look.color.to_hex(), "width": p.look.width, "dashed": !pattern.is_empty(), "dash": dash,
        // A dash alone is as long as its gap.
        "gap": pattern.get(1).copied().unwrap_or(if pattern.is_empty() { 4.0 } else { dash }),
        "cap": id(&json!(p.look.cap)), "join": id(&json!(p.look.join)),
    });
    v.as_object().cloned().unwrap_or_default()
}

fn detail(app: &VectorcraftApp, name: &str) -> Vec<Detail> {
    let Some(p) = find(app, name) else { return vec![] };
    let what = match p.role {
        Role::Main => tl!("Bounds pattern pieces"),
        Role::Construction => tl!("Bounds no pattern piece"),
        Role::Cut => tl!("Bounds no pattern piece; you can cut along it"),
    };
    let rows = look_rows();
    let fields = form::fields_of(&rows, &values(&p));
    vec![
        Detail::Text(what.to_owned()),
        Detail::Rows(rows, fields, false),
        Detail::Note(tl!("Lines you have drawn stay as they are until you choose the profile for them again.").to_owned()),
        Detail::Note(tl!("For a new profile, right-click a line that looks as it should and choose Save as New Line Profile.").to_owned()),
    ]
}

/// What `fields` changes of the profile `p`, as params of `schnitt.profileSet`.
fn changes(p: &LineProfile, fields: &DialogFields) -> Map<String, Value> {
    let (old, mut new) = (values(p), form::json_of(&look_rows(), fields));
    let same = |new: &Map<String, Value>, key: &str| match (old[key].as_f64(), new.get(key).and_then(Value::as_f64)) {
        (Some(a), Some(b)) => (a - b).abs() < 1e-9,
        _ => new.get(key).is_none_or(|v| *v == old[key]),
    };
    let dash_stays = ["dashed", "dash", "gap"].iter().all(|k| same(&new, k));
    let dash = if new.get("dashed") == Some(&json!(true)) { json!([new.get("dash"), new.get("gap")]) } else { json!([]) };
    for key in ["color", "width", "cap", "join"] {
        if same(&new, key) {
            new.remove(key);
        }
    }
    new.retain(|k, _| !["dashed", "dash", "gap"].contains(&k.as_str()));
    // More than one dash and gap stay as they are until these are typed.
    if !dash_stays {
        new.insert("dash".into(), dash);
    }
    new
}

fn carry_out(app: &mut VectorcraftApp, event: &ManagerEvent, current: &str) -> Result<Option<String>, String> {
    match event {
        ManagerEvent::Action(ManagerAction::Reset) => {
            run(app, "schnitt.profileSet", json!({ "name": current, "reset": true }))?;
            Ok(None)
        }
        ManagerEvent::Action(ManagerAction::Delete) => {
            let all = app.session.line_profiles();
            let at = all.iter().position(|p| p.name == current).unwrap_or(0);
            run(app, "schnitt.profileDelete", json!({ "name": current }))?;
            Ok(all.get(at.saturating_sub(1)).map(|p| p.name.clone()))
        }
        ManagerEvent::Rename(name) if name.trim() != current => {
            let saved = run(app, "schnitt.profileSet", json!({ "name": current, "newName": name }))?;
            Ok(saved["name"].as_str().map(str::to_owned))
        }
        ManagerEvent::Edited(fields) => {
            let Some(p) = find(app, current) else { return Ok(None) };
            let mut set = changes(&p, fields);
            if !set.is_empty() {
                set.insert("name".into(), json!(current));
                run(app, "schnitt.profileSet", Value::Object(set))?;
            }
            Ok(None)
        }
        _ => Ok(None),
    }
}
