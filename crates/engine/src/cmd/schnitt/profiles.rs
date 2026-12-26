//! Line profiles: what the lines of a pattern look like and what they are for (a main line, a
//! construction line, a line to cut along). The looks and the profiles the user saved are kept with
//! the preferences ([`crate::Prefs::line_profiles`]), so every document has them. A path keeps which
//! profile it was given ([`vectorcraft_tools::schnitt::profile`]); a profile that changes later
//! leaves the lines alone until it is chosen for them again.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use vectorcraft_color::{Color, Paint};
use vectorcraft_doc::{Dash, Document, LineCap, LineJoin, Node, NodeId, NodeKind, StrokeLayer};
use vectorcraft_tools::schnitt::bridge;
use vectorcraft_tools::schnitt::profile::{self, Role};

use super::super::{CommandSpec, always, bad, cmd, color_param, given, given_objects, has_doc, number_or, switch_or, text_param};
use super::take::DASHES;
use crate::{EngineError, Result, Session};

const APPLY: &str = "schnitt.profile";
const SAVE: &str = "schnitt.profileSave";
const CHANGE: &str = "schnitt.profileSet";
const DELETE: &str = "schnitt.profileDelete";

/// The most profiles a user can save, and the longest name of one (letters).
const MOST: usize = 50;
const LONGEST: usize = 60;
/// How many of its earlier names a profile remembers, for the lines that were given it by one.
const FORMER: usize = 8;
/// The widths of a line, and the longest dash (pt).
const WIDTHS: std::ops::RangeInclusive<f64> = 0.05..=100.0;
const LONGEST_DASH: f64 = 1_000.0;
/// So many dashes and gaps a stroke has at most.
const DASH_PARTS: usize = 6;

const CAPS: [(LineCap, &str); 3] = [(LineCap::Butt, "butt"), (LineCap::Round, "round"), (LineCap::Square, "square")];
const JOINS: [(LineJoin, &str); 3] = [(LineJoin::Miter, "miter"), (LineJoin::Round, "round"), (LineJoin::Bevel, "bevel")];

const NO_LINE: &str = "Select one or more lines first";
const LOCKED: &str = "The lines are locked or hidden";
const NO_LINES_AMONG: &str = "Only lines take a line profile. Marks, labels and the edge of a seam allowance keep their look";
const NO_PIECE: &str = "An outline is now a line that bounds nothing, so it is no pattern piece any more. Choose Main Line to make it one again";
const SOME_LOCKED: &str = "Some lines are locked or hidden and stayed as they are";
const UNEQUAL: &str = "The selected lines look different. Select one that looks as the profile should";
const NO_STROKE: &str = "The line needs a stroke in one plain colour";

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            query "schnitt.profiles",
            "List Line Profiles",
            [],
            None,
            "{} → {profiles: [{name, builtIn, role: \"main\" (its lines bound pieces)|\"construction\"|\"cut\" (they bound none), changed: a built-in one that looks other than at first, color: \"#rrggbb\", width: pt, dash: [pt…] (empty: solid), cap: \"butt\"|\"round\"|\"square\", join: \"miter\"|\"round\"|\"bevel\", miterLimit}], current: the name of the profile that all selected lines have, or null} the built-in line profiles, then the saved ones",
            always,
            list
        ),
        cmd!(
            "schnitt.profile",
            "Line Profile",
            [],
            None,
            "{name: a line profile (schnitt.profiles), ids?: [paths or groups] (default: the selection)} gives the lines, in groups all of them, the look of the profile, and notes on them which one it is. Lines of Construction Line and Cutting Line bound no pattern piece, those of Main Line do, whatever their dashes. The shape stays; marks, labels and the edge of a seam allowance are left out. One undo step, none when nothing changes → {name, ids: the lines, warning?}",
            has_doc,
            apply
        ),
        cmd!(
            query "schnitt.profileSave",
            "Save as New Line Profile…",
            [],
            None,
            "{name (unique, 60 letters at most), id?: a path, or ids?: [paths or groups] (default: the selected lines; all of them must look alike)} saves the look of the line (stroke colour, width, dashes, caps and joins) as a new line profile, with what the line is for: a line without a profile is a construction line when it is dashed, else a main line. Kept with the preferences; the line stays as it is → {name, role}",
            has_doc,
            save
        ),
        cmd!(
            query "schnitt.profileSet",
            "Change Line Profile",
            [],
            None,
            "{name: a line profile, newName?: (saved ones only), color?, width?: pt, dash?: [pt…] (dash, gap…; empty: solid), cap?: \"butt\"|\"round\"|\"square\", join?: \"miter\"|\"round\"|\"bevel\", miterLimit?, reset?: true gives a built-in one its first look back} changes a line profile. Lines that have it stay as they are until it is chosen for them again → {name}",
            always,
            change
        ),
        cmd!(
            query "schnitt.profileDelete",
            "Delete Line Profile",
            [],
            None,
            "{name: a saved line profile} deletes it; built-in ones stay. Lines that have it keep their look and what they are for → {deleted}",
            always,
            delete
        ),
    ]
}

