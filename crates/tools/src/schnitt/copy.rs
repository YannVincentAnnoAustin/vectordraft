//! The Copy Out tool: takes areas that the lines of a draft enclose and copies them out as one
//! piece, with or without the lines on them. The draft itself stays as it is.
//!
//! A click takes an area or puts it back, a drag takes every area it crosses, and Enter copies.

use std::cell::RefCell;
use std::sync::Arc;

use craft_geom::Point;
use craft_geom::kurbo::Affine;
use schnitt_kern::Line;
use schnitt_kern::areas::Areas;
use serde_json::{Value, json};
use vectorcraft_doc::{Document, NodeId, NodeKind};

use super::bridge::{self, PT_PER_CM, to_cm};
use crate::{Action, Cursor, Mods, Overlay, PointerEvent, PointerKind, Tool, ToolContext, ToolKey};

pub const ID: &str = "schnittCopy";
pub const COMMAND: &str = "schnitt.copyOut";

const HOVER: [u8; 3] = [0, 120, 215];
const TAKEN: [u8; 3] = [230, 90, 20];
pub const NO_AREA: &str = "The lines do not enclose an area here";

/// The lines of the draft that `at` is on: every visible path of its artboard, locked ones too, in
/// centimetres, each with the path it is of. Cutting lines, marks and guides
/// are no lines of a draft.
pub fn draft_lines(doc: &Document, isolation: Option<NodeId>, at: Option<Point>) -> Vec<(NodeId, Line)> {
    let board = at.and_then(|p| doc.artboards.iter().rev().find(|a| a.rect.contains(p))).map(|a| a.rect);
    let root = crate::ordinary_isolation(doc, isolation);
    let mut out = vec![];
    doc.walk(|n| {
        let NodeKind::Path { path, guide: false, clipping: false, .. } = &n.kind else { return };
        let on_board = board.is_none_or(|b| path.control_bounds().is_some_and(|r| b.x0 <= r.x1 && r.x0 <= b.x1 && b.y0 <= r.y1 && r.y0 <= b.y1));
        if on_board && !bridge::is_cutting_line(n) && !bridge::is_mark(n) && doc.is_visible(n.id) && crate::in_isolation(doc, root, n.id) {
            out.extend(path.subpaths.iter().map(|sp| (n.id, bridge::line_of(sp))));
        }
    });
    out
}

/// The areas of the draft under the pointer, kept while the document stays as it is.
struct Known {
    revision: (u64, u64),
    board: Option<usize>,
    areas: Option<Arc<Areas>>,
}

#[derive(Default)]
pub struct CopyTool {
    known: RefCell<Option<Known>>,
    hover: Option<Point>,
    /// A place in each area taken (pt), and the draft they are on.
    taken: Vec<Point>,
    /// The button is held to take areas.
    dragging: bool,
    without_lines: bool,
    asked: Vec<bool>,
}

fn board_at(doc: &Document, p: Point) -> Option<usize> {
    doc.artboards.iter().rposition(|a| a.rect.contains(p))
}

impl CopyTool {
    fn areas(&self, cx: &ToolContext, p: Point) -> Option<Arc<Areas>> {
        let board = board_at(cx.doc, p);
        let mut known = self.known.borrow_mut();
        let fresh = known.as_ref().filter(|k| k.revision == cx.revision && k.board == board).is_none();
        if fresh {
            let lines: Vec<Line> = draft_lines(cx.doc, cx.isolation, Some(p)).into_iter().map(|(_, l)| l).collect();
            *known = Some(Known { revision: cx.revision, board, areas: Areas::of(&lines).ok().map(Arc::new) });
        }
        known.as_ref().and_then(|k| k.areas.clone())
    }

    fn area_at(&self, cx: &ToolContext, p: Point) -> Option<(Arc<Areas>, usize)> {
        let areas = self.areas(cx, p)?;
        let i = areas.at(to_cm(p))?;
        Some((areas, i))
    }

    /// Which of the places taken lies in the area at `p`.
    fn taken_at(&self, cx: &ToolContext, p: Point) -> Option<usize> {
        let (areas, i) = self.area_at(cx, p)?;
        self.taken.iter().position(|q| areas.at(to_cm(*q)) == Some(i))
    }

