//! The Label tool: writes on a piece what it is and how it is cut. A click into a piece puts a label
//! there, a click on a piece that has one takes it up; the panel's values then change it. The label
//! can be dragged. What it said last is kept for the next piece, but for the name when the piece
//! has one of its own.
//!
//! The label is plain text. [`Label`] is what it was made of; a text changed by hand is read back,
//! and lines that are not understood stay as the note.

use std::cell::RefCell;

use craft_geom::{Point, Rect, Vec2};
use schnitt_kern::measure::area;
use serde_json::{Value, json};
use vectorcraft_doc::{Node, NodeId, NodeKind};

use super::bridge::{self, Found, PT_PER_CM, to_cm};
use super::pick::pieces_at;
use crate::{Action, Cursor, Mods, Overlay, PointerEvent, PointerKind, Tool, ToolContext, ToolKey};

pub const ID: &str = "schnittLabel";
pub const COMMAND: &str = "schnitt.label";
pub const NO_PIECE: &str = "Click inside a piece";
pub const NO_TEXT: &str = "Type a name for the piece";

const COLOR: [u8; 3] = [0, 120, 215];
/// A press on the label that moves farther drags it (screen pixels).
const DRAG: f64 = 5.0;
/// The most characters of a value.
const MOST: usize = 200;
/// The height of the letters (cm): the least, the usual and the greatest.
pub const HEIGHTS: (f64, f64, f64) = (0.1, 0.8, 20.0);
/// How high a capital letter is in type of size 1.
const CAPITAL: f64 = 0.7;

/// How the piece is laid on the cloth, as the option `cut` names it, and what the label says of it.
const CUTS: [(&str, &str); 3] = [("plain", ""), ("fold", " im Stoffbruch"), ("mirrored", " gegengleich")];

/// What a label says.
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub name: String,
    /// How often the piece is cut; 0 says nothing about it.
    pub count: u32,
    /// Its number in [`CUTS`].
    cut: usize,
    pub material: String,
    pub size: String,
    pub model: String,
    /// More lines.
    pub note: String,
    /// The height of its capital letters (cm).
    pub height: f64,
}

impl Default for Label {
    fn default() -> Self {
        let none = String::new;
        Self { name: none(), count: 1, cut: 0, material: none(), size: none(), model: none(), note: none(), height: HEIGHTS.1 }
    }
}

/// The keys of the texts, in the order the label shows them (how it is cut stands after the name).
const TEXTS: [&str; 5] = ["name", "material", "garmentSize", "model", "note"];

/// `value` with `word` before it, unless it begins so already.
fn after(word: &str, value: &str) -> String {
    if value.is_empty() || value.to_lowercase().starts_with(&word.trim_end_matches(':').to_lowercase()) {
        value.to_owned()
    } else {
        format!("{word} {value}")
    }
}

/// `2x`, `2x gegengleich` and the like.
fn cut_in(line: &str) -> Option<(u32, usize)> {
    let digits = line.len() - line.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let (count, rest) = line.split_at_checked(digits)?;
    let rest = rest.trim_start().strip_prefix(['x', 'X', '×'])?;
    let cut = CUTS.iter().position(|(_, says)| says.trim() == rest.trim())?;
    Some((count.parse().ok().filter(|n| *n > 0)?, cut))
}

impl Label {
    fn text_mut(&mut self, key: &str) -> Option<&mut String> {
        Some(match key {
            "name" => &mut self.name,
            "material" => &mut self.material,
            "garmentSize" => &mut self.size,
            "model" => &mut self.model,
            "note" => &mut self.note,
            _ => return None,
        })
    }

    fn cut_line(&self) -> String {
        if self.count == 0 { String::new() } else { format!("{}x{}", self.count, CUTS.get(self.cut).map_or("", |c| c.1)) }
    }

    /// What it says about name, cut, material, size and model, each a line, empty without a value.
    fn lines(&self) -> [String; 5] {
        let (size, model) = (after("Größe", self.size.trim()), after("Modell:", self.model.trim()));
        [self.name.trim().to_owned(), self.cut_line(), self.material.trim().to_owned(), size, model]
    }