/// What a profile's lines look like.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LineLook {
    pub color: Color,
    /// Weight in points.
    pub width: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dash: Option<Dash>,
    #[serde(default)]
    pub cap: LineCap,
    #[serde(default)]
    pub join: LineJoin,
    #[serde(default = "ten")]
    pub miter_limit: f64,
}

fn ten() -> f64 {
    10.0
}

impl LineLook {
    /// What the built-in profile of `role` looks like at first.
    fn first(role: Role) -> Self {
        let (color, width, dash) = match role {
            Role::Main => (Color::BLACK, 1.0, None),
            Role::Construction => (Color::rgb(0.5, 0.5, 0.5), 0.5, Some(Dash { pattern: DASHES.to_vec(), ..Dash::default() })),
            Role::Cut => (Color::BLACK, 1.5, None),
        };
        Self { color, width, dash, cap: LineCap::Butt, join: LineJoin::Miter, miter_limit: ten() }
    }

    /// The look of line `n`, when its stroke is of one plain colour.
    fn of(n: &Node) -> Option<Self> {
        let s = n.appearance.stroke().filter(|s| s.visible)?;
        let dash = s.dash.clone().filter(Dash::is_dashed);
        let look = Self { color: s.paint.color()?, width: s.width, dash, cap: s.cap, join: s.join, miter_limit: s.miter_limit };
        look.checked().ok()
    }

    /// The look, or why it is none.
    fn checked(self) -> std::result::Result<Self, String> {
        if !WIDTHS.contains(&self.width) {
            return Err("The width must be from 0.05 to 100 pt".into());
        }
        if !(1.0..=500.0).contains(&self.miter_limit) {
            return Err("The miter limit must be from 1 to 500".into());
        }
        if let Some(d) = &self.dash
            && !(d.pattern.len() <= DASH_PARTS && d.offset.is_finite() && d.is_dashed() && d.pattern.iter().all(|v| *v <= LONGEST_DASH))
        {
            return Err("The dashes must be up to 6 lengths from 0 to 1000 pt, not all 0".into());
        }
        Ok(self)
    }

    /// The stroke `old` with this look. Arrowheads stay.
    fn stroke(&self, old: Option<&StrokeLayer>) -> StrokeLayer {
        let new = StrokeLayer::new(Paint::solid(self.color), self.width);
        let arrows = old.cloned().unwrap_or_else(|| new.clone());
        StrokeLayer {
            dash: self.dash.clone(),
            cap: self.cap,
            join: self.join,
            miter_limit: self.miter_limit,
            start_arrow: arrows.start_arrow,
            end_arrow: arrows.end_arrow,
            arrow_scale: arrows.arrow_scale,
            arrow_align: arrows.arrow_align,
            ..new
        }
    }
}

/// A profile the user saved.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct SavedProfile {
    name: String,
    /// The key of its [`Role`].
    role: String,
    look: LineLook,
    /// The names it had before: lines given it then keep that name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    was: Vec<String>,
}