    fn take(&mut self, cx: &ToolContext, p: Point) {
        // The areas of another artboard's draft don't make one piece with these.
        if self.taken.first().is_some_and(|q| board_at(cx.doc, *q) != board_at(cx.doc, p)) {
            self.taken.clear();
        }
        self.taken.push(p);
    }

    fn copy(&mut self) -> Vec<Action> {
        if self.taken.is_empty() {
            return vec![];
        }
        let points: Vec<[f64; 2]> = std::mem::take(&mut self.taken).iter().map(|p| [p.x, p.y]).collect();
        vec![Action::Exec(COMMAND.into(), json!({ "points": points, "lines": !self.without_lines }))]
    }
}

impl Tool for CopyTool {
    fn id(&self) -> &'static str {
        ID
    }

    fn pointer(&mut self, cx: &ToolContext, ev: &PointerEvent) -> Vec<Action> {
        if !ev.pos.is_finite() {
            return vec![];
        }
        self.hover = Some(ev.pos);
        match ev.kind {
            PointerKind::Down => {
                // A drag may begin beside the draft.
                self.dragging = true;
                if self.area_at(cx, ev.pos).is_none() {
                    return vec![Action::Status(NO_AREA.into())];
                }
                match self.taken_at(cx, ev.pos) {
                    Some(i) => {
                        self.taken.remove(i);
                        self.dragging = false;
                    }
                    None => self.take(cx, ev.pos),
                }
                vec![Action::Status(String::new())]
            }
            PointerKind::Drag => {
                if self.dragging && self.area_at(cx, ev.pos).is_some() && self.taken_at(cx, ev.pos).is_none() {
                    self.take(cx, ev.pos);
                }
                vec![]
            }
            PointerKind::Up => {
                self.dragging = false;
                vec![]
            }
            _ => vec![],
        }
    }

    fn key(&mut self, _cx: &ToolContext, key: ToolKey, _mods: Mods) -> Vec<Action> {
        match key {
            ToolKey::Enter => self.copy(),
            ToolKey::Escape => {
                self.taken.clear();
                vec![]
            }
            _ => vec![],
        }
    }

    fn claims_key(&self, _cx: &ToolContext, key: ToolKey) -> bool {
        !self.taken.is_empty() && matches!(key, ToolKey::Enter | ToolKey::Escape)
    }

    fn ends_on_escape(&self, _cx: &ToolContext) -> bool {
        !self.taken.is_empty()
    }

    fn overlays(&self, cx: &ToolContext) -> Vec<Overlay> {
        let outline = |p: Point, color, width| {
            let (areas, i) = self.area_at(cx, p)?;
            let path = Affine::scale(PT_PER_CM) * areas.path(i)?.clone();
            Some(Overlay::Path { path, color, width, dashed: false })
        };
        let hover = self.hover.and_then(|p| outline(p, HOVER, 1.5));
        hover.into_iter().chain(self.taken.iter().filter_map(|p| outline(*p, TAKEN, 2.5))).collect()
    }

    fn cursor(&self, _cx: &ToolContext, _p: Point, _mods: Mods) -> Cursor {
        Cursor::Crosshair
    }

    /// `lines`: the lines on the areas come along; `do`: `copy` or `clear`.
    fn options(&self) -> Value {
        json!({ "lines": !self.without_lines, "areas": self.taken.len() })
    }

    fn check_option(&self, key: &str, value: &Value) -> Result<(), String> {
        match key {
            "lines" if value.is_boolean() => Ok(()),
            "lines" => Err("`lines` must be true or false".into()),
            "do" if matches!(value.as_str(), Some("copy" | "clear")) => Ok(()),
            "do" => Err("`do` must be \"copy\" or \"clear\"".into()),
            _ => Err(crate::option_check::unknown(key)),
        }
    }

    fn set_option(&mut self, key: &str, value: &Value) {
        match (key, value.as_str(), value.as_bool()) {
            ("lines", _, Some(lines)) => self.without_lines = !lines,
            ("do", Some(what), _) => self.asked.push(what == "copy"),
            _ => {}
        }
    }

    fn options_set(&mut self, _cx: &ToolContext) -> Vec<Action> {
        let mut out = vec![];
        for copy in std::mem::take(&mut self.asked) {
            if copy {
                out.extend(self.copy());
            } else {
                self.taken.clear();
            }
        }
        out
    }

    fn deactivate(&mut self, _cx: &ToolContext) -> Vec<Action> {
        self.hover = None;
        self.taken.clear();
        vec![]
    }
}
