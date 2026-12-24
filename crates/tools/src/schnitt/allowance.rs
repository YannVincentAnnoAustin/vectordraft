//! The Seam Allowance tool: gives every seam of a piece its own width. A click in a piece takes the
//! piece, a click on a seam takes that seam (with Shift, more of them); the panel's widths then go
//! to the seams taken, or to all of them, and so does a width typed on the canvas and confirmed with
//! Enter. Each seam shows its width.
//!
//! The corners of the piece taken show a small square. A click on one takes the corner (with Shift,
//! more of them), and the panel says how the allowances meet there.

use std::cell::RefCell;

use craft_geom::Point;
use schnitt_kern::allowance::corners::{self, CornerAt};
use schnitt_kern::allowance::keep::{self, Given};
use schnitt_kern::allowance::{Corner, Note, NoteKind, allowance, darts};
use schnitt_kern::measure::seams;
use serde_json::{Value, json};
use vectorcraft_doc::NodeId;

use super::bridge::{self, Found, to_cm, to_pt};
use super::pick::{middle_of, path_of, pieces_at, seam_at};
use crate::value_box::ValueCell;
use crate::{Action, Cursor, Mods, Overlay, PointerEvent, PointerKind, Tool, ToolContext, ToolKey};

pub const ID: &str = "schnittAllowance";
pub const COMMAND: &str = "schnitt.allowance";

const PIECE: [u8; 3] = [0, 120, 215];
const TAKEN: [u8; 3] = [230, 90, 20];
/// How near the pointer must be to a corner's square (screen pixels): less than to a seam, so that
/// a seam is still taken close to its ends.
const CORNER_REACH: f64 = 6.0;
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
    /// There are darts whose cloth is folded to one side, and it is the other than usual.
    darts: bool,
    other_side: bool,
    /// What the cutting line could not be given.
    notes: Vec<String>,
    /// The corners that can be shaped, and the numbers of those taken.
    corners: Vec<CornerAt>,
    picked: Vec<usize>,
    /// What the corners taken can be made as: some of them, at least.
    possible: Vec<Corner>,
    /// There are sharp corners that are not squared yet.
    sharp: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Ask {
    /// The width, and whether it is a hem's; what is `None` stays as it is on every seam.
    Give(Option<f64>, Option<bool>),
    /// Fold the closed darts to the other side than usual, or not.
    Side(bool),
    Draw,
    Remove,
    /// Shape the corners taken.
    Shape(Shape),
    SquareSharp,
}

/// What is asked of a corner. Which seam comes first is chosen when it is not said.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shape {
    Extend,
    Square,
    Mirror,
    Mitre,
    Blunt,
    /// The same as now with the other seam first.
    Swap,
}

impl Shape {
    fn named(name: &str) -> Option<Self> {
        match name {
            "extend" => Some(Self::Extend),
            "square" => Some(Self::Square),
            "mirror" => Some(Self::Mirror),
            "mitre" => Some(Self::Mitre),
            "blunt" => Some(Self::Blunt),
            _ => None,
        }
    }
}

/// The name the options give a corner: which seam comes first is not part of it.
fn shape_of(kind: Corner) -> &'static str {
    match kind {
        Corner::Extend => "extend",
        Corner::SquareToFirst | Corner::SquareToSecond => "square",
        Corner::MirrorFirst | Corner::MirrorSecond => "mirror",
        Corner::Mitre => "mitre",
        Corner::Blunt => "blunt",
    }
}

