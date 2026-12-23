//! The Seam Allowance tool: gives every seam of a piece its own width. A click in a piece takes the
//! piece, a click on a seam takes that seam (with Shift, more of them); the panel's widths then go
//! to the seams taken, or to all of them, and so does a width typed on the canvas and confirmed with
//! Enter. Each seam shows its width.

use std::cell::RefCell;

use craft_geom::Point;
use schnitt_kern::allowance::keep::{self, Given};
use schnitt_kern::measure::seams;
use serde_json::{Value, json};
use vectorcraft_doc::NodeId;

use super::bridge::{self, Found, to_cm};
use super::pick::{middle_of, path_of, pieces_at, seam_at};
use crate::value_box::ValueCell;
use crate::{Action, Cursor, Mods, Overlay, PointerEvent, PointerKind, Tool, ToolContext, ToolKey};

pub const ID: &str = "schnittAllowance";
pub const COMMAND: &str = "schnitt.allowance";

const PIECE: [u8; 3] = [0, 120, 215];
const TAKEN: [u8; 3] = [230, 90, 20];
/// The most characters a typed width has.
const MAX_CHARS: usize = 6;
/// The greatest width (cm).
const WIDEST: f64 = 100.0;
pub const NO_PIECE: &str = "Click a piece or one of its seams";

/// The piece taken, as it is in the document of `revision`.
#[derive(Default)]
struct State {
    revision: (u64, u64),
    outline: Option<NodeId>,
    /// The numbers of the seams taken.
    seams: Vec<usize>,
    given: Vec<Given>,
    /// The seams that are no legs of darts, which get no allowance unless they are chosen.
    usual: Vec<bool>,
    drawn: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Ask {
    /// The width, and whether it is a hem's.
    Width(f64, bool),
    Draw,
    Remove,
}

#[derive(Default)]
pub struct AllowanceTool {
    state: RefCell<State>,
    hover: Option<(NodeId, usize)>,
    asked: Vec<Ask>,
    /// The width typed on the canvas, not confirmed yet.
    typed: String,
}

/// What the seams of the piece are given now.
fn given(f: &Found) -> Vec<Given> {
    f.given.as_deref().map_or_else(|| keep::first(&f.piece.outline), |g| keep::carried(g, &f.piece.outline))
}

fn usual(f: &Found) -> Vec<bool> {
    keep::first(&f.piece.outline).iter().map(|g| g.width > 0.0).collect()
}

fn found(cx: &ToolContext, outline: NodeId) -> Option<Found> {
    bridge::piece_of(cx.doc, outline).filter(|f| f.outline == outline)
}

/// `v` centimetres, without zeros at the end.
fn cm(v: f64) -> String {
    let text = format!("{v:.2}");
    format!("{} cm", text.trim_end_matches('0').trim_end_matches('.'))
}

impl AllowanceTool {
    fn refresh(&self, cx: &ToolContext) {
        let mut state = self.state.borrow_mut();
        if state.revision == cx.revision {
            return;
        }
        state.revision = cx.revision;
        let Some(f) = state.outline.and_then(|id| found(cx, id)) else {
            *state = State { revision: cx.revision, ..State::default() };
            return;
        };
        let now = given(&f);
        // Another number of seams: the numbers mean others now.
        if now.len() != state.given.len() {
            state.seams.clear();
        }
        state.given = now;
        state.usual = usual(&f);
        state.drawn = f.cutting.is_some();
    }

    fn click(&mut self, cx: &ToolContext, p: Point, add: bool) -> Vec<Action> {
        self.typed.clear();
        let on_seam = seam_at(cx, p);
        let piece = on_seam.as_ref().map(|s| s.found.clone()).or_else(|| {
            let has = |f: &Found| {
                use craft_geom::kurbo::Shape;
                f.piece.outline.to_path().winding(to_cm(p)) != 0
            };
            pieces_at(cx, p).find(has)
        });
        let state = self.state.get_mut();
        let Some(f) = piece else {
            *state = State { revision: cx.revision, ..State::default() };
            return vec![Action::Status(NO_PIECE.into())];
        };
        let same = state.outline == Some(f.outline);
        let mut taken = if add && same { std::mem::take(&mut state.seams) } else { vec![] };
        if let Some(i) = on_seam.map(|s| s.index) {
            match taken.iter().position(|k| *k == i) {
                Some(k) => {
                    taken.remove(k);
                }
                None => taken.push(i),
            }
        }
        *state =
            State { revision: cx.revision, outline: Some(f.outline), seams: taken, given: given(&f), usual: usual(&f), drawn: f.cutting.is_some() };
        vec![Action::Status(String::new())]
    }