/// The line profiles as the preferences keep them: how the built-in ones were changed, and the saved ones.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LineProfiles {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    changed: Vec<(String, LineLook)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    saved: Vec<SavedProfile>,
}

/// A line profile as the lists show it.
#[derive(Clone, Debug, PartialEq)]
pub struct LineProfile {
    /// A built-in one's is English.
    pub name: String,
    pub built_in: bool,
    pub role: Role,
    pub look: LineLook,
    /// It is built in and looks other than at first.
    pub changed: bool,
}

impl LineProfile {
    /// What a line that has the profile is noted with.
    fn mark(&self) -> (Role, Option<&str>) {
        (self.role, (!self.built_in).then_some(self.name.as_str()))
    }
}

/// The names of the built-in profile of `role`: the one the commands give, and the German one, which
/// no saved profile may have either.
fn names(role: Role) -> [&'static str; 2] {
    match role {
        Role::Main => ["Main Line", "Hauptlinie"],
        Role::Construction => ["Construction Line", "Hilfslinie"],
        Role::Cut => ["Cutting Line", "Schnittlinie"],
    }
}

fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

fn built_in(name: &str) -> Option<Role> {
    let name = name.trim();
    Role::ALL.into_iter().find(|r| same(r.key(), name) || names(*r).iter().any(|n| same(n, name)))
}

impl LineProfiles {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// The profiles as they were stored. What cannot be read of them is left out, and the built-in ones
    /// are always there.
    pub fn stored<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let stored = Value::deserialize(d)?;
        let all = |key: &str| stored.get(key).and_then(Value::as_array).cloned().unwrap_or_default();
        let mut out = Self::default();
        for (role, look) in all("changed").into_iter().filter_map(|v| serde_json::from_value::<(String, LineLook)>(v).ok()) {
            if let (Some(role), Ok(look)) = (Role::named(&role), look.checked()) {
                out.set_look(role, look);
            }
        }
        for mut p in all("saved").into_iter().filter_map(|v| serde_json::from_value::<SavedProfile>(v).ok()) {
            if let (Some(_), Ok(look), Ok(name)) = (Role::named(&p.role), p.look.checked(), out.free_name(&p.name, None)) {
                p.was.truncate(FORMER);
                out.saved.push(SavedProfile { name, look, ..p });
            }
        }
        Ok(out)
    }

    fn set_look(&mut self, role: Role, look: LineLook) {
        self.changed.retain(|(r, _)| r != role.key());
        if look != LineLook::first(role) {
            self.changed.push((role.key().into(), look));
        }
    }

    fn all(&self) -> Vec<LineProfile> {
        let built_in = Role::ALL.into_iter().map(|role| {
            let changed = self.changed.iter().find(|(r, _)| r == role.key()).map(|(_, look)| look.clone());
            let [name, _] = names(role);
            LineProfile {
                name: name.into(),
                built_in: true,
                role,
                changed: changed.is_some(),
                look: changed.unwrap_or_else(|| LineLook::first(role)),
            }
        });
        let saved = self.saved.iter().filter_map(|p| {
            Some(LineProfile { name: p.name.clone(), built_in: false, role: Role::named(&p.role)?, look: p.look.clone(), changed: false })
        });
        built_in.chain(saved).collect()
    }

    /// The number of the saved profile called `name`.
    fn at(&self, name: &str) -> Option<usize> {
        self.saved.iter().position(|p| same(&p.name, name.trim()))
    }

    /// `name` as a saved profile can have it, trimmed; `own` is the number of the one that is renamed.
    fn free_name(&self, name: &str, own: Option<usize>) -> std::result::Result<String, String> {
        let name = name.split(|c: char| c.is_whitespace() || c.is_control()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
        if name.is_empty() {
            return Err("Give the line profile a name".into());
        }
        if name.chars().count() > LONGEST {
            return Err(format!("The name is too long: at most {LONGEST} letters"));
        }
        if built_in(&name).is_some() || self.at(&name).is_some_and(|i| Some(i) != own) {
            return Err(format!("There is already a line profile called {name}"));
        }
        if own.is_none() && self.saved.len() >= MOST {
            return Err(format!("There are {MOST} line profiles already. Delete one first"));
        }
        Ok(name)
    }

    /// Lines that were given another profile when it was called `name` are not this one's any more.
    fn forget(&mut self, name: &str) {
        self.saved.iter_mut().for_each(|p| p.was.retain(|w| !same(w, name)));
    }
}