    /// The text on the piece.
    pub fn text(&self) -> String {
        let lines = self.lines();
        let all = lines.iter().map(String::as_str).chain(self.note.lines().map(str::trim));
        all.filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
    }

    /// The size of its type (pt).
    pub fn type_size(&self) -> f64 {
        self.height * PT_PER_CM / CAPITAL
    }

    /// Its values, as the tool's options and the command's parameters name them.
    pub fn values(&self) -> Value {
        let cut = CUTS.get(self.cut).map_or("plain", |c| c.0);
        json!({
            "name": self.name, "count": self.count, "cut": cut, "material": self.material,
            "garmentSize": self.size, "model": self.model, "note": self.note, "height": self.height,
        })
    }

    pub fn check(key: &str, value: &Value) -> Result<(), String> {
        match key {
            "count" => crate::option_check::whole(key, value, 0, 99),
            "height" => crate::option_check::number(key, value, HEIGHTS.0, HEIGHTS.2),
            "cut" => crate::option_check::one_of(key, value, &CUTS.map(|c| c.0)),
            key if TEXTS.contains(&key) => {
                let fits = value.as_str().is_some_and(|t| t.chars().count() <= MOST);
                if fits { Ok(()) } else { Err(format!("`{key}` must be a text of at most {MOST} characters")) }
            }
            _ => Err(crate::option_check::unknown(key)),
        }
    }

    /// Set the value `key`, a number beyond its range to the end of it; false for a key that is none of it.
    pub fn set(&mut self, key: &str, value: &Value) -> bool {
        if let Some(text) = self.text_mut(key) {
            value.as_str().unwrap_or_default().clone_into(text);
            return true;
        }
        match key {
            "count" => self.count = value.as_f64().map_or(self.count, |v| v.clamp(0.0, 99.0) as u32),
            "height" => self.height = value.as_f64().map_or(self.height, |v| v.clamp(HEIGHTS.0, HEIGHTS.2)),
            "cut" => self.cut = CUTS.iter().position(|c| Some(c.0) == value.as_str()).unwrap_or(self.cut),
            _ => return false,
        }
        true
    }

    /// Is `key` one of a label's values?
    pub fn has(key: &str) -> bool {
        TEXTS.contains(&key) || ["count", "cut", "height"].contains(&key)
    }

    /// Note on the text object what it was made of.
    pub fn note_on(&self, n: &mut Node) {
        bridge::set_data(n, bridge::WRITTEN, Some(self.values().to_string()));
    }

    /// What the text `n` on a piece says now.
    pub fn of(n: &Node) -> Self {
        let mut out = Self::default();
        let known = bridge::data(n, bridge::WRITTEN).and_then(|t| serde_json::from_str::<Value>(t).ok());
        for (key, v) in known.iter().filter_map(Value::as_object).flatten() {
            if Self::check(key, v).is_ok() {
                out.set(key, v);
            }
        }
        let NodeKind::Text(t) = &n.kind else { return out };
        let points = t.style_scale().map_or(1.0, |s| s.points);
        out.height = (t.first_style().size * points * CAPITAL / PT_PER_CM * 100.0).round() / 100.0;
        // The text itself counts: it may have been changed by hand.
        let text = t.plain_text();
        let mut lines: Vec<&str> = text.split(['\n', '\r', '\u{3}', '\u{2028}']).map(str::trim).filter(|l| !l.is_empty()).collect();
        let mut had = out.lines();
        let named = known.is_none() || !had[0].is_empty();
        out.name = if named && !lines.is_empty() { lines.remove(0).to_owned() } else { String::new() };
        if let Some(i) = lines.iter().position(|l| cut_in(l).is_some()) {
            (out.count, out.cut) = cut_in(lines.remove(i)).unwrap_or_default();
        } else {
            (out.count, out.cut) = (0, 0);
        }
        for (key, was) in ["material", "garmentSize", "model"].into_iter().zip(had.iter_mut().skip(2)) {
            match lines.iter().position(|l| !was.is_empty() && *l == was.as_str()) {
                Some(i) => {
                    lines.remove(i);
                }
                None => {
                    out.set(key, &json!(""));
                }
            }
        }
        out.note = lines.join("\n");
        out
    }
}

