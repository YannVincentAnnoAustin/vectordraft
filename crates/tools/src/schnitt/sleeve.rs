//! The Sleeve tool: a click on the front armhole and one on the back armhole measure both, and the
//! panel shows what the sleeve for them would be like while its measures change. Enter draws it.

use std::cell::RefCell;

use craft_geom::Point;
use schnitt_kern::measure::{Seam, length, seams};
use schnitt_kern::over::Over;
use schnitt_kern::sleeve::{Check, Measures, NARROW_ARM, SleeveError, armhole, sleeve};
use serde_json::{Value, json};
use vectorcraft_doc::NodeId;

use super::bridge::{self, Found};
use super::pick::{middle_of, path_of, seam_at};
use crate::{Action, Cursor, Mods, Overlay, PointerEvent, PointerKind, Tool, ToolContext, ToolKey};

pub const ID: &str = "schnittSleeve";
pub const COMMAND: &str = "schnitt.sleeve";
pub const NO_SEAM: &str = "Click the armhole of a piece";

const FRONT: [u8; 3] = [0, 120, 215];
const BACK: [u8; 3] = [230, 90, 20];
/// Two points nearer than this are the same corner (cm).
const SAME: f64 = 1e-3;

/// An armhole that was clicked, found again by the ends of the seam clicked when the document changes.
#[derive(Clone, Debug)]
struct Taken {
    outline: NodeId,
    seam: usize,
    /// All seams of it: with an open dart in the armhole there is one on either side.
    parts: Vec<usize>,
    ends: [Point; 2],
    length: f64,
}

/// What there is to say about the armholes taken, for the document of `revision`.
#[derive(Default)]
struct State {
    revision: Option<(u64, u64)>,
    /// The front one, then the back one.
    taken: Vec<Taken>,
    made: Option<Result<Check, String>>,
}

pub struct SleeveTool {
    state: RefCell<State>,
    hover: Option<(NodeId, usize)>,
    measures: Measures,
    /// Marks go on the armholes, too.
    marks: bool,
    asked: Option<Ask>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Ask {
    Draw,
    Clear,
}

impl Default for SleeveTool {
    fn default() -> Self {
        Self { state: RefCell::default(), hover: None, measures: Measures::default(), marks: true, asked: None }
    }
}

fn found(cx: &ToolContext, outline: NodeId) -> Option<Found> {
    bridge::piece_of(cx.doc, outline).filter(|f| f.outline == outline)
}

/// The whole armhole that seam number `seam` of the piece `f` is of.
fn taken(f: &Found, all: &[Seam], seam: usize) -> Result<(Taken, Over), SleeveError> {
    let whole = armhole(&f.piece.outline, seam)?;
    let ends = all.get(seam).map(|s| [s.start, s.end]).ok_or(SleeveError::NoArmhole)?;
    Ok((Taken { outline: f.outline, seam, parts: whole.seams.clone(), ends, length: length(&whole.line) }, whole))
}

impl SleeveTool {
    /// Look at the armholes again when the document or a measure changed.
    fn refresh(&self, cx: &ToolContext) {
        let mut state = self.state.borrow_mut();
        if state.revision == Some(cx.revision) {
            return;
        }
        state.revision = Some(cx.revision);
        let mut lines = vec![];
        let mut now = vec![];
        for t in &state.taken {
            let again = found(cx, t.outline).and_then(|f| {
                let all = seams(&f.piece.outline);
                let same = |s: &Seam| s.start.distance(t.ends[0]) < SAME && s.end.distance(t.ends[1]) < SAME;
                let i = all.iter().position(same)?;
                taken(&f, &all, i).ok()
            });
            // Without its front armhole the back one would count as the front.
            let Some((t, whole)) = again else { break };
            now.push(t);
            lines.push(whole.line);
        }
        state.taken = now;
        state.made = match lines.as_slice() {
            [front, back] => Some(sleeve(front, back, &self.measures).map(|s| s.check).map_err(|e| e.to_string())),
            _ => None,
        };
    }