/// The lines among `roots` and in their groups. Marks, labels, the edges of seam allowances, guides
/// and the pieces that a draft was given are none.
fn lines<'a>(d: &'a Document, roots: &[NodeId]) -> Vec<&'a Node> {
    fn walk<'a>(n: &'a Node, seen: &mut BTreeSet<NodeId>, out: &mut Vec<&'a Node>) {
        if bridge::is_mark(n) || bridge::is_cutting_line(n) || bridge::data(n, bridge::WHOLE).is_some() || !seen.insert(n.id) {
            return;
        }
        match &n.kind {
            NodeKind::Path { guide: false, clipping: false, .. } => out.push(n),
            NodeKind::Group { .. } | NodeKind::Layer { .. } => n.children().into_iter().flatten().for_each(|c| walk(c, seen, out)),
            _ => {}
        }
    }
    let (mut seen, mut out) = (BTreeSet::new(), vec![]);
    roots.iter().filter_map(|id| d.node(*id)).for_each(|n| walk(n, &mut seen, &mut out));
    out
}

/// The lines among `roots` that can be edited, and how many cannot.
fn editable<'a>(d: &'a Document, roots: &[NodeId]) -> std::result::Result<(Vec<&'a Node>, usize), String> {
    if roots.is_empty() {
        return Err(NO_LINE.into());
    }
    let all = lines(d, roots);
    if all.is_empty() {
        return Err(NO_LINES_AMONG.into());
    }
    let (count, can) = (all.len(), d.editable());
    let free: Vec<&Node> = all.into_iter().filter(|n| can(n.id)).collect();
    if free.is_empty() { Err(LOCKED.into()) } else { Ok((free.clone(), count - free.len())) }
}

impl Session {
    /// The line profiles: the built-in ones, then the saved ones.
    pub fn line_profiles(&self) -> Vec<LineProfile> {
        self.prefs.line_profiles.all()
    }

    /// The line profile called `name`, in any case; a built-in one by its German name or its role's key, too.
    pub fn line_profile(&self, name: &str) -> Option<LineProfile> {
        let role = built_in(name);
        self.line_profiles().into_iter().find(|p| if p.built_in { role == Some(p.role) } else { same(&p.name, name.trim()) })
    }

    /// Can the selection be given a line profile? If not, why.
    pub fn takes_line_profile(&self) -> std::result::Result<(), String> {
        let st = self.active().ok_or("no document open")?;
        editable(&st.doc, &st.selection.objects).map(|_| ())
    }

    /// What the lines among `roots`, or the selected ones, look like and are for, as a new line profile has it;
    /// or why they give none.
    pub fn line_look(&self, roots: Option<&[NodeId]>) -> std::result::Result<(LineLook, Role), String> {
        let st = self.active().ok_or("no document open")?;
        look_of(&st.doc, roots.unwrap_or(&st.selection.objects))
    }

    /// The name of the line profile that all the selected lines have.
    pub fn line_profile_now(&self) -> Option<String> {
        self.line_profile_of(&self.active()?.selection.objects)
    }

    /// The name of the line profile that all lines among `roots` have.
    pub fn line_profile_of(&self, roots: &[NodeId]) -> Option<String> {
        let st = self.active()?;
        let (lines, _) = editable(&st.doc, roots).ok()?;
        let mut had = lines.into_iter().map(profile::profile_of);
        let (role, name) = had.next()??;
        if had.any(|p| p != Some((role, name))) {
            return None;
        }
        let Some(name) = name else { return names(role).first().map(|n| (*n).to_owned()) };
        let saved = &self.prefs.line_profiles.saved;
        let now = saved.iter().find(|p| same(&p.name, name)).or_else(|| saved.iter().find(|p| p.was.iter().any(|w| same(w, name))));
        now.filter(|p| p.role == role.key()).map(|p| p.name.clone())
    }
}