/// The piece whose label the panel shows, as it is in the document of `revision`.
#[derive(Default)]
struct State {
    revision: (u64, u64),
    taken: Option<Taken>,
}

struct Taken {
    outline: NodeId,
    now: Label,
    /// The text object; none yet for a piece without a name to write.
    label: Option<NodeId>,
    /// Where the label goes that is not there yet.
    at: Point,
}

/// A press that may drag a label.
struct Press {
    from: Point,
    label: Option<(NodeId, Rect)>,
    by: Vec2,
}

#[derive(Default)]
pub struct LabelTool {
    state: RefCell<State>,
    /// What the next piece gets.
    next: Label,
    /// The name of `next` was typed for the next piece, whatever that is called.
    typed: bool,
    /// Something is changed that is not written yet, and the field is still being typed in.
    dirty: bool,
    typing: bool,
    remove: bool,
    renamed: bool,
    press: Option<Press>,
    hover: Option<(Point, NodeId)>,
}

/// The smallest piece around `p`.
fn piece_at(cx: &ToolContext, p: Point) -> Option<Found> {
    let inside = |f: &Found| schnitt_kern::meet::inside(&f.piece.outline.to_path(), to_cm(p));
    pieces_at(cx, p).filter(inside).min_by(|a, b| area(&a.piece.outline).total_cmp(&area(&b.piece.outline)))
}

fn bounds_of(cx: &ToolContext, id: NodeId) -> Option<Rect> {
    cx.doc.node(id)?.geometric_bounds()
}

impl LabelTool {
    fn refresh(&self, cx: &ToolContext) {
        let mut state = self.state.borrow_mut();
        if state.revision == cx.revision {
            return;
        }
        state.revision = cx.revision;
        let Some(taken) = &mut state.taken else { return };
        let found = bridge::piece_of(cx.doc, taken.outline).filter(|f| f.outline == taken.outline);
        let label = found.and_then(|f| bridge::label_of(cx.doc, &f));
        // A label that is gone lets its piece go, too; one that never was still waits for its name.
        if label.is_none() && (taken.label.is_some() || cx.doc.node(taken.outline).is_none()) {
            state.taken = None;
            return;
        }
        taken.label = label;
        if let Some(n) = label.and_then(|id| cx.doc.node(id)).filter(|_| !self.dirty) {
            taken.now = Label::of(n);
        }
    }

    /// The name that a piece without a label gets.
    fn name_for(&self, cx: &ToolContext, outline: NodeId) -> String {
        let own = bridge::name_of(cx.doc, outline).filter(|_| !self.typed);
        own.unwrap_or(&self.next.name).to_owned()
    }

    fn click(&mut self, cx: &ToolContext, p: Point) -> Vec<Action> {
        let Some(f) = piece_at(cx, p) else {
            self.state.get_mut().taken = None;
            return vec![Action::Status(NO_PIECE.into())];
        };
        let label = bridge::label_of(cx.doc, &f);
        if let Some(n) = label.and_then(|id| cx.doc.node(id)) {
            self.state.get_mut().taken = Some(Taken { outline: f.outline, now: Label::of(n), label, at: p });
            return vec![Action::Status(String::new())];
        }
        let now = Label { name: self.name_for(cx, f.outline), note: String::new(), ..self.next.clone() };
        let named = !now.name.trim().is_empty();
        self.state.get_mut().taken = Some(Taken { outline: f.outline, now, label: None, at: p });
        if !named {
            return vec![Action::Status(NO_TEXT.into())];
        }
        self.dirty = true;
        self.write()
    }

