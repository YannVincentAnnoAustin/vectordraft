//! The Lapel Collar tool: a click on the neck of the back tells how long the collar is, one on the front
//! edge where the lapel begins. Lapel and collar show at once and follow the measures in the panel.
//! Enter draws them.

use std::cell::RefCell;

use craft_geom::Point;
use craft_geom::kurbo::{Affine, BezPath};
use schnitt_kern::Line;
use schnitt_kern::lapel::{LapelError, Measures, Shape, back, lapel, straight};
use schnitt_kern::measure::{Seam, seams};
use serde_json::{Value, json};
use vectorcraft_doc::NodeId;

use super::bridge::{self, Found, PT_PER_CM, to_cm, to_pt};
use super::pick::{middle_of, path_of, seam_at};
use crate::{Action, Cursor, Mods, Overlay, PointerEvent, PointerKind, Tool, ToolContext, ToolKey};

pub const ID: &str = "schnittLapel";
pub const COMMAND: &str = "schnitt.lapel";
pub const NO_BACK: &str = "Click the neck of the back first";
pub const NO_FRONT: &str = "Click the straight front edge where the lapel begins";
pub const SAME_PIECE: &str = "The neck you clicked is the front's own. Click the neck of the back";

const FRONT: [u8; 3] = [0, 120, 215];
const BACK: [u8; 3] = [230, 90, 20];
/// Two points nearer than this are the same corner (cm).
const SAME: f64 = 1e-3;
/// The lapel begins at full steps of this from the neck when it is clicked (cm).
const STEP: f64 = 0.5;

/// The measures that are lengths, with the least and the greatest value (cm).
pub const LENGTHS: [(&str, f64, f64); 15] = [
    ("overlap", 0.0, 20.0),
    ("wider", 0.0, 10.0),
    ("stand", 0.5, 8.0),
    ("collar", 1.0, 25.0),
    ("spring", 0.0, 10.0),
    ("width", 2.0, 30.0),
    ("gorge", 4.0, 30.0),
    ("notch", 0.5, 20.0),
    ("point", 0.5, 20.0),
    ("round", 0.0, 10.0),
    ("roll", 0.0, 3.0),
    ("facing", 0.0, 40.0),
    ("shoulder", 0.0, 20.0),
    ("spacing", 0.5, 100.0),
    ("hole", 0.0, 20.0),
];

/// The length `key` of `m`.
pub fn length_of<'a>(m: &'a mut Measures, key: &str) -> Option<&'a mut f64> {
    Some(match key {
        "overlap" => &mut m.overlap,
        "wider" => &mut m.wider,
        "stand" => &mut m.stand,
        "collar" => &mut m.collar,
        "spring" => &mut m.spring,
        "width" => &mut m.width,
        "gorge" => &mut m.gorge,
        "notch" => &mut m.notch,
        "point" => &mut m.front,
        "round" => &mut m.round,
        "roll" => &mut m.roll,
        "facing" => &mut m.facing,
        "shoulder" => &mut m.shoulder,
        "spacing" => &mut m.spacing,
        "hole" => &mut m.hole,
        _ => return None,
    })
}

/// The measures as the command takes them.
fn values(m: &Measures) -> Value {
    let mut out = json!({ "shape": m.shape.key(), "buttons": m.buttons });
    let mut m = *m;
    for (key, _, _) in LENGTHS {
        out[key] = json!(length_of(&mut m, key));
    }
    out
}

/// A seam that was clicked, found again by its ends when the document changes.
#[derive(Clone, Copy, Debug)]
struct Taken {
    outline: NodeId,
    ends: [Point; 2],
}

impl Taken {
    fn new(outline: NodeId, s: &Seam) -> Self {
        Self { outline, ends: [s.start, s.end] }
    }

    fn find(&self, cx: &ToolContext) -> Option<(Found, usize)> {
        let found = bridge::piece_of(cx.doc, self.outline).filter(|f| f.outline == self.outline)?;
        let same = |s: &Seam| s.start.distance(self.ends[0]) < SAME && s.end.distance(self.ends[1]) < SAME;
        let i = seams(&found.piece.outline).iter().position(same)?;
        Some((found, i))
    }
}

/// What will be drawn: the front with its lapel, the collar, and the lines on them (pt).
struct Shown {
    front: BezPath,
    collar: BezPath,
    lines: BezPath,
    back: Option<BezPath>,
    /// Where the lapel begins.
    begins: Point,
    /// The collar's seam from its centre back to its front edge (cm).
    seam: f64,
}

/// What there is to show for the document of `revision`.
#[derive(Default)]
struct State {
    revision: Option<(u64, u64)>,
    back: Option<Taken>,
    front: Option<Taken>,
    /// Half of the back neck as it is (cm).
    neck: Option<f64>,
    made: Option<Result<Shown, String>>,
    /// The document they were drawn in: once it changed they are done with.
    drawn: Option<(u64, u64)>,
}

