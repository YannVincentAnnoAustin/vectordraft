//! The Open Lines tool: opens a piece along lines that run over it from edge to edge, or lets its
//! parts overlap there. Every drag from edge to edge adds a line; the piece is shown as it will be
//! while amounts are typed. A click on a part makes it the one that stays. Enter opens the piece.

use craft_geom::Point;
use craft_geom::kurbo::{Affine, BezPath};
use schnitt_kern::spread::{self, Opening, Spread, SpreadError};
use schnitt_kern::{Piece, shape};
use serde_json::{Value, json};

use super::bridge::{Found, PT_PER_CM, to_cm, to_pt};
use super::pick::pieces_at;
use super::turn::{Catch, START_AT_EDGE, catch_on, piece_at};
use crate::{Action, Cursor, Mods, Overlay, PointerEvent, PointerKind, Tool, ToolContext, ToolKey};

pub const ID: &str = "schnittSpread";
pub const COMMAND: &str = "schnitt.spread";
/// So many lines at most lie between two that were drawn.
pub const MOST: u32 = 50;

const CUT: [u8; 3] = [0, 120, 215];
const BAD: [u8; 3] = [200, 30, 30];
/// How far a line's ends may be off the edge (cm).
const REACH: f64 = 0.05;

/// The line being drawn.
struct Drawing {
    start: Point,
    end: Point,
    snapped: bool,
    moved: bool,
    problem: Option<SpreadError>,
}

/// The piece and the lines on it (cm).
struct Work {
    found: Found,
    lines: Vec<(Point, Point)>,
    /// A place on the part that stays.
    hold: Option<Point>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Ask {
    Open,
    /// Take the last line back.
    Back,
    Clear,
}

pub struct SpreadTool {
    work: Option<Box<Work>>,
    drawing: Option<Drawing>,
    hover: Option<Catch>,
    /// How far each line opens where it was begun and where it ends (cm).
    at_start: f64,
    at_end: f64,
    /// How many lines lie evenly from the first to the last one drawn, when there are two.
    count: u32,
    round: bool,
    asked: Option<Ask>,
}

impl Default for SpreadTool {
    fn default() -> Self {
        Self { work: None, drawing: None, hover: None, at_start: 0.0, at_end: 3.0, count: 2, round: true, asked: None }
    }
}

impl SpreadTool {
    /// The lines to open: those drawn, or as many as asked for from the first of two to the second.
    fn openings(&self, work: &Work) -> Vec<Opening> {
        let outline = &work.found.piece.outline;
        let lines = match work.lines.as_slice() {
            [first, last] if self.count > 2 => spread::between(outline, *first, *last, self.count as usize, REACH),
            all => all.to_vec(),
        };
        lines.into_iter().map(|(start, end)| Opening { start, end, at_start: self.at_start, at_end: self.at_end }).collect()
    }

    fn made(&self, work: &Work) -> Result<Spread, SpreadError> {
        let bare = Piece { outline: work.found.piece.outline.clone(), inner: work.found.piece.inner.clone() };
        spread::spread(&bare, &self.openings(work), work.hold, self.round, REACH)
    }

    fn drag(&mut self, cx: &ToolContext, p: Point) {
        let (Some(work), Some(d)) = (&self.work, &mut self.drawing) else { return };
        let caught = catch_on(&work.found, p, cx);
        d.end = caught.map_or_else(|| to_cm(p), |c| c.p);
        d.snapped = caught.is_some();
        d.moved |= to_pt(d.start).distance(p) >= cx.tol(12.0);
        let line = |(start, end): (Point, Point)| Opening { start, end, at_start: 0.0, at_end: 0.0 };
        let all: Vec<Opening> = work.lines.iter().copied().chain([(d.start, d.end)]).map(line).collect();
        let bare = Piece { outline: work.found.piece.outline.clone(), inner: vec![] };
        d.problem = spread::spread(&bare, &all, None, false, REACH).err();
    }

