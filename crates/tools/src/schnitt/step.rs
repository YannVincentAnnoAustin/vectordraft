//! The Steps tool: puts pieces into another step of the pattern. The step is chosen by its tag, in the list or by a
//! click on one of its pieces; from then on a click on a piece, or a drag around several, puts them into it. With Alt
//! copies go there and the pieces stay as they are.

use craft_geom::kurbo::{Line as Edge, ParamCurve, ParamCurveNearest, PathSeg, Shape};
use craft_geom::{Point, Rect};
use schnitt_kern::meet::{hits, inside};
use serde_json::{Value, json};
use vectorcraft_doc::{Document, NodeId};

use super::pick::REACH;
use super::{bridge, steps};
use crate::{Action, Cursor, Mods, Overlay, PointerEvent, PointerKind, Tool, ToolContext, ToolKey};

pub const ID: &str = "schnittSteps";
pub const COMMAND: &str = "schnitt.toStep";
pub const NO_STEP: &str = "Choose a step first: click its name or one of its pieces";
pub const NO_PIECE: &str = "Click a piece, or drag a frame around several";
pub const IN_STEP: &str = "The piece is in this step already";

/// A frame that is being drawn.
#[derive(Clone, Copy)]
struct Frame {
    from: Point,
    to: Point,
    /// The pointer went far enough from the press for a frame.
    moved: bool,
}

impl Frame {
    fn rect(self) -> Rect {
        Rect::from_points(self.from, self.to)
    }
}

#[derive(Default)]
pub struct StepTool {
    /// The id of the chosen step's artboard, which stays the same when the steps change places.
    step: Option<u32>,
    hover: Option<NodeId>,
    frame: Option<Frame>,
}

/// The index and the colour of the step whose artboard has this id.
fn step_with(doc: &Document, id: u32) -> Option<(usize, [u8; 3])> {
    steps::steps(doc).find(|(i, _)| doc.artboards.get(*i).is_some_and(|a| a.id == id)).map(|(i, s)| (i, steps::color_of(s)))
}

/// The pieces that can be put into a step, by their outlines.
fn pieces(cx: &ToolContext) -> Vec<NodeId> {
    let mut all = bridge::outlines(cx.doc, cx.isolation);
    all.retain(|id| !steps::is_aside(cx.doc, *id));
    all
}

/// The piece at `p`: the smallest that it lies in, or else the nearest within reach of its edge.
pub fn piece_at(cx: &ToolContext, p: Point) -> Option<NodeId> {
    let reach = cx.tol(REACH);
    let near = |id: NodeId| {
        let path = cx.doc.node(id)?.path_data()?;
        if !path.control_bounds()?.inflate(reach, reach).contains(p) {
            return None;
        }
        let path = path.to_bezpath();
        let far = if inside(&path, p) { 0.0 } else { path.segments().map(|s| near_segment(s, p)).fold(f64::INFINITY, f64::min) };
        (far <= reach).then(|| (far, path.area().abs(), id))
    };
    pieces(cx).into_iter().filter_map(near).min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))).map(|(.., id)| id)
}

fn near_segment(s: PathSeg, p: Point) -> f64 {
    s.nearest(p, 1e-3).distance_sq.sqrt()
}

/// The pieces that the frame `r` touches.
fn pieces_in(cx: &ToolContext, r: Rect) -> Vec<NodeId> {
    let corners = [Point::new(r.x0, r.y0), Point::new(r.x1, r.y0), Point::new(r.x1, r.y1), Point::new(r.x0, r.y1)];
    let edges = [(0, 1), (1, 2), (2, 3), (3, 0)].map(|(a, b): (usize, usize)| Edge::new(corners[a], corners[b]));
    let touches = |id: &NodeId| {
        let Some(path) = cx.doc.node(*id).and_then(|n| n.path_data()) else { return false };
        if path.control_bounds().is_none_or(|b| b.x1 < r.x0 || r.x1 < b.x0 || b.y1 < r.y0 || r.y1 < b.y0) {
            return false;
        }
        let path = path.to_bezpath();
        path.segments().any(|s| r.contains(s.start()) || edges.iter().any(|e| !hits(&s.to_cubic(), *e).is_empty())) || inside(&path, r.center())
    };
    pieces(cx).into_iter().filter(touches).collect()
}

impl StepTool {
    fn chosen(&self, doc: &Document) -> Option<(usize, [u8; 3])> {
        step_with(doc, self.step?)
    }

    /// Put `ids` into the chosen step, or copies of them.
    fn put(&self, cx: &ToolContext, mut ids: Vec<NodeId>, copy: bool) -> Vec<Action> {
        let Some((step, _)) = self.chosen(cx.doc) else { return vec![Action::Status(NO_STEP.into())] };
        if ids.is_empty() {
            return vec![Action::Status(NO_PIECE.into())];
        }
        if !copy {
            ids.retain(|id| steps::board_of_part(cx.doc, *id) != Some(step));
        }
        if ids.is_empty() {
            return vec![Action::Status(IN_STEP.into())];
        }
        let ids: Vec<u64> = ids.into_iter().map(|id| id.0).collect();
        vec![Action::Exec(COMMAND.into(), json!({ "ids": ids, "step": step, "copy": copy }))]
    }