pub struct LapelTool {
    state: RefCell<State>,
    hover: Option<(NodeId, usize)>,
    measures: Measures,
    /// How far below the upper end of the front edge the lapel begins (cm).
    at: f64,
    asked: Option<Ask>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Ask {
    Draw,
    Clear,
}

impl Default for LapelTool {
    fn default() -> Self {
        Self { state: RefCell::default(), hover: None, measures: Measures::default(), at: 15.0, asked: None }
    }
}

fn page(line: &Line) -> BezPath {
    Affine::scale(PT_PER_CM) * line.to_path()
}

/// Lapel and collar for the seams taken.
fn show((behind, neck): (&Found, usize), (front, edge): (&Found, usize), at: f64, m: &Measures) -> Result<Shown, LapelError> {
    let wide = back(&behind.piece, neck, m.wider)?;
    let made = lapel(&front.piece, edge, at, wide.neck, m)?;
    let lines = [&made.centre, &made.roll, &made.under.roll].into_iter().chain(&made.crosses).chain(&made.holes);
    let lines: BezPath = lines.chain(made.facing.as_ref().map(|f| &f.piece.outline)).flat_map(|l| l.to_path()).collect();
    Ok(Shown {
        front: page(&made.outline),
        collar: page(&made.under.outline),
        lines: Affine::scale(PT_PER_CM) * lines,
        back: (m.wider > 0.0).then(|| page(&wide.outline)),
        begins: to_pt(made.begins),
        seam: wide.neck + made.neck,
    })
}

impl LapelTool {
    /// Look at the pieces again when the document or a measure changed.
    fn refresh(&self, cx: &ToolContext) {
        let mut state = self.state.borrow_mut();
        if state.revision == Some(cx.revision) {
            return;
        }
        if state.drawn.is_some_and(|r| r != cx.revision) {
            *state = State::default();
        }
        state.revision = Some(cx.revision);
        let behind = state.back.as_ref().and_then(|t| t.find(cx));
        let front = state.front.as_ref().and_then(|t| t.find(cx));
        state.back = state.back.filter(|_| behind.is_some());
        state.front = state.front.filter(|_| front.is_some());
        state.neck = behind.as_ref().and_then(|(f, i)| back(&f.piece, *i, 0.0).ok()).map(|b| b.neck);
        state.made = match (&behind, &front) {
            (Some((b, _)), Some((f, _))) if b.outline == f.outline => Some(Err(SAME_PIECE.into())),
            (Some((b, i)), Some((f, k))) => Some(show((b, *i), (f, *k), self.at, &self.measures).map_err(|e| e.to_string())),
            _ => None,
        };
    }

    /// What to say about the pieces taken: what is missing, or why there is no lapel.
    fn said(&self, cx: &ToolContext) -> String {
        self.refresh(cx);
        let state = self.state.borrow();
        match (&state.back, &state.front, &state.made) {
            (_, _, Some(Err(e))) => e.clone(),
            (None, _, _) => NO_BACK.into(),
            (_, None, _) => NO_FRONT.into(),
            _ => String::new(),
        }
    }

    /// A straight seam is the front edge, a curved one the neck of the back.
    fn click(&mut self, cx: &ToolContext, p: Point) -> Vec<Action> {
        self.refresh(cx);
        let Some(at) = seam_at(cx, p) else { return vec![Action::Status(self.said(cx))] };
        let outline = &at.found.piece.outline;
        let all = seams(outline);
        let Some(s) = all.get(at.index) else { return vec![] };
        let state = self.state.get_mut();
        if straight(outline, s) {
            if state.back.is_none() {
                return vec![Action::Status(NO_BACK.into())];
            }
            let top = if s.start.y <= s.end.y { s.start } else { s.end };
            let on = outline.nearest(to_cm(p)).map_or(top, |n| n.p);
            self.at = (on.distance(top) / STEP).round() * STEP;
            state.front = Some(Taken::new(at.found.outline, s));
        } else {
            state.back = Some(Taken::new(at.found.outline, s));
        }
        state.revision = None;
        // Once the neck is taken the next click is asked for in the panel, not as a complaint.
        let said = self.said(cx);
        vec![Action::Status(if said == NO_FRONT { String::new() } else { said })]
    }

    fn draw(&mut self, cx: &ToolContext) -> Vec<Action> {
        let said = self.said(cx);
        let state = self.state.get_mut();
        let (Some(behind), Some(front)) = (state.back.and_then(|t| t.find(cx)), state.front.and_then(|t| t.find(cx))) else {
            return vec![Action::Status(said)];
        };
        if !matches!(state.made, Some(Ok(_))) {
            return vec![Action::Status(said)];
        }
        let mut p = values(&self.measures);
        p["front"] = json!(front.0.outline.0);
        p["frontSeam"] = json!(front.1);
        p["back"] = json!(behind.0.outline.0);
        p["backSeam"] = json!(behind.1);
        p["at"] = json!(self.at);
        state.drawn = Some(cx.revision);
        vec![Action::Exec(COMMAND.into(), p)]
    }
}

impl Tool for LapelTool {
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