    /// Is there something Escape takes back?
    fn ends(&self) -> bool {
        !self.typed.is_empty() || !self.state.borrow().seams.is_empty()
    }

    /// The typed width, once it reads as one.
    fn typed_width(&self) -> Option<f64> {
        self.typed.replace(',', ".").parse().ok().filter(|w| (0.0..=WIDEST).contains(w))
    }

    /// Give the typed width to the seams taken; a hem stays one.
    fn confirm(&mut self) -> Vec<Action> {
        let Some(width) = self.typed_width() else { return vec![] };
        self.typed.clear();
        let state = self.state.get_mut();
        let hem = !state.seams.is_empty() && state.seams.iter().all(|i| state.given.get(*i).is_some_and(|g| g.hem));
        self.apply(Ask::Width(width, hem))
    }

    fn apply(&mut self, asked: Ask) -> Vec<Action> {
        let state = self.state.get_mut();
        let Some(id) = state.outline else { return vec![Action::Status(NO_PIECE.into())] };
        // What the panel shows until the document is at hand again.
        if let Ask::Width(width, hem) = asked {
            let all = state.seams.is_empty();
            let State { given, seams, usual, .. } = state;
            let gets = |i: usize, g: &Given| if all { g.width > 0.0 || width == 0.0 || usual.get(i) == Some(&true) } else { seams.contains(&i) };
            given.iter_mut().enumerate().filter(|(i, g)| gets(*i, g)).for_each(|(_, g)| (g.width, g.hem) = (width, hem));
        }
        state.drawn = asked != Ask::Remove;
        let p = match asked {
            Ask::Remove => json!({ "id": id.0, "remove": true }),
            Ask::Draw => json!({ "id": id.0 }),
            Ask::Width(width, hem) if state.seams.is_empty() => {
                let all = state.given.iter().enumerate().filter(|(_, g)| g.width == width && g.hem == hem);
                json!({ "id": id.0, "seams": all.map(|(i, _)| json!({ "seam": i, "width": width, "hem": hem })).collect::<Vec<_>>() })
            }
            Ask::Width(width, hem) => {
                json!({ "id": id.0, "seams": state.seams.iter().map(|i| json!({ "seam": i, "width": width, "hem": hem })).collect::<Vec<_>>() })
            }
        };
        vec![Action::Exec(COMMAND.into(), p)]
    }
}

impl Tool for AllowanceTool {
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
                self.hover = seam_at(cx, ev.pos).map(|s| (s.found.outline, s.index));
                vec![]
            }
            PointerKind::Down => self.click(cx, ev.pos, ev.mods.shift),
            _ => vec![],
        }
    }

    fn key(&mut self, cx: &ToolContext, key: ToolKey, _mods: Mods) -> Vec<Action> {
        match key {
            ToolKey::Enter => return self.confirm(),
            ToolKey::Backspace | ToolKey::Delete => {
                self.typed.pop();
            }
            ToolKey::Escape if !self.typed.is_empty() => self.typed.clear(),
            ToolKey::Escape => self.state.get_mut().seams.clear(),
            ToolKey::Digit(d) => return self.text_input(cx, &d.to_string()),
            _ => {}
        }
        vec![]
    }

    fn value_box_open(&self) -> bool {
        self.state.borrow().outline.is_some()
    }

    fn value_box_takes(&self, text: &str) -> bool {
        self.value_box_open() && text.chars().any(|c| c.is_ascii_digit() || (matches!(c, ',' | '.') && !self.typed.is_empty()))
    }

    fn text_input(&mut self, _cx: &ToolContext, text: &str) -> Vec<Action> {
        if self.value_box_open() {
            let room = MAX_CHARS.saturating_sub(self.typed.len());
            self.typed.extend(text.chars().filter(|c| c.is_ascii_digit() || matches!(c, ',' | '.')).take(room));
        }
        vec![]
    }

    fn claims_key(&self, _cx: &ToolContext, key: ToolKey) -> bool {
        match key {
            ToolKey::Escape => self.ends(),
            ToolKey::Enter | ToolKey::Backspace | ToolKey::Delete => !self.typed.is_empty(),
            _ => false,
        }
    }

    fn ends_on_escape(&self, _cx: &ToolContext) -> bool {
        self.ends()
    }

    fn overlays(&self, cx: &ToolContext) -> Vec<Overlay> {
        self.refresh(cx);
        let state = self.state.borrow();
        let mut out = vec![];
        if let Some((id, index)) = self.hover
            && let Some(f) = found(cx, id)
            && let Some(s) = seams(&f.piece.outline).get(index)
        {
            out.push(Overlay::Path { path: path_of(&f.piece.outline, s), color: PIECE, width: 2.0, dashed: false });
        }
        let Some(f) = state.outline.and_then(|id| found(cx, id)) else { return out };
        let line = &f.piece.outline;
        for (i, (s, g)) in seams(line).iter().zip(&state.given).enumerate() {
            let taken = state.seams.contains(&i);
            if taken || state.seams.is_empty() {
                let (color, width) = if taken { (TAKEN, 3.5) } else { (PIECE, 1.5) };
                out.push(Overlay::Path { path: path_of(line, s), color, width, dashed: false });
            }
            out.push(Overlay::Label { p: middle_of(line, s), text: cm(g.width), color: if taken { TAKEN } else { PIECE } });
        }
        if !self.typed.is_empty()
            && let Some(s) = seams(line).get(state.seams.last().copied().unwrap_or(0))
        {
            let invalid = self.typed_width().is_none();
            let cell = ValueCell { name: "Width (cm)", text: self.typed.replace(',', "."), typed: true, active: true, selected: false, invalid };
            let at = middle_of(line, s);
            out.push(Overlay::ValueBox { cells: vec![cell], from: at, to: at, room: None });
        }
        out
    }

    fn cursor(&self, _cx: &ToolContext, _p: Point, _mods: Mods) -> Cursor {
        if self.hover.is_some() { Cursor::Hand } else { Cursor::Arrow }
    }

    /// `width` (cm) and `hem` go to the seams taken; both are null when these differ.
    fn options(&self) -> Value {
        let state = self.state.borrow();
        let of: Vec<Given> = state.seams.iter().filter_map(|i| state.given.get(*i)).copied().collect();
        let of = if of.is_empty() { state.given.iter().filter(|g| g.width > 0.0).copied().collect() } else { of };
        let first = of.first();
        let width = first.map(|g| g.width).filter(|w| of.iter().all(|g| g.width == *w));
        let hem = first.map(|g| g.hem).filter(|h| of.iter().all(|g| g.hem == *h));
        json!({ "piece": state.outline.is_some(), "seams": state.seams.len(), "width": width, "hem": hem, "drawn": state.drawn })
    }

    fn check_option(&self, key: &str, value: &Value) -> Result<(), String> {
        match key {
            "width" | "hemWidth" => crate::option_check::number(key, value, 0.0, WIDEST),
            "do" if matches!(value.as_str(), Some("draw" | "remove")) => Ok(()),
            "do" => Err("`do` must be \"draw\" or \"remove\"".into()),
            _ => Err(crate::option_check::unknown(key)),
        }
    }

    /// `width` is that of a plain seam, `hemWidth` that of a hem, which is folded over.
    fn set_option(&mut self, key: &str, value: &Value) {
        let asked = match (key, value.as_f64(), value.as_str()) {
            ("width", Some(v), _) => Some(Ask::Width(v, false)),
            ("hemWidth", Some(v), _) => Some(Ask::Width(v, true)),
            ("do", _, Some("draw")) => Some(Ask::Draw),
            ("do", _, Some("remove")) => Some(Ask::Remove),
            _ => None,
        };
        self.asked.extend(asked);
    }

    fn options_set(&mut self, cx: &ToolContext) -> Vec<Action> {
        self.refresh(cx);
        std::mem::take(&mut self.asked).into_iter().flat_map(|a| self.apply(a)).collect()
    }

    fn deactivate(&mut self, _cx: &ToolContext) -> Vec<Action> {
        *self = Self::default();
        vec![]
    }
}