    /// Write what was changed on the piece that is taken.
    fn write(&mut self) -> Vec<Action> {
        if !std::mem::take(&mut self.dirty) {
            return vec![];
        }
        let state = self.state.get_mut();
        let Some(taken) = &state.taken else { return vec![] };
        if taken.label.is_none() && taken.now.name.trim().is_empty() || taken.now.text().is_empty() {
            // What the label says still counts.
            state.revision = Default::default();
            return vec![Action::Status(NO_TEXT.into())];
        }
        let mut p = taken.now.values();
        p["id"] = json!(taken.outline.0);
        if taken.label.is_none() {
            p["at"] = json!([taken.at.x, taken.at.y]);
        }
        self.next = Label { note: String::new(), ..taken.now.clone() };
        self.typed = false;
        vec![Action::Exec(COMMAND.into(), p)]
    }

    fn remove(&mut self) -> Vec<Action> {
        self.dirty = false;
        let taken = self.state.get_mut().taken.take().filter(|t| t.label.is_some());
        taken.map(|t| Action::Exec(COMMAND.into(), json!({ "id": t.outline.0, "remove": true }))).into_iter().collect()
    }

    /// The label under the pointer, with its bounds, and the outline of its piece.
    fn label_at(cx: &ToolContext, p: Point) -> Option<(NodeId, Rect)> {
        bridge::outlines(cx.doc, cx.isolation).into_iter().filter_map(|id| bridge::piece_of(cx.doc, id)).find_map(|f| {
            let bounds = bounds_of(cx, bridge::label_of(cx.doc, &f)?)?;
            bounds.contains(p).then_some((f.outline, bounds))
        })
    }

    fn released(&mut self, cx: &ToolContext, p: Point) -> Vec<Action> {
        let Some(press) = self.press.take() else { return vec![] };
        match press.label {
            Some((outline, bounds)) if press.by != Vec2::ZERO => {
                let to = bounds.center() + press.by;
                vec![Action::Exec(COMMAND.into(), json!({ "id": outline.0, "at": [to.x, to.y] }))]
            }
            // A label may reach out of its piece.
            Some((outline, _)) if piece_at(cx, p).is_none() => {
                let found = bridge::piece_of(cx.doc, outline);
                let label = found.and_then(|f| bridge::label_of(cx.doc, &f));
                let now = label.and_then(|id| cx.doc.node(id)).map(Label::of).unwrap_or_default();
                self.state.get_mut().taken = Some(Taken { outline, now, label, at: p });
                vec![]
            }
            _ => self.click(cx, p),
        }
    }

    fn has_label(&self) -> bool {
        self.state.borrow().taken.as_ref().is_some_and(|t| t.label.is_some())
    }
}