    fn click(&mut self, cx: &ToolContext, p: Point) -> Vec<Action> {
        self.refresh(cx);
        let state = self.state.get_mut();
        let Some(at) = seam_at(cx, p) else { return vec![Action::Status(NO_SEAM.into())] };
        let new = match taken(&at.found, &seams(&at.found.piece.outline), at.index) {
            Ok((new, _)) => new,
            Err(e) => return vec![Action::Status(e.to_string())],
        };
        if state.taken.len() > 1 {
            state.taken.clear();
        }
        // The same armhole again is no second one, neither is its part beyond a dart.
        if !state.taken.iter().any(|t| t.outline == new.outline && t.parts.contains(&new.seam)) {
            state.taken.push(new);
        }
        state.revision = None;
        self.refresh(cx);
        let said = self.state.get_mut().made.as_ref().and_then(remark);
        vec![Action::Status(said.unwrap_or_default())]
    }

    fn draw(&mut self, cx: &ToolContext) -> Vec<Action> {
        self.refresh(cx);
        let state = self.state.get_mut();
        let [front, back] = state.taken.as_slice() else { return vec![Action::Status(NO_SEAM.into())] };
        if let Some(Err(e)) = &state.made {
            return vec![Action::Status(e.clone())];
        }
        let m = self.measures;
        let p = json!({
            "front": front.outline.0, "frontSeam": front.seam, "back": back.outline.0, "backSeam": back.seam,
            "length": m.length, "hem": m.hem, "lower": m.lower, "less": m.less, "dart": m.dart, "marks": self.marks,
        });
        vec![Action::Exec(COMMAND.into(), p)]
    }
}

impl Tool for SleeveTool {
    fn id(&self) -> &'static str {
        ID
    }

    fn pointer(&mut self, cx: &ToolContext, ev: &PointerEvent) -> Vec<Action> {
        if !ev.pos.is_finite() {
            return vec![];
        }
        match ev.kind {
            PointerKind::Move => {
                self.hover = seam_at(cx, ev.pos).map(|s| (s.found.outline, s.index));
                vec![]
            }
            PointerKind::Down => self.click(cx, ev.pos),
            _ => vec![],
        }
    }

    fn key(&mut self, cx: &ToolContext, key: ToolKey, _mods: Mods) -> Vec<Action> {
        match key {
            ToolKey::Enter => self.draw(cx),
            ToolKey::Escape => {
                *self.state.get_mut() = State::default();
                vec![]
            }
            _ => vec![],
        }
    }

    fn claims_key(&self, _cx: &ToolContext, key: ToolKey) -> bool {
        let taken = self.state.borrow().taken.len();
        (key == ToolKey::Escape && taken > 0) || (key == ToolKey::Enter && taken > 1)
    }

    fn ends_on_escape(&self, _cx: &ToolContext) -> bool {
        !self.state.borrow().taken.is_empty()
    }

    fn overlays(&self, cx: &ToolContext) -> Vec<Overlay> {
        self.refresh(cx);
        let state = self.state.borrow();
        let mut out = vec![];
        let next = if state.taken.len() == 1 { BACK } else { FRONT };
        if let Some((id, index)) = self.hover
            && let Some(f) = found(cx, id)
            && let Some(s) = seams(&f.piece.outline).get(index)
        {
            out.push(Overlay::Path { path: path_of(&f.piece.outline, s), color: next, width: 1.5, dashed: false });
        }
        for (t, color) in state.taken.iter().zip([FRONT, BACK]) {
            let Some(f) = found(cx, t.outline) else { continue };
            let all = seams(&f.piece.outline);
            for s in t.parts.iter().filter_map(|i| all.get(*i)) {
                out.push(Overlay::Path { path: path_of(&f.piece.outline, s), color, width: 3.0, dashed: false });
            }
            if let Some(s) = all.get(t.seam) {
                out.push(Overlay::Measure { p: middle_of(&f.piece.outline, s), text: format!("{:.2} cm", t.length) });
            }
        }
        out
    }