/// The look and the role that all lines among `roots` have. A locked line is as good to look at.
fn look_of(d: &Document, roots: &[NodeId]) -> std::result::Result<(LineLook, Role), String> {
    if roots.is_empty() {
        return Err(NO_LINE.into());
    }
    let lines = lines(d, roots);
    let first = lines.first().ok_or(NO_LINES_AMONG)?;
    let (look, role) = (LineLook::of(first), profile::role_of(first));
    if lines.iter().any(|n| LineLook::of(n) != look || profile::role_of(n) != role) {
        return Err(UNEQUAL.into());
    }
    Ok((look.ok_or(NO_STROKE)?, role))
}

/// The profile that `p`'s `name` tells.
fn profile_param(s: &Session, p: &Value, c: &str) -> Result<LineProfile> {
    let name = text_param(p, "name", c)?.ok_or_else(|| bad(c, "`name` must be a line profile (see schnitt.profiles)"))?;
    s.line_profile(name).ok_or_else(|| bad(c, format!("There is no line profile called {}", name.trim())))
}

fn list(s: &mut Session, _: &Value) -> Result<Value> {
    let id = |look: &LineLook| {
        let cap = CAPS.iter().find(|c| c.0 == look.cap).map(|c| c.1);
        (cap, JOINS.iter().find(|j| j.0 == look.join).map(|j| j.1))
    };
    let one = |p: LineProfile| {
        let (cap, join) = id(&p.look);
        json!({
            "name": p.name, "builtIn": p.built_in, "role": p.role.key(), "changed": p.changed, "color": p.look.color.to_hex(),
            "width": p.look.width, "dash": p.look.dash.map(|d| d.pattern).unwrap_or_default(), "cap": cap, "join": join, "miterLimit": p.look.miter_limit,
        })
    };
    let all: Vec<Value> = s.line_profiles().into_iter().map(one).collect();
    Ok(json!({ "profiles": all, "current": s.line_profile_now() }))
}

fn apply(s: &mut Session, p: &Value) -> Result<Value> {
    let chosen = profile_param(s, p, APPLY)?;
    let given = given_objects(s, p, APPLY)?;
    let st = s.doc()?;
    let d = &st.doc;
    let (lines, locked) = editable(d, given.as_deref().unwrap_or(&st.selection.objects)).map_err(|e| bad(APPLY, e))?;
    let ids: Vec<NodeId> = lines.iter().map(|n| n.id).collect();
    let as_chosen = |n: &Node| {
        let stroke = n.appearance.stroke();
        profile::profile_of(n) == Some(chosen.mark()) && stroke == Some(&chosen.look.stroke(stroke))
    };
    let done = lines.iter().all(|n| as_chosen(n));
    let no_piece = chosen.role != Role::Main && ids.iter().any(|id| bridge::outline_of(d, *id) == Some(*id));
    if !done {
        s.edit("Line Profile", |d, _| {
            for id in &ids {
                let n = d.node_mut(*id).ok_or(EngineError::NoNode(*id))?;
                let stroke = chosen.look.stroke(n.appearance.stroke());
                if n.appearance.stroke().is_none() {
                    n.appearance.set_stroke(Paint::None);
                }
                if let Some(old) = n.appearance.stroke_mut() {
                    *old = stroke;
                }
                profile::note(n, Some(chosen.mark()));
            }
            Ok(())
        })?;
    }
    let mut out = json!({ "name": chosen.name, "ids": ids.iter().map(|i| i.0).collect::<Vec<_>>() });
    if no_piece {
        out["warning"] = json!(NO_PIECE);
    } else if locked > 0 {
        out["warning"] = json!(SOME_LOCKED);
    }
    Ok(out)
}