impl Tool for LabelTool {
    fn id(&self) -> &'static str {
        ID
    }

    fn pointer(&mut self, cx: &ToolContext, ev: &PointerEvent) -> Vec<Action> {
        if !ev.pos.is_finite() {
            return vec![];
        }
        self.refresh(cx);
        match ev.kind {
            PointerKind::Move => {
                self.hover = piece_at(cx, ev.pos).map(|f| (ev.pos, f.outline));
                vec![]
            }
            PointerKind::Down => {
                self.hover = None;
                self.press = Some(Press { from: ev.pos, label: Self::label_at(cx, ev.pos), by: Vec2::ZERO });
                // What was typed belongs to the piece taken before.
                self.write()
            }
            PointerKind::Drag => {
                if let Some(press) = &mut self.press
                    && (press.by != Vec2::ZERO || press.from.distance(ev.pos) > cx.tol(DRAG))
                {
                    press.by = ev.pos - press.from;
                }
                vec![]
            }
            PointerKind::Up => self.released(cx, ev.pos),
            _ => vec![],
        }
    }

    fn key(&mut self, cx: &ToolContext, key: ToolKey, _mods: Mods) -> Vec<Action> {
        self.refresh(cx);
        match key {
            ToolKey::Enter => self.write(),
            ToolKey::Escape => {
                self.dirty = false;
                if self.press.take().is_none() {
                    self.state.get_mut().taken = None;
                }
                vec![]
            }
            ToolKey::Delete | ToolKey::Backspace => self.remove(),
            _ => vec![],
        }
    }

    fn claims_key(&self, _cx: &ToolContext, key: ToolKey) -> bool {
        match key {
            ToolKey::Escape => self.press.is_some() || self.state.borrow().taken.is_some(),
            ToolKey::Enter => self.dirty,
            ToolKey::Delete | ToolKey::Backspace => self.has_label(),
            _ => false,
        }
    }

    fn ends_on_escape(&self, _cx: &ToolContext) -> bool {
        self.press.is_some() || self.state.borrow().taken.is_some()
    }

    fn overlays(&self, cx: &ToolContext) -> Vec<Overlay> {
        use craft_geom::kurbo::Shape as _;
        self.refresh(cx);
        let state = self.state.borrow();
        let mut out = vec![];
        let outline = |id: NodeId, width: f32| {
            let path = cx.doc.node(id).and_then(|n| n.path_data())?.to_bezpath();
            Some(Overlay::Path { path, color: COLOR, width, dashed: false })
        };
        let frame = |r: Rect| Overlay::Path { path: r.inflate(cx.tol(4.0), cx.tol(4.0)).to_path(0.1), color: COLOR, width: 1.0, dashed: true };
        if let Some(Press { label: Some((_, bounds)), by, .. }) = &self.press {
            out.push(frame(*bounds + *by));
        }
        if let Some(taken) = &state.taken {
            out.extend(outline(taken.outline, 1.5));
            if self.press.is_none() {
                out.extend(taken.label.and_then(|id| bounds_of(cx, id)).map(frame));
            }
        }
        if let Some((p, id)) = self.hover {
            out.extend(outline(id, 2.0));
            let bare = bridge::piece_of(cx.doc, id).is_some_and(|f| bridge::label_of(cx.doc, &f).is_none());
            let name = self.name_for(cx, id);
            if bare && !name.is_empty() {
                out.push(Overlay::Label { p, text: name, color: COLOR });
            }
        }
        out
    }

    fn cursor(&self, cx: &ToolContext, p: Point, _mods: Mods) -> Cursor {
        if Self::label_at(cx, p).is_some() { Cursor::Move } else { Cursor::Crosshair }
    }

    /// The values of the label taken, or of the next one: `name`, `count` (0: not said), `cut`
    /// (`plain`, `fold`, `mirrored`), `material`, `garmentSize`, `model`, `note` and `height` (cm);
    /// `piece`: a piece is taken, `label`: it has a label. `lastName`: the name kept for a piece
    /// that has none.
    fn options(&self) -> Value {
        let state = self.state.borrow();
        let mut out = state.taken.as_ref().map_or(&self.next, |t| &t.now).values();
        out["piece"] = json!(state.taken.is_some());
        out["label"] = json!(state.taken.as_ref().is_some_and(|t| t.label.is_some()));
        out["lastName"] = json!(self.next.name);
        out
    }

    fn check_option(&self, key: &str, value: &Value) -> Result<(), String> {
        match key {
            "lastName" => Label::check("name", value),
            "typing" => crate::option_check::boolean(key, value),
            "do" => crate::option_check::one_of(key, value, &["remove"]),
            _ => Label::check(key, value),
        }
    }

    /// `typing`: the text is not finished, so it is not written on the piece yet.
    fn set_option(&mut self, key: &str, value: &Value) {
        match key {
            "lastName" => {
                self.next.set("name", value);
            }
            "typing" => self.typing = value == true,
            "do" => self.remove = value == "remove",
            _ => {
                let taken = self.state.get_mut().taken.as_mut();
                self.dirty |= taken.is_some();
                self.renamed |= key == "name" && taken.is_none();
                taken.map_or(&mut self.next, |t| &mut t.now).set(key, value);
            }
        }
    }

    fn options_set(&mut self, _cx: &ToolContext) -> Vec<Action> {
        self.typed |= std::mem::take(&mut self.renamed);
        if std::mem::take(&mut self.remove) {
            return self.remove();
        }
        if std::mem::take(&mut self.typing) { vec![] } else { self.write() }
    }

    fn deactivate(&mut self, _cx: &ToolContext) -> Vec<Action> {
        let out = self.write();
        (self.press, self.hover) = (None, None);
        self.state.get_mut().taken = None;
        out
    }
}
