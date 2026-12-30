//! The Copy Out tool: takes whole pieces out of a loose draft, or single areas that its lines
//! enclose, and copies them onto the next step's artboard, with or without the lines on them. The
//! draft itself stays as it is.
//!
//! A piece is picked by its lines ([`lines`]): a click takes the first one, the right button each of the
//! others, and the next click copies. Or whole pieces are taken: a click takes one or puts it back, with
//! Alt a single area; a drag takes all it crosses, and Enter copies. The areas together make one piece.

pub mod lines;

use std::cell::RefCell;
use std::sync::Arc;

use craft_geom::Point;
use craft_geom::kurbo::{Affine, BezPath};
use schnitt_kern::Line;
use schnitt_kern::areas::Areas;
use serde_json::{Value, json};
use vectorcraft_doc::{Document, NodeId, NodeKind};

use super::bridge::{self, PT_PER_CM, to_cm};
use super::draft::{Draft, DraftPiece, board_at, copyable_at};
use super::steps;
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
    let index = at.and_then(|p| board_at(doc, p));
    let board = index.and_then(|i| doc.artboards.get(i)).map(|a| a.rect);
    // What has noted its step is only on that one, wherever it lies.
    let elsewhere: Vec<NodeId> =
        steps::objects(doc).into_iter().filter(|n| steps::noted(doc, n).is_some_and(|i| at.is_some() && Some(i) != index)).map(|n| n.id).collect();
    let there = |id: NodeId| elsewhere.is_empty() || steps::object_of(doc, id).is_none_or(|n| !elsewhere.contains(&n.id));
    let root = crate::ordinary_isolation(doc, isolation);
    let mut out = vec![];
    doc.walk(|n| {
        let NodeKind::Path { path, guide: false, clipping: false, .. } = &n.kind else { return };
        let on_board = board.is_none_or(|b| path.control_bounds().is_some_and(|r| b.x0 <= r.x1 && r.x0 <= b.x1 && b.y0 <= r.y1 && r.y0 <= b.y1));
        if on_board
            && there(n.id)
            && !n.is_former_shape()
            && !bridge::is_cutting_line(n)
            && !bridge::is_mark(n)
            && doc.is_visible(n.id)
            && crate::in_isolation(doc, root, n.id)
        {
            out.extend(path.subpaths.iter().map(|sp| (n.id, bridge::line_in(n, sp))));
        }
    });
    out
}

/// The draft under the pointer and its single areas, kept while the document stays as it is.
struct Known {
    revision: (u64, u64),
    board: Option<usize>,
    areas: Option<Option<Arc<Areas>>>,
    draft: Option<Arc<Draft>>,
}

/// A place taken (pt): the whole piece there, or only the area.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    p: Point,
    whole: bool,
}

/// What a place is on: the number of the piece or of the area.
#[derive(Clone)]
enum Target {
    Piece(Arc<Draft>, usize),
    Area(Arc<Areas>, usize),
}

impl Target {
    fn is(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Piece(_, a), Self::Piece(_, b)) | (Self::Area(_, a), Self::Area(_, b)) => a == b,
            _ => false,
        }
    }

    /// Its outline on the page (pt).
    fn path(&self) -> Option<BezPath> {
        match self {
            Self::Piece(draft, i) => draft.pieces.get(*i).map(DraftPiece::path),
            Self::Area(areas, i) => areas.path(*i).map(|p| Affine::scale(PT_PER_CM) * p.clone()),
        }
    }
}

/// What `pick` can be: a piece is picked by its lines, or taken as a whole.
pub const BY: [&str; 2] = ["lines", "whole"];

#[derive(Default)]
pub struct CopyTool {
    /// Whole pieces are taken, not lines.
    whole: bool,
    picks: lines::Picks,
    known: RefCell<Option<Known>>,
    hover: Option<Place>,
    /// A place in each piece or area taken, and the draft they are on.
    taken: Vec<Place>,
    /// The button is held to take pieces, or areas when it was pressed with Alt.
    dragging: Option<bool>,
    without_lines: bool,
    asked: Vec<bool>,
}

impl CopyTool {
    fn target(&self, cx: &ToolContext, at: Place) -> Option<Target> {
        let board = board_at(cx.doc, at.p);
        let mut known = self.known.borrow_mut();
        if known.as_ref().is_none_or(|k| k.revision != cx.revision || k.board != board) {
            *known = Some(Known { revision: cx.revision, board, areas: None, draft: None });
        }
        let known = known.as_mut()?;
        if at.whole {
            let draft = known.draft.get_or_insert_with(|| Arc::new(copyable_at(cx.doc, cx.isolation, at.p)));
            return draft.piece_at(at.p, 0.0).map(|i| Target::Piece(draft.clone(), i));
        }
        let find = || {
            let lines: Vec<Line> = draft_lines(cx.doc, cx.isolation, Some(at.p)).into_iter().map(|(_, l)| l).collect();
            Areas::of(&lines).ok().map(Arc::new)
        };
        let areas = known.areas.get_or_insert_with(find).clone()?;
        let i = areas.at(to_cm(at.p))?;
        Some(Target::Area(areas, i))
    }

    /// Which of the places taken is on the same piece or area as `at`.
    fn taken_at(&self, cx: &ToolContext, at: Place) -> Option<usize> {
        let target = self.target(cx, at)?;
        self.taken.iter().position(|q| self.target(cx, *q).is_some_and(|t| t.is(&target)))
    }