    fn claims_key(&self, cx: &ToolContext, key: ToolKey) -> bool {
        let state = self.state.borrow();
        (key == ToolKey::Escape && self.ends_on_escape(cx)) || (key == ToolKey::Enter && state.made.is_some())
    }

    fn ends_on_escape(&self, _cx: &ToolContext) -> bool {
        let state = self.state.borrow();
        state.back.is_some() || state.front.is_some()
    }

    fn overlays(&self, cx: &ToolContext) -> Vec<Overlay> {
        self.refresh(cx);
        let state = self.state.borrow();
        let path = |path: BezPath, color, width, dashed| Overlay::Path { path, color, width, dashed };
        let mut out = vec![];
        if let Some((id, index)) = self.hover
            && let Some(f) = bridge::piece_of(cx.doc, id)
            && let Some(s) = seams(&f.piece.outline).get(index)
        {
            let color = if straight(&f.piece.outline, s) { FRONT } else { BACK };
            out.push(path(path_of(&f.piece.outline, s), color, 1.5, false));
        }
        if let Some((f, i)) = state.back.as_ref().and_then(|t| t.find(cx))
            && let Some(s) = seams(&f.piece.outline).get(i)
        {
            out.push(path(path_of(&f.piece.outline, s), BACK, 3.0, false));
            let text = format!("{:.2} cm", state.neck.unwrap_or(s.length));
            out.push(Overlay::Measure { p: middle_of(&f.piece.outline, s), text });
        }
        if let Some(Ok(shown)) = &state.made {
            out.push(path(shown.front.clone(), FRONT, 2.0, false));
            out.push(path(shown.collar.clone(), BACK, 2.0, false));
            out.push(path(shown.lines.clone(), FRONT, 1.0, true));
            out.extend(shown.back.clone().map(|b| path(b, BACK, 1.5, true)));
            out.push(Overlay::Anchor { p: shown.begins, color: FRONT, filled: true, size: 8.0 });
            out.push(Overlay::Measure { p: shown.begins, text: format!("{:.2} cm", self.at) });
        }
        out
    }

    fn cursor(&self, _cx: &ToolContext, _p: Point, _mods: Mods) -> Cursor {
        if self.hover.is_some() { Cursor::Hand } else { Cursor::Crosshair }
    }

    /// The measures, `at` (how far below the neck the lapel begins, cm), `neck` (half of the back neck),
    /// `seam` (the collar's), whether it is `ready` to be drawn, and the `error` when it can't be.
    fn options(&self) -> Value {
        let state = self.state.borrow();
        let mut out = values(&self.measures);
        out["at"] = json!(self.at);
        if let Some(neck) = state.neck {
            out["neck"] = json!(neck);
        }
        match &state.made {
            Some(Ok(shown)) => {
                out["ready"] = json!(true);
                out["seam"] = json!(shown.seam);
            }
            Some(Err(e)) => out["error"] = json!(e),
            None => {}
        }
        out
    }

    fn check_option(&self, key: &str, value: &Value) -> Result<(), String> {
        match key {
            "shape" => crate::option_check::one_of(key, value, &Shape::ALL.map(Shape::key)),
            "at" => crate::option_check::number(key, value, 0.0, 300.0),
            "buttons" => crate::option_check::number(key, value, 0.0, 100.0),
            "do" if ask(value).is_some() => Ok(()),
            "do" => Err("`do` must be \"draw\" or \"clear\"".into()),
            _ => match LENGTHS.iter().find(|(k, _, _)| *k == key) {
                Some((_, least, most)) => crate::option_check::number(key, value, *least, *most),
                None => Err(crate::option_check::unknown(key)),
            },
        }
    }

    fn set_option(&mut self, key: &str, value: &Value) {
        let m = &mut self.measures;
        match (key, value.as_f64()) {
            ("shape", _) => m.shape = value.as_str().and_then(Shape::from_key).unwrap_or(m.shape),
            ("at", Some(v)) => self.at = v.clamp(0.0, 300.0),
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            ("buttons", Some(v)) => m.buttons = v.round().clamp(0.0, 100.0) as usize,
            ("do", _) => self.asked = ask(value),
            (_, Some(v)) => {
                if let Some((_, least, most)) = LENGTHS.iter().find(|(k, _, _)| *k == key)
                    && let Some(own) = length_of(m, key)
                {
                    *own = v.clamp(*least, *most);
                }
            }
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

fn ask(value: &Value) -> Option<Ask> {
    match value.as_str()? {
        "draw" => Some(Ask::Draw),
        "clear" => Some(Ask::Clear),
        _ => None,
    }
}