    fn down(&mut self, cx: &ToolContext, p: Point) -> Vec<Action> {
        self.hover = None;
        let same = |work: &Work| catch_on(&work.found, p, cx).filter(|_| pieces_at(cx, p).any(|f| f.outline == work.found.outline));
        let start = match self.work.as_deref().and_then(same) {
            Some(at) => Some(at),
            None => piece_at(cx, p).map(|(found, at)| {
                if self.work.as_ref().is_none_or(|w| w.found.outline != found.outline) {
                    self.work = Some(Box::new(Work { found, lines: vec![], hold: None }));
                }
                at
            }),
        };
        if let Some(at) = start {
            self.drawing = Some(Drawing { start: at.p, end: at.p, snapped: true, moved: false, problem: None });
            return vec![];
        }
        // A click on a part of the piece makes that part stay.
        let at = to_cm(p);
        if let Some(work) = self.work.as_mut().filter(|w| !w.lines.is_empty())
            && shape::inside(&work.found.piece.outline.to_path(), at)
        {
            work.hold = Some(at);
            return vec![];
        }
        vec![Action::Status(START_AT_EDGE.into())]
    }

    fn up(&mut self, cx: &ToolContext, p: Point) -> Vec<Action> {
        self.drag(cx, p);
        let Some(d) = self.drawing.take().filter(|d| d.moved) else { return vec![] };
        if let Some(e) = d.problem {
            return vec![Action::Status(e.to_string())];
        }
        if let Some(work) = &mut self.work {
            work.lines.push((d.start, d.end));
        }
        vec![Action::Status(String::new())]
    }