    /// A click on a piece: the first one chooses its step.
    fn click(&mut self, cx: &ToolContext, p: Point, copy: bool) -> Vec<Action> {
        let at = piece_at(cx, p);
        if self.chosen(cx.doc).is_some() {
            return self.put(cx, at.into_iter().collect(), copy);
        }
        let own = at.and_then(|id| steps::board_of_part(cx.doc, id)).filter(|i| steps::number(cx.doc, *i).is_some());
        let Some(board) = own.and_then(|i| cx.doc.artboards.get(i)) else { return vec![Action::Status(NO_STEP.into())] };
        self.step = Some(board.id);
        vec![Action::Status(String::new())]
    }
}

impl Tool for StepTool {
    fn id(&self) -> &'static str {
        ID
    }

    fn pointer(&mut self, cx: &ToolContext, ev: &PointerEvent) -> Vec<Action> {
        if !ev.pos.is_finite() {
            return vec![];
        }
        match ev.kind {
            PointerKind::Move => self.hover = piece_at(cx, ev.pos),
            PointerKind::Down => {
                self.hover = None;
                self.frame = Some(Frame { from: ev.pos, to: ev.pos, moved: false });
            }
            PointerKind::Drag => {
                if let Some(f) = &mut self.frame {
                    f.to = ev.pos;
                    f.moved |= f.from.distance(ev.pos) > cx.tol(super::pick::REACH / 2.0);
                }
            }
            PointerKind::Up => {
                return match self.frame.take() {
                    Some(f) if f.moved => self.put(cx, pieces_in(cx, f.rect()), ev.mods.alt),
                    Some(f) => self.click(cx, f.from, ev.mods.alt),
                    None => vec![],
                };
            }
            _ => {}
        }
        vec![]
    }

    fn busy(&self) -> bool {
        self.frame.is_some()
    }

    fn key(&mut self, _cx: &ToolContext, key: ToolKey, _mods: Mods) -> Vec<Action> {
        if key == ToolKey::Escape && self.frame.take().is_none() {
            self.step = None;
        }
        vec![]
    }

    fn claims_key(&self, cx: &ToolContext, key: ToolKey) -> bool {
        key == ToolKey::Escape && (self.frame.is_some() || self.chosen(cx.doc).is_some())
    }

    fn ends_on_escape(&self, cx: &ToolContext) -> bool {
        self.chosen(cx.doc).is_some()
    }

    fn overlays(&self, cx: &ToolContext) -> Vec<Overlay> {
        let chosen = self.chosen(cx.doc);
        let mut out = vec![];
        if let Some((step, color)) = chosen {
            let around = cx.doc.artboards.get(step).map(|a| a.rect.to_path(0.1));
            out.extend(around.map(|path| Overlay::Path { path, color, width: 1.5, dashed: true }));
        }
        let under = self.hover.into_iter().chain(self.frame.filter(|f| f.moved).into_iter().flat_map(|f| pieces_in(cx, f.rect())));
        for id in under {
            // Before there is a choice, a piece shows the colour of the step that a click on it chooses.
            let own = || steps::steps(cx.doc).find(|(i, _)| Some(*i) == steps::board_of_part(cx.doc, id)).map(|(_, s)| steps::color_of(s));
            if let (Some(color), Some(path)) = (chosen.map(|(_, c)| c).or_else(own), cx.doc.node(id).and_then(|n| n.path_data())) {
                out.push(Overlay::Path { path: path.to_bezpath(), color, width: 2.5, dashed: false });
            }
        }
        out.extend(self.frame.filter(|f| f.moved).map(|f| Overlay::Marquee(f.rect())));
        out
    }

    fn cursor(&self, _cx: &ToolContext, _p: Point, _mods: Mods) -> Cursor {
        if self.hover.is_some() { Cursor::Hand } else { Cursor::Crosshair }
    }

    /// `step`: the id of the chosen step's artboard, or null.
    fn options(&self) -> Value {
        json!({ "step": self.step })
    }

    fn check_option(&self, key: &str, value: &Value) -> Result<(), String> {
        match key {
            "step" if value.is_null() || value.as_u64().is_some_and(|n| u32::try_from(n).is_ok()) => Ok(()),
            "step" => Err("`step` must be the id of a step's artboard, or null".into()),
            _ => Err(crate::option_check::unknown(key)),
        }
    }

    fn set_option(&mut self, key: &str, value: &Value) {
        if key == "step" {
            self.step = value.as_u64().and_then(|n| u32::try_from(n).ok());
        }
    }

    fn deactivate(&mut self, _cx: &ToolContext) -> Vec<Action> {
        *self = Self::default();
        vec![]
    }

    fn history_moved(&mut self) {
        self.hover = None;
    }
}