    fn cursor(&self, _cx: &ToolContext, _p: Point, _mods: Mods) -> Cursor {
        if self.hover.is_some() { Cursor::Hand } else { Cursor::Crosshair }
    }

    /// The measures, `lengths` of the armholes taken, and with both of them `check`: what the sleeve
    /// would be like, with a `warning` when that is far from usual, or `error`.
    fn options(&self) -> Value {
        let (state, m) = (self.state.borrow(), &self.measures);
        let mut out = json!({
            "length": m.length, "hem": m.hem, "lower": m.lower, "less": m.less, "dart": m.dart, "marks": self.marks,
            "lengths": state.taken.iter().map(|t| t.length).collect::<Vec<_>>(),
        });
        match &state.made {
            Some(Ok(c)) => {
                out["check"] = check(c);
                out["warning"] = json!((c.arm < NARROW_ARM).then(|| narrow(c.arm)));
            }
            Some(Err(e)) => out["error"] = json!(e),
            None => {}
        }
        out
    }

    fn check_option(&self, key: &str, value: &Value) -> Result<(), String> {
        match key {
            "length" | "hem" => crate::option_check::number(key, value, 1.0, 300.0),
            "lower" | "less" => crate::option_check::number(key, value, -10.0, 20.0),
            "dart" | "marks" if value.is_boolean() => Ok(()),
            "dart" | "marks" => Err(format!("`{key}` must be true or false")),
            "do" if ask(value).is_some() => Ok(()),
            "do" => Err("`do` must be \"draw\" or \"clear\"".into()),
            _ => Err(crate::option_check::unknown(key)),
        }
    }

    fn set_option(&mut self, key: &str, value: &Value) {
        let m = &mut self.measures;
        match (key, value.as_f64(), value.as_bool()) {
            ("length", Some(v), _) => m.length = v.clamp(1.0, 300.0),
            ("hem", Some(v), _) => m.hem = v.clamp(1.0, 300.0),
            ("lower", Some(v), _) => m.lower = v.clamp(-10.0, 20.0),
            ("less", Some(v), _) => m.less = v.clamp(-10.0, 20.0),
            ("dart", _, Some(on)) => m.dart = on,
            ("marks", _, Some(on)) => self.marks = on,
            ("do", _, _) => self.asked = ask(value),
            _ => {}
        }
        self.state.get_mut().revision = None;
    }

    fn options_set(&mut self, cx: &ToolContext) -> Vec<Action> {
        match self.asked.take() {
            Some(Ask::Draw) => self.draw(cx),
            Some(Ask::Clear) => {
                *self.state.get_mut() = State::default();
                vec![]
            }
            None => {
                self.refresh(cx);
                vec![]
            }
        }
    }

    fn deactivate(&mut self, _cx: &ToolContext) -> Vec<Action> {
        *self.state.get_mut() = State::default();
        self.hover = None;
        vec![]
    }
}

/// `c` as the panel and the command show it.
pub fn check(c: &Check) -> Value {
    json!({
        "round": c.round, "high": c.high, "across": c.across, "width": c.width, "cap": c.cap, "ease": c.ease,
        "arm": c.arm, "hem": c.hem, "stretch": c.stretch,
    })
}

/// What there is to say about a sleeve before it is drawn.
fn remark(made: &Result<Check, String>) -> Option<String> {
    match made {
        Ok(c) => (c.arm < NARROW_ARM).then(|| narrow(c.arm)),
        Err(e) => Some(e.clone()),
    }
}

/// What to say about an upper arm that is only `cm` wide.
pub fn narrow(cm: f64) -> String {
    format!("The upper arm is only {cm:.1} cm wide, usual are 28 to 36 cm. Check that you clicked the whole armhole")
}

fn ask(value: &Value) -> Option<Ask> {
    match value.as_str()? {
        "draw" => Some(Ask::Draw),
        "clear" => Some(Ask::Clear),
        _ => None,
    }
}