fn save(s: &mut Session, p: &Value) -> Result<Value> {
    let name = text_param(p, "name", SAVE)?.unwrap_or_default();
    let name = s.prefs.line_profiles.free_name(name, None).map_err(|e| bad(SAVE, e))?;
    let st = s.doc()?;
    let roots = given_objects(s, p, SAVE)?.unwrap_or_else(|| st.selection.objects.clone());
    let (look, role) = look_of(&st.doc, &roots).map_err(|e| bad(SAVE, e))?;
    let kept = &mut s.prefs.line_profiles;
    kept.forget(&name);
    kept.saved.push(SavedProfile { name: name.clone(), role: role.key().into(), look, was: vec![] });
    Ok(json!({ "name": name, "role": role.key() }))
}

/// The entry of `table` that `p`'s `key` names.
fn named<T: Copy>(table: &[(T, &str)], p: &Value, key: &str) -> Result<Option<T>> {
    let Some(id) = text_param(p, key, CHANGE)? else { return Ok(None) };
    let found = table.iter().find(|(_, name)| *name == id).map(|(v, _)| *v);
    let all = || table.iter().map(|(_, name)| *name).collect::<Vec<_>>().join(", ");
    found.map(Some).ok_or_else(|| bad(CHANGE, format!("`{key}` must be one of {}", all())))
}

fn change(s: &mut Session, p: &Value) -> Result<Value> {
    let old = profile_param(s, p, CHANGE)?;
    let mut look = old.look.clone();
    if switch_or(p, "reset", false, CHANGE)? {
        if !old.built_in {
            return Err(bad(CHANGE, "Only a built-in line profile has a first look to go back to"));
        }
        look = LineLook::first(old.role);
    }
    look.color = color_param(p, "color", CHANGE)?.unwrap_or(look.color);
    look.width = number_or(p, "width", look.width, CHANGE)?;
    look.miter_limit = number_or(p, "miterLimit", look.miter_limit, CHANGE)?;
    look.cap = named(&CAPS, p, "cap")?.unwrap_or(look.cap);
    look.join = named(&JOINS, p, "join")?.unwrap_or(look.join);
    if let Some(v) = given(p, "dash") {
        let all: Option<Vec<f64>> = v.as_array().and_then(|a| a.iter().map(Value::as_f64).collect());
        let pattern = all.ok_or_else(|| bad(CHANGE, "`dash` must be lengths in pt, such as [6, 4]"))?;
        look.dash = (!pattern.is_empty()).then(|| Dash { pattern, ..look.dash.take().unwrap_or_default() });
    }
    let look = look.checked().map_err(|e| bad(CHANGE, e))?;
    let new_name = text_param(p, "newName", CHANGE)?;
    let kept = &mut s.prefs.line_profiles;
    if old.built_in {
        if new_name.is_some() {
            return Err(bad(CHANGE, "A built-in line profile keeps its name"));
        }
        kept.set_look(old.role, look);
        return Ok(json!({ "name": old.name }));
    }
    let i = kept.at(&old.name).ok_or_else(|| bad(CHANGE, format!("There is no line profile called {}", old.name)))?;
    let name = new_name.map_or(Ok(old.name.clone()), |n| kept.free_name(n, Some(i))).map_err(|e| bad(CHANGE, e))?;
    if !same(&name, &old.name) {
        kept.forget(&name);
    }
    if let Some(saved) = kept.saved.get_mut(i) {
        if !same(&name, &old.name) {
            saved.was.insert(0, old.name);
            saved.was.truncate(FORMER);
        }
        saved.name.clone_from(&name);
        saved.look = look;
    }
    Ok(json!({ "name": name }))
}

fn delete(s: &mut Session, p: &Value) -> Result<Value> {
    let gone = profile_param(s, p, DELETE)?;
    let kept = &mut s.prefs.line_profiles;
    let i = kept.at(&gone.name).filter(|_| !gone.built_in);
    let i = i.ok_or_else(|| bad(DELETE, "A built-in line profile stays. Its look can be reset"))?;
    Ok(json!({ "deleted": kept.saved.remove(i).name }))
}