#[derive(Default)]
pub struct AllowanceTool {
    state: RefCell<State>,
    hover: Option<(NodeId, usize)>,
    hover_corner: Option<usize>,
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

impl State {
    /// The piece `f` with the seams `taken` and the corners `picked`.
    fn of(f: &Found, taken: Vec<usize>, mut picked: Vec<usize>, revision: (u64, u64)) -> Self {
        let given = given(f);
        let outline = &f.piece.outline;
        let is_open = |i: usize| given.get(i % given.len().max(1)).is_some_and(|g| g.width == 0.0);
        let darts = darts(outline).iter().any(|d| is_open(d.corner) && is_open(d.corner + 1));
        let made = f.cutting.and_then(|_| allowance(outline, &keep::plan_for(&given, outline, f.other_side)).ok());
        // The dart without a roof, and a corner that was chosen and cannot be made.
        let loud = |n: &Note| match n.kind {
            NoteKind::NoRoof { .. } => true,
            NoteKind::CornerExtended { corner, .. } => given.get(corner).is_some_and(|g| g.corner.is_some()),
            _ => false,
        };
        let mut notes: Vec<String> = made.into_iter().flat_map(|m| m.notes).filter(loud).map(|n| n.to_string()).collect();
        notes.dedup();
        let corners = corners::corners(outline, &given);
        picked.retain(|i| corners.iter().any(|c| c.corner == *i));
        let at = |i: &usize| corners.iter().find(|c| c.corner == *i);
        let can = |kind: &Corner| picked.iter().filter_map(at).any(|c| corners::possible(outline, &given, f.other_side, c, *kind));
        let possible = Corner::ALL.into_iter().filter(can).collect();
        let plan = keep::plan(&given);
        let sharp = corners::sharp(outline, &given, f.other_side).iter().any(|(i, kind)| plan.corners.get(*i) != Some(kind));
        Self {
            corners,
            picked,
            possible,
            sharp,
            revision,
            outline: Some(f.outline),
            seams: taken,
            usual: usual(f),
            drawn: f.cutting.is_some(),
            darts,
            other_side: f.other_side,
            notes,
            given,
        }
    }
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
        // Another number of seams: the numbers mean others now.
        let same = given(&f).len() == state.given.len();
        let taken = if same { std::mem::take(&mut state.seams) } else { vec![] };
        let picked = if same { std::mem::take(&mut state.picked) } else { vec![] };
        *state = State::of(&f, taken, picked, cx.revision);
    }

    /// The corner of the piece taken whose square is under the pointer.
    fn corner_at(&self, cx: &ToolContext, p: Point) -> Option<usize> {
        let near = |c: &CornerAt| (c.corner, to_pt(c.at).distance(p));
        let state = self.state.borrow();
        state.corners.iter().map(near).filter(|c| c.1 <= cx.tol(CORNER_REACH)).min_by(|a, b| a.1.total_cmp(&b.1)).map(|c| c.0)
    }

