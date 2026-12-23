//! The Divide Piece tool: divides a piece in two along a line. A drag from edge to edge divides it
//! straight; a click on a line drawn over the piece from edge to edge divides it along that line.

use craft_geom::Point;
use craft_geom::kurbo::{Affine, BezPath};
use schnitt_kern::split::{self, SplitError};
use schnitt_kern::{Line, Piece};
use serde_json::{Value, json};
use vectorcraft_doc::NodeId;

use super::bridge::{self, Found, PT_PER_CM, to_cm, to_pt};
use super::pick::pieces_at;
use super::turn::{Catch, START_AT_EDGE, catch_on, piece_at};
use crate::{Action, Cursor, Mods, Overlay, PointerEvent, PointerKind, Tool, ToolContext, ToolKey};

pub const ID: &str = "schnittSplit";
pub const COMMAND: &str = "schnitt.split";

const CUT: [u8; 3] = [0, 120, 215];
const BAD: [u8; 3] = [200, 30, 30];
/// How near the pointer must be to a drawn line, and how far its ends may be off the edge (screen pixels).
const LINE_REACH: f64 = 6.0;
/// How far the ends of a drawn line may be off the edge (pt).
const END_REACH: f64 = 3.0;

struct Drawing {
    found: Found,
    start: Point,
    end: Point,
    snapped: bool,
    problem: Option<SplitError>,
    moved: bool,
}

/// A drawn line that divides a piece.
struct Drawn {
    outline: NodeId,
    line: NodeId,
    path: BezPath,
}

pub struct SplitTool {
    drawing: Option<Box<Drawing>>,
    hover: Option<Catch>,
    drawn: Option<Drawn>,
    /// Where the button went down.
    pressed: Option<Point>,
    /// How far the smaller part moves away (cm).
    gap: f64,
}

impl Default for SplitTool {
    fn default() -> Self {
        Self { drawing: None, hover: None, drawn: None, pressed: None, gap: 2.0 }
    }
}

/// The line under the pointer that runs over a piece from edge to edge.
fn drawn_at(cx: &ToolContext, p: Point) -> Option<Drawn> {
    let at = to_cm(p);
    let reach = cx.tol(LINE_REACH) / PT_PER_CM;
    let mut open: Vec<(f64, NodeId, Line)> = vec![];
    let editable = cx.doc.editable();
    let root = crate::ordinary_isolation(cx.doc, cx.isolation);
    cx.doc.walk(|n| {
        let vectorcraft_doc::NodeKind::Path { path, guide: false, clipping: false, .. } = &n.kind else { return };
        let [only] = path.subpaths.as_slice() else { return };
        let near = path.control_bounds().is_some_and(|b| b.inflate(cx.tol(LINE_REACH), cx.tol(LINE_REACH)).contains(p));
        if only.closed || !near {
            return;
        }
        let line = bridge::line_of(only);
        if let Some(d) = line.nearest(at).map(|q| q.distance).filter(|d| *d <= reach)
            && editable(n.id)
            && crate::in_isolation(cx.doc, root, n.id)
        {
            open.push((d, n.id, line));
        }
    });
    open.sort_by(|a, b| a.0.total_cmp(&b.0));
    let divides = |line: &Line, f: &Found| {
        let line = split::trimmed(&f.piece.outline, line, END_REACH / PT_PER_CM)?;
        divided(f, &line).is_ok().then_some(line)
    };
    let pieces: Vec<Found> = if open.is_empty() { vec![] } else { pieces_at(cx, p).collect() };
    open.iter().find_map(|(_, id, line)| {
        pieces.iter().find_map(|f| {
            let path = divides(line, f)?.to_path();
            Some(Drawn { outline: f.outline, line: *id, path: Affine::scale(PT_PER_CM) * path })
        })
    })
}

/// Would `line` divide the piece?
fn divided(found: &Found, line: &Line) -> Result<(), SplitError> {
    let bare = Piece { outline: found.piece.outline.clone(), inner: vec![] };
    split::split(&bare, line, END_REACH / PT_PER_CM).map(|_| ())
}

impl SplitTool {
    fn drag(&mut self, cx: &ToolContext, p: Point) {
        let Some(d) = &mut self.drawing else { return };
        let caught = catch_on(&d.found, p, cx);
        d.end = caught.map_or_else(|| to_cm(p), |c| c.p);
        d.snapped = caught.is_some();
        d.moved |= to_pt(d.start).distance(p) >= cx.tol(12.0);
        d.problem = divided(&d.found, &Line::polyline([d.start, d.end])).err();
    }