    /// Open the piece in the document.
    fn open(&mut self) -> Vec<Action> {
        let Some(work) = self.work.take_if(|w| !w.lines.is_empty()) else { return vec![] };
        if let Err(e) = self.made(&work) {
            self.work = Some(work);
            return vec![Action::Status(e.to_string())];
        }
        let xy = |p: Point| [to_pt(p).x, to_pt(p).y];
        let lines: Vec<Value> = self
            .openings(&work)
            .iter()
            .map(|o| json!({ "start": xy(o.start), "end": xy(o.end), "atStart": o.at_start, "atEnd": o.at_end }))
            .collect();
        let p = json!({ "id": work.found.outline.0, "lines": lines, "hold": work.hold.map(xy), "round": self.round });
        vec![Action::Exec(COMMAND.into(), p)]
    }
}

fn on_page(path: &BezPath) -> BezPath {
    Affine::scale(PT_PER_CM) * path.clone()
}

impl Tool for SpreadTool {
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
                vec![]
            }
            PointerKind::Down => self.down(cx, ev.pos),
            PointerKind::Drag => {
                self.drag(cx, ev.pos);
                vec![]
            }
            PointerKind::Up => self.up(cx, ev.pos),
            PointerKind::DoubleClick | PointerKind::TripleClick => vec![],
        }
    }

    fn key(&mut self, _cx: &ToolContext, key: ToolKey, _mods: Mods) -> Vec<Action> {
        match key {
            ToolKey::Escape => {
                if self.drawing.take().is_none() {
                    self.work = None;
                }
                vec![]
            }
            ToolKey::Enter => self.open(),
            _ => vec![],
        }
    }

    fn claims_key(&self, _cx: &ToolContext, key: ToolKey) -> bool {
        matches!(key, ToolKey::Escape | ToolKey::Enter) && (self.work.as_ref().is_some_and(|w| !w.lines.is_empty()) || self.drawing.is_some())
    }

    fn ends_on_escape(&self, _cx: &ToolContext) -> bool {
        self.work.as_ref().is_some_and(|w| !w.lines.is_empty()) || self.drawing.is_some()
    }

    fn overlays(&self, _cx: &ToolContext) -> Vec<Overlay> {
        let anchor = |c: Point, filled, color| Overlay::Anchor { p: to_pt(c), color, filled, size: 7.0 };
        let line = |a: Point, b: Point, color, dashed| Overlay::Path { path: super::turn::line(to_pt(a), to_pt(b)), color, width: 2.0, dashed };
        let mut out = vec![];
        if let Some(work) = self.work.as_ref().filter(|w| !w.lines.is_empty()) {
            for o in self.openings(work) {
                out.push(line(o.start, o.end, CUT, true));
            }
            match self.made(work) {
                Ok(made) => {
                    out.push(Overlay::Path { path: on_page(&made.outline.to_path()), color: CUT, width: 2.0, dashed: false });
                    for (a, b) in &work.lines {
                        out.push(anchor(*a, true, CUT));
                        out.push(anchor(*b, false, CUT));
                    }
                }
                Err(e) => {
                    let at = work.lines.last().map_or(Point::ZERO, |l| to_pt(l.1));
                    out.push(Overlay::Label { p: at, text: e.to_string(), color: BAD });
                }
            }
        }
        if let Some(d) = self.drawing.as_ref().filter(|d| d.moved) {
            let color = if d.problem.is_some() { BAD } else { CUT };
            out.push(line(d.start, d.end, color, d.problem.is_some()));
            out.push(anchor(d.start, true, CUT));
            if d.snapped {
                out.push(anchor(d.end, true, color));
            }
        } else if let Some(c) = self.hover {
            out.push(anchor(c.p, c.corner, CUT));
        }
        out
    }

    fn cursor(&self, _cx: &ToolContext, _p: Point, _mods: Mods) -> Cursor {
        Cursor::Crosshair
    }

    /// `atStart`, `atEnd`: how far each line opens where it was begun and where it ends (cm, less
    /// than 0 overlaps); `count`: lines from the first of two drawn to the second; `round`: the edge
    /// runs across the gaps as a curve; `lines`: how many are drawn. `do`: "open", "back", "clear".
    fn options(&self) -> Value {
        let lines = self.work.as_ref().map_or(0, |w| w.lines.len());
        json!({ "atStart": self.at_start, "atEnd": self.at_end, "count": self.count, "round": self.round, "lines": lines })
    }

    fn check_option(&self, key: &str, value: &Value) -> Result<(), String> {
        match key {
            "atStart" | "atEnd" => crate::option_check::number(key, value, -1_000.0, 1_000.0),
            "count" => crate::option_check::number(key, value, 2.0, f64::from(MOST)),
            "round" if value.is_boolean() => Ok(()),
            "round" => Err("`round` must be true or false".into()),
            "do" if ask(value).is_some() => Ok(()),
            "do" => Err("`do` must be \"open\", \"back\" or \"clear\"".into()),
            _ => Err(crate::option_check::unknown(key)),
        }
    }

    fn set_option(&mut self, key: &str, value: &Value) {
        match (key, value.as_f64()) {
            ("atStart", Some(v)) => self.at_start = v.clamp(-1_000.0, 1_000.0),
            ("atEnd", Some(v)) => self.at_end = v.clamp(-1_000.0, 1_000.0),
            ("count", Some(v)) => self.count = v.round().clamp(2.0, f64::from(MOST)) as u32,
            ("round", _) => self.round = value.as_bool().unwrap_or(self.round),
            ("do", _) => self.asked = ask(value),
            _ => {}
        }
    }

    fn options_set(&mut self, _cx: &ToolContext) -> Vec<Action> {
        match self.asked.take() {
            Some(Ask::Open) => return self.open(),
            Some(Ask::Back) => {
                if let Some(work) = &mut self.work {
                    work.lines.pop();
                }
            }
            Some(Ask::Clear) => self.work = None,
            None => {}
        }
        vec![]
    }

    fn deactivate(&mut self, _cx: &ToolContext) -> Vec<Action> {
        (self.work, self.drawing, self.hover, self.asked) = (None, None, None, None);
        vec![]
    }

    /// The piece may be another one now.
    fn history_moved(&mut self) {
        (self.work, self.drawing) = (None, None);
    }
}

fn ask(value: &Value) -> Option<Ask> {
    Some(match value.as_str()? {
        "open" => Ask::Open,
        "back" => Ask::Back,
        "clear" => Ask::Clear,
        _ => return None,
    })
}