    fn click(&mut self, cx: &ToolContext, p: Point, add: bool) -> Vec<Action> {
        self.typed.clear();
        if let Some(i) = self.corner_at(cx, p) {
            let state = self.state.get_mut();
            if let Some(f) = state.outline.and_then(|id| found(cx, id)) {
                let mut picked = if add { std::mem::take(&mut state.picked) } else { vec![] };
                match picked.iter().position(|k| *k == i) {
                    Some(k) => {
                        picked.remove(k);
                    }
                    None => picked.push(i),
                }
                *state = State::of(&f, vec![], picked, cx.revision);
                return vec![Action::Status(String::new())];
            }
        }
        let on_seam = seam_at(cx, p);
        let piece = on_seam.as_ref().map(|s| s.found.clone()).or_else(|| {
            let has = |f: &Found| schnitt_kern::meet::inside(&f.piece.outline.to_path(), to_cm(p));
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
        *state = State::of(&f, taken, vec![], cx.revision);
        vec![Action::Status(String::new())]
    }

    /// Is there something Escape takes back?
    fn ends(&self) -> bool {
        let state = self.state.borrow();
        !self.typed.is_empty() || !state.seams.is_empty() || !state.picked.is_empty()
    }

    /// What each corner taken is made as when `shape` is asked, leaving out those where it cannot be.
    fn shaped(&self, cx: &ToolContext, shape: Shape) -> Vec<(usize, Corner)> {
        let state = self.state.borrow();
        let Some(f) = state.outline.and_then(|id| found(cx, id)) else { return vec![] };
        let plan = keep::plan(&state.given);
        let one = |i: &usize| {
            let at = state.corners.iter().find(|c| c.corner == *i)?;
            let lead = |first, second| if corners::first_leads(&state.given, *i) { [first, second] } else { [second, first] };
            let kinds = match shape {
                Shape::Extend => vec![Corner::Extend],
                Shape::Mitre => vec![Corner::Mitre],
                Shape::Blunt => vec![Corner::Blunt],
                Shape::Square => lead(Corner::SquareToFirst, Corner::SquareToSecond).to_vec(),
                Shape::Mirror => lead(Corner::MirrorFirst, Corner::MirrorSecond).to_vec(),
                Shape::Swap => plan.corners.get(*i).map(|k| k.swapped()).filter(|k| Some(k) != plan.corners.get(*i)).into_iter().collect(),
            };
            let now = plan.corners.get(*i).copied();
            // One that already has this shape keeps its order.
            let kept = now.filter(|k| shape != Shape::Swap && kinds.contains(k));
            let kind = kept.or_else(|| kinds.into_iter().find(|k| corners::possible(&f.piece.outline, &state.given, state.other_side, at, *k)))?;
            Some((*i, kind))
        };
        state.picked.iter().filter_map(one).collect()
    }

    /// The typed width, once it reads as one.
    fn typed_width(&self) -> Option<f64> {
        self.typed.replace(',', ".").parse().ok().filter(|w| (0.0..=WIDEST).contains(w))
    }

    /// Give the typed width to the seams taken; a hem stays one.
    fn confirm(&mut self, cx: &ToolContext) -> Vec<Action> {
        let Some(width) = self.typed_width() else { return vec![] };
        self.typed.clear();
        self.apply(cx, Ask::Give(Some(width), None))
    }

    fn apply(&mut self, cx: &ToolContext, asked: Ask) -> Vec<Action> {
        let shaped = match asked {
            Ask::Shape(shape) => self.shaped(cx, shape),
            _ => vec![],
        };
        let state = self.state.get_mut();
        let Some(id) = state.outline else { return vec![Action::Status(NO_PIECE.into())] };
        let mut changed = vec![];
        // The panel shows this until the document is at hand again.
        if let Ask::Give(width, hem) = asked {
            let State { given, seams, usual, .. } = state;
            let gets = |i: usize, g: &Given| {
                let one = g.width > 0.0 || width == Some(0.0) || (width.is_some() && usual.get(i) == Some(&true));
                if seams.is_empty() { one } else { seams.contains(&i) }
            };
            for (i, g) in given.iter_mut().enumerate().filter(|(i, g)| gets(*i, g)) {
                (g.width, g.hem) = (width.unwrap_or(g.width), hem.unwrap_or(g.hem));
                changed.push(json!({ "seam": i, "width": g.width, "hem": g.hem }));
            }
        }
        state.drawn = asked != Ask::Remove;
        if let Ask::Side(other) = asked {
            state.other_side = other;
        }
        let p = match asked {
            Ask::Remove => json!({ "id": id.0, "remove": true }),
            Ask::Draw => json!({ "id": id.0 }),
            Ask::Side(other) => json!({ "id": id.0, "otherSide": other }),
            Ask::Give(..) => json!({ "id": id.0, "seams": changed }),
            Ask::SquareSharp => json!({ "id": id.0, "squareSharp": true }),
            Ask::Shape(_) if shaped.is_empty() => return vec![],
            Ask::Shape(_) => {
                for (i, kind) in &shaped {
                    keep::choose(&mut state.given, *i, Some(*kind));
                }
                let corners: Vec<Value> = shaped.iter().map(|(i, k)| json!({ "corner": i, "kind": k.name() })).collect();
                json!({ "id": id.0, "corners": corners })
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
                self.hover_corner = self.corner_at(cx, ev.pos);
                self.hover = seam_at(cx, ev.pos).map(|s| (s.found.outline, s.index)).filter(|_| self.hover_corner.is_none());
                vec![]
            }
            PointerKind::Down => self.click(cx, ev.pos, ev.mods.shift),
            _ => vec![],
        }
    }

    fn key(&mut self, cx: &ToolContext, key: ToolKey, _mods: Mods) -> Vec<Action> {
        match key {
            ToolKey::Enter => return self.confirm(cx),
            ToolKey::Backspace | ToolKey::Delete => {
                self.typed.pop();
            }
            ToolKey::Escape if !self.typed.is_empty() => self.typed.clear(),
            ToolKey::Escape => {
                let state = self.state.get_mut();
                state.seams.clear();
                state.picked.clear();
            }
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
        for c in &state.corners {
            let (taken, hover) = (state.picked.contains(&c.corner), self.hover_corner == Some(c.corner));
            let color = if taken { TAKEN } else { PIECE };
            out.push(Overlay::Anchor { p: to_pt(c.at), color, filled: taken || hover, size: if hover { 9.0 } else { 7.0 } });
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
        if self.hover.is_some() || self.hover_corner.is_some() { Cursor::Hand } else { Cursor::Arrow }
    }

    /// `width` (cm) and `hem` go to the seams taken; both are null when these differ. `otherSide`: the
    /// closed `darts` are folded to the other side than usual. `notes`: what there was no room for.
    /// `corners` counts the corners taken; `corner` is their shape (null when they differ),
    /// `possible` what they can be made as, `inner` that all of them have one way only, `swap` that
    /// the other seam can come first. `sharp`: sharp corners are left to square.
    fn options(&self) -> Value {
        let state = self.state.borrow();
        let of: Vec<Given> = state.seams.iter().filter_map(|i| state.given.get(*i)).copied().collect();
        let of = if of.is_empty() { state.given.iter().filter(|g| g.width > 0.0).copied().collect() } else { of };
        let first = of.first();
        let width = first.map(|g| g.width).filter(|w| of.iter().all(|g| g.width == *w));
        let hem = first.map(|g| g.hem).filter(|h| of.iter().all(|g| g.hem == *h));
        let plan = keep::plan(&state.given);
        let now: Vec<Corner> = state.picked.iter().filter_map(|i| plan.corners.get(*i)).copied().collect();
        let corner = now.first().map(|k| shape_of(*k)).filter(|k| now.iter().all(|n| shape_of(*n) == *k));
        let mut possible: Vec<&str> = state.possible.iter().map(|k| shape_of(*k)).collect();
        possible.dedup();
        let swap = now.iter().any(|k| k.swapped() != *k && state.possible.contains(&k.swapped()));
        let inner = !now.is_empty() && state.corners.iter().filter(|c| state.picked.contains(&c.corner)).all(CornerAt::inner);
        json!({
            "corners": state.picked.len(), "corner": corner, "possible": possible, "inner": inner, "swap": swap, "sharp": state.sharp,
            "piece": state.outline.is_some(), "seams": state.seams.len(), "width": width, "hem": hem, "drawn": state.drawn,
            "darts": state.darts, "otherSide": state.other_side, "notes": state.notes,
        })
    }

    fn check_option(&self, key: &str, value: &Value) -> Result<(), String> {
        match key {
            // Reported where the seams differ; it changes nothing.
            "width" | "hem" if value.is_null() => Ok(()),
            "width" | "hemWidth" => crate::option_check::number(key, value, 0.0, WIDEST),
            "hem" if value.is_boolean() => Ok(()),
            "hem" => Err("`hem` must be true or false".into()),
            "otherSide" if value.is_boolean() => Ok(()),
            "otherSide" => Err("`otherSide` must be true or false".into()),
            "do" if matches!(value.as_str(), Some("draw" | "remove" | "squareSharp" | "swapCorner")) => Ok(()),
            "do" => Err("`do` must be \"draw\", \"remove\", \"squareSharp\" or \"swapCorner\"".into()),
            // Reported where the corners differ; it changes nothing.
            "corner" if value.is_null() || value.as_str().and_then(Shape::named).is_some() => Ok(()),
            "corner" => Err("`corner` must be \"extend\", \"square\", \"mirror\", \"mitre\" or \"blunt\"".into()),
            _ => Err(crate::option_check::unknown(key)),
        }
    }

    /// `width` is that of a plain seam, `hemWidth` that of a hem, which is folded over. `hem` alone
    /// leaves every seam its width.
    fn set_option(&mut self, key: &str, value: &Value) {
        let asked = match (key, value.as_f64(), value.as_str()) {
            ("width", Some(v), _) => Some(Ask::Give(Some(v), Some(false))),
            ("hemWidth", Some(v), _) => Some(Ask::Give(Some(v), Some(true))),
            ("hem", ..) => value.as_bool().map(|on| Ask::Give(None, Some(on))),
            ("otherSide", ..) => value.as_bool().map(Ask::Side),
            ("do", _, Some("draw")) => Some(Ask::Draw),
            ("do", _, Some("remove")) => Some(Ask::Remove),
            ("do", _, Some("squareSharp")) => Some(Ask::SquareSharp),
            ("do", _, Some("swapCorner")) => Some(Ask::Shape(Shape::Swap)),
            ("corner", _, Some(name)) => Shape::named(name).map(Ask::Shape),
            _ => None,
        };
        self.asked.extend(asked);
    }

    fn options_set(&mut self, cx: &ToolContext) -> Vec<Action> {
        self.refresh(cx);
        std::mem::take(&mut self.asked).into_iter().flat_map(|a| self.apply(cx, a)).collect()
    }

    fn deactivate(&mut self, _cx: &ToolContext) -> Vec<Action> {
        *self = Self::default();
        vec![]
    }
}