    fn release(&mut self, cx: &ToolContext, p: Point) -> Vec<Action> {
        self.drag(cx, p);
        let drawing = self.drawing.take().filter(|d| d.moved);
        if let Some(d) = drawing {
            if let Some(e) = d.problem {
                return vec![Action::Status(e.to_string())];
            }
            let (a, b) = (to_pt(d.start), to_pt(d.end));
            let p = json!({ "id": d.found.outline.0, "start": [a.x, a.y], "end": [b.x, b.y], "gap": self.gap });
            return vec![Action::Exec(COMMAND.into(), p)];
        }
        // Drawn on from a line inside the piece: that is no click on this line.
        let away = self.pressed.take().is_some_and(|q| q.distance(p) >= cx.tol(12.0));
        match self.drawn.take() {
            Some(_) if away => vec![Action::Status(START_AT_EDGE.into())],
            Some(d) => vec![Action::Exec(COMMAND.into(), json!({ "id": d.outline.0, "line": d.line.0, "gap": self.gap, "reach": END_REACH }))],
            None => vec![],
        }
    }
}

impl Tool for SplitTool {
    fn id(&self) -> &'static str {
        ID
    }

    fn busy(&self) -> bool {
        self.drawing.is_some()
    }

    fn pointer(&mut self, cx: &ToolContext, ev: &PointerEvent) -> Vec<Action> {
        if !ev.pos.is_finite() {
            return vec![];
        }
        match ev.kind {
            PointerKind::Move => {
                self.hover = piece_at(cx, ev.pos).map(|(_, c)| c);
                self.drawn = drawn_at(cx, ev.pos);
                vec![]
            }
            PointerKind::Down => {
                self.pressed = Some(ev.pos);
                self.drawn = drawn_at(cx, ev.pos);
                self.drawing = piece_at(cx, ev.pos)
                    .map(|(found, at)| Box::new(Drawing { found, start: at.p, end: at.p, snapped: true, problem: None, moved: false }));
                self.hover = None;
                if self.drawing.is_none() && self.drawn.is_none() { vec![Action::Status(START_AT_EDGE.into())] } else { vec![] }
            }
            PointerKind::Drag => {
                self.drag(cx, ev.pos);
                vec![]
            }
            PointerKind::Up => self.release(cx, ev.pos),
            PointerKind::DoubleClick | PointerKind::TripleClick => vec![],
        }
    }

    fn key(&mut self, _cx: &ToolContext, key: ToolKey, _mods: Mods) -> Vec<Action> {
        if key == ToolKey::Escape {
            self.drawing = None;
            self.drawn = None;
        }
        vec![]
    }

    fn overlays(&self, _cx: &ToolContext) -> Vec<Overlay> {
        let anchor = |c: Point, filled, color| Overlay::Anchor { p: to_pt(c), color, filled, size: 7.0 };
        if let Some(d) = self.drawing.as_ref().filter(|d| d.moved) {
            let color = if d.problem.is_some() { BAD } else { CUT };
            let mut out = vec![
                Overlay::Path { path: super::turn::line(to_pt(d.start), to_pt(d.end)), color, width: 2.0, dashed: d.problem.is_some() },
                anchor(d.start, true, CUT),
            ];
            if d.snapped {
                out.push(anchor(d.end, true, color));
            }
            return out;
        }
        if let Some(d) = &self.drawn {
            return vec![Overlay::Path { path: d.path.clone(), color: CUT, width: 2.5, dashed: false }];
        }
        self.hover.map(|c| anchor(c.p, c.corner, CUT)).into_iter().collect()
    }

    fn cursor(&self, _cx: &ToolContext, _p: Point, _mods: Mods) -> Cursor {
        if self.drawn.is_some() && self.drawing.as_ref().is_none_or(|d| !d.moved) { Cursor::Hand } else { Cursor::Crosshair }
    }

    /// `gap`: how far the smaller part moves away (cm).
    fn options(&self) -> Value {
        json!({ "gap": self.gap })
    }

    fn check_option(&self, key: &str, value: &Value) -> Result<(), String> {
        match key {
            "gap" => crate::option_check::number(key, value, 0.0, 1_000.0),
            _ => Err(crate::option_check::unknown(key)),
        }
    }

    fn set_option(&mut self, key: &str, value: &Value) {
        if let ("gap", Some(v)) = (key, value.as_f64()) {
            self.gap = v;
        }
    }

    fn deactivate(&mut self, _cx: &ToolContext) -> Vec<Action> {
        *self = Self { gap: self.gap, ..Self::default() };
        vec![]
    }

    fn history_moved(&mut self) {
        self.drawing = None;
        self.drawn = None;
    }
}