    fn take(&mut self, cx: &ToolContext, at: Place) {
        // What is on another artboard's draft doesn't go with this.
        if self.taken.first().is_some_and(|q| board_at(cx.doc, q.p) != board_at(cx.doc, at.p)) {
            self.taken.clear();
        }
        self.taken.push(at);
    }

    fn clear(&mut self) {
        self.taken.clear();
        self.picks.clear();
    }

    /// How many lines, pieces or areas are chosen.
    fn chosen(&self) -> usize {
        if self.whole { self.taken.len() } else { self.picks.len() }
    }

    fn copy(&mut self, cx: &ToolContext) -> Vec<Action> {
        if !self.whole {
            return self.picks.copy(cx, !self.without_lines);
        }
        if self.taken.is_empty() {
            return vec![];
        }
        let taken = std::mem::take(&mut self.taken);
        let points = |whole: bool| taken.iter().filter(|q| q.whole == whole).map(|q| [q.p.x, q.p.y]).collect::<Vec<_>>();
        vec![Action::Exec(COMMAND.into(), json!({ "whole": points(true), "points": points(false), "lines": !self.without_lines }))]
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
        if !self.whole {
            return self.picks.pointer(cx, ev.kind, ev.pos, !self.without_lines);
        }
        let at = Place { p: ev.pos, whole: !self.dragging.unwrap_or(ev.mods.alt) };
        self.hover = Some(at);
        match ev.kind {
            PointerKind::Down => {
                // A drag may begin beside the draft.
                self.dragging = Some(!at.whole);
                if self.target(cx, at).is_none() {
                    return vec![Action::Status(NO_AREA.into())];
                }
                match self.taken_at(cx, at) {
                    Some(i) => {
                        self.taken.remove(i);
                        self.dragging = None;
                    }
                    None => self.take(cx, at),
                }
                vec![Action::Status(String::new())]
            }
            PointerKind::Drag => {
                if self.dragging.is_some() && self.target(cx, at).is_some() && self.taken_at(cx, at).is_none() {
                    self.take(cx, at);
                }
                vec![]
            }
            PointerKind::Up => {
                self.dragging = None;
                vec![]
            }
            _ => vec![],
        }
    }

    /// The right button picks lines; for whole pieces it opens the canvas menu as usual.
    fn secondary(&mut self, cx: &ToolContext, at: Point, _mods: Mods) -> Option<Vec<Action>> {
        (!self.whole).then(|| self.picks.secondary(cx, at))
    }

    fn key(&mut self, cx: &ToolContext, key: ToolKey, _mods: Mods) -> Vec<Action> {
        match key {
            ToolKey::Enter => self.copy(cx),
            ToolKey::Escape => {
                self.clear();
                // What was said about the choice is over, too.
                vec![Action::Status(String::new())]
            }
            _ => vec![],
        }
    }

    fn claims_key(&self, _cx: &ToolContext, key: ToolKey) -> bool {
        self.chosen() > 0 && matches!(key, ToolKey::Enter | ToolKey::Escape)
    }

    fn ends_on_escape(&self, _cx: &ToolContext) -> bool {
        self.chosen() > 0
    }

    fn overlays(&self, cx: &ToolContext) -> Vec<Overlay> {
        if !self.whole {
            return self.picks.overlays(cx);
        }
        let outline = |at: Place, color, width| {
            let path = self.target(cx, at)?.path()?;
            Some(Overlay::Path { path, color, width, dashed: false })
        };
        let hover = self.hover.and_then(|at| outline(at, HOVER, 1.5));
        hover.into_iter().chain(self.taken.iter().filter_map(|p| outline(*p, TAKEN, 2.5))).collect()
    }

    fn cursor(&self, _cx: &ToolContext, _p: Point, _mods: Mods) -> Cursor {
        Cursor::Crosshair
    }

    /// `pick`: one of [`BY`]; `lines`: the lines on the pieces come along; `do`: `copy` or `clear`.
    /// `picked` and `areas` count the lines and the pieces or areas chosen.
    fn options(&self) -> Value {
        let pick = if self.whole { BY[1] } else { BY[0] };
        json!({ "pick": pick, "lines": !self.without_lines, "picked": self.picks.len(), "areas": self.taken.len() })
    }

    fn check_option(&self, key: &str, value: &Value) -> Result<(), String> {
        match key {
            "pick" => crate::option_check::one_of(key, value, &BY),
            "lines" if value.is_boolean() => Ok(()),
            "lines" => Err("`lines` must be true or false".into()),
            "do" if matches!(value.as_str(), Some("copy" | "clear")) => Ok(()),
            "do" => Err("`do` must be \"copy\" or \"clear\"".into()),
            _ => Err(crate::option_check::unknown(key)),
        }
    }

    fn set_option(&mut self, key: &str, value: &Value) {
        match (key, value.as_str(), value.as_bool()) {
            ("pick", Some(by), _) if BY.contains(&by) => {
                let whole = by == BY[1];
                if whole != self.whole {
                    self.clear();
                    self.whole = whole;
                }
            }
            ("lines", _, Some(lines)) => self.without_lines = !lines,
            ("do", Some(what), _) => self.asked.push(what == "copy"),
            _ => {}
        }
    }

    fn options_set(&mut self, cx: &ToolContext) -> Vec<Action> {
        let mut out = vec![];
        for copy in std::mem::take(&mut self.asked) {
            if copy {
                out.extend(self.copy(cx));
            } else {
                self.clear();
            }
        }
        out
    }

    fn deactivate(&mut self, _cx: &ToolContext) -> Vec<Action> {
        self.hover = None;
        self.taken.clear();
        self.picks.leave();
        vec![]
    }
}
