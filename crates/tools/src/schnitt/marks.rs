//! The Marks tool: notches on seams, the grain line and the label. A click on a seam sets a notch, a click on
//! one takes it away. For the grain line a click sets it lengthwise, a drag gives its direction.
//! The label is written where the click is, in place of the one the piece has.

use craft_geom::kurbo::{Affine, BezPath};
use craft_geom::{Point, Vec2};
use schnitt_kern::measure::seams;
use schnitt_kern::{Line, marks};
use serde_json::{Value, json};
use vectorcraft_doc::NodeId;

use super::bridge::{self, Found, PT_PER_CM, to_cm};
use super::pick::{pieces_at, place_on, seam_at};
use crate::{Action, Cursor, Mods, Overlay, PointerEvent, PointerKind, Tool, ToolContext, ToolKey};

pub const ID: &str = "schnittMarks";
pub const COMMAND: &str = "schnitt.mark";
pub const LABEL_COMMAND: &str = "schnitt.label";

const COLOR: [u8; 3] = [0, 120, 215];
const AWAY: [u8; 3] = [200, 30, 30];
/// A press that moves farther gives the grain line's direction (screen pixels).
const DRAG: f64 = 12.0;
/// How near a click must be to a notch to take it away (screen pixels).
const NEAR: f64 = 6.0;
pub const NO_SEAM: &str = "Click a seam of a piece";
pub const NO_PIECE: &str = "Click inside a piece";
pub const NO_TEXT: &str = "Type the label first";
/// The kinds of marks, as the option `kind` names them.
const KINDS: [&str; 3] = ["notch", "grain", "label"];

/// What a click would do.
struct Would {
    path: BezPath,
    /// The notch that goes.
    away: bool,
    params: Value,
    /// How far a notch is from the seam's end, and where that is written.
    distance: Option<(Point, f64)>,
}

pub struct MarkTool {
    /// One of [`KINDS`].
    kind: &'static str,
    /// The text of the label.
    text: String,
    /// Notches lie so far from the seam's end near the click (cm); 0 puts them where the click is.
    distance: f64,
    would: Option<Would>,
    from: Option<Point>,
}

fn on_page(line: &Line) -> BezPath {
    Affine::scale(PT_PER_CM) * line.to_path()
}

fn cutting_line(cx: &ToolContext, f: &Found) -> Option<Line> {
    f.cutting.and_then(|id| cx.doc.node(id)).and_then(|n| n.path_data()).and_then(|p| p.subpaths.first()).map(bridge::line_of)
}

/// The notch at `p`, and the line it is.
fn notch_at(cx: &ToolContext, p: Point) -> Option<(NodeId, Line)> {
    let reach = cx.tol(NEAR);
    let near = |f: Found| {
        f.others.into_iter().find_map(|(id, _)| {
            let n = cx.doc.node(id).filter(|n| bridge::is_notch(n))?;
            let line = bridge::line_of(n.path_data()?.subpaths.first()?);
            (line.nearest(to_cm(p))?.distance * PT_PER_CM <= reach).then_some((id, line))
        })
    };
    // A notch lies beside its piece, on the allowance.
    bridge::outlines(cx.doc, cx.isolation).into_iter().filter_map(|id| bridge::piece_of(cx.doc, id)).find_map(near)
}

impl Default for MarkTool {
    fn default() -> Self {
        Self { kind: KINDS[0], text: String::new(), distance: 0.0, would: None, from: None }
    }
}

impl MarkTool {
    /// Write the label on the piece at `p`.
    fn label(&self, cx: &ToolContext, p: Point) -> Vec<Action> {
        if self.text.trim().is_empty() {
            return vec![Action::Status(NO_TEXT.into())];
        }
        let inside = |f: &Found| schnitt_kern::shape::inside(&f.piece.outline.to_path(), to_cm(p));
        match pieces_at(cx, p).find(inside) {
            Some(f) => vec![Action::Exec(LABEL_COMMAND.into(), json!({ "id": f.outline.0, "at": [p.x, p.y], "text": self.text }))],
            None => vec![Action::Status(NO_PIECE.into())],
        }
    }

    fn look(&self, cx: &ToolContext, p: Point) -> Option<Would> {
        if self.kind == "grain" {
            let from = self.from.unwrap_or(p);
            let along = if from.distance(p) >= cx.tol(DRAG) { p - from } else { Vec2::new(0.0, 1.0) };
            return pieces_at(cx, from).find_map(|f| {
                let line = marks::grain(&f.piece.outline, to_cm(from), along)?;
                let params = json!({ "id": f.outline.0, "kind": "grain", "at": [from.x, from.y], "along": [along.x, along.y] });
                Some(Would { path: on_page(&line), away: false, params, distance: None })
            });
        }
        if let Some((id, line)) = notch_at(cx, p) {
            return Some(Would { path: on_page(&line), away: true, params: json!({ "remove": id.0 }), distance: None });
        }
        let at = seam_at(cx, p)?;
        let all = seams(&at.found.piece.outline);
        let seam = all.get(at.index)?;
        let distance = if self.distance > 0.0 { self.distance.min(seam.length) } else { at.from_end };
        let p = place_on(&at.found.piece.outline, seam, if at.at_end { seam.length - distance } else { distance });
        let f = at.found;
        let line = marks::notch(&f.piece.outline, cutting_line(cx, &f).as_ref(), to_cm(p))?;
        Some(Would {
            path: on_page(&line),
            away: false,
            params: json!({ "id": f.outline.0, "kind": "notch", "at": [p.x, p.y] }),
            distance: Some((p, distance)),
        })
    }
}

impl Tool for MarkTool {
    fn id(&self) -> &'static str {
        ID
    }

    fn pointer(&mut self, cx: &ToolContext, ev: &PointerEvent) -> Vec<Action> {
        if !ev.pos.is_finite() {
            return vec![];
        }
        match ev.kind {
            PointerKind::Down => self.from = Some(ev.pos),
            PointerKind::Move => self.from = None,
            PointerKind::DoubleClick | PointerKind::TripleClick => return vec![],
            _ => {}
        }
        if self.kind == "label" {
            return if ev.kind == PointerKind::Up { self.label(cx, ev.pos) } else { vec![] };
        }
        self.would = self.look(cx, ev.pos);
        if ev.kind != PointerKind::Up {
            return vec![];
        }
        self.from = None;
        match self.would.take() {
            Some(w) => vec![Action::Exec(COMMAND.into(), w.params)],
            None => vec![Action::Status(if self.kind == "grain" { NO_PIECE } else { NO_SEAM }.into())],
        }
    }

    fn key(&mut self, _cx: &ToolContext, key: ToolKey, _mods: Mods) -> Vec<Action> {
        if key == ToolKey::Escape {
            (self.from, self.would) = (None, None);
        }
        vec![]
    }

    fn overlays(&self, _cx: &ToolContext) -> Vec<Overlay> {
        let one = |w: &Would| Overlay::Path { path: w.path.clone(), color: if w.away { AWAY } else { COLOR }, width: 2.0, dashed: false };
        let written = |(p, cm): (Point, f64)| Overlay::Measure { p, text: format!("{cm:.2} cm") };
        self.would.iter().map(one).chain(self.would.iter().filter_map(|w| w.distance).map(written)).collect()
    }

    fn cursor(&self, _cx: &ToolContext, _p: Point, _mods: Mods) -> Cursor {
        Cursor::Crosshair
    }

    /// `kind`: `notch`, `grain` or `label`; `text`: what the label says; `distance`: how far
    /// notches are from the seam's end (cm, 0: where the click is).
    fn options(&self) -> Value {
        json!({ "kind": self.kind, "text": self.text, "distance": self.distance })
    }

    fn check_option(&self, key: &str, value: &Value) -> Result<(), String> {
        match key {
            "kind" if value.as_str().is_some_and(|k| KINDS.contains(&k)) => Ok(()),
            "kind" => Err("`kind` must be \"notch\", \"grain\" or \"label\"".into()),
            "distance" => crate::option_check::number(key, value, 0.0, 1_000.0),
            "text" if value.is_string() => Ok(()),
            "text" => Err("`text` must be a text".into()),
            _ => Err(crate::option_check::unknown(key)),
        }
    }

    fn set_option(&mut self, key: &str, value: &Value) {
        if let ("distance", Some(v)) = (key, value.as_f64()) {
            self.distance = v;
        }
        match (key, value.as_str()) {
            ("kind", Some(kind)) => {
                self.kind = KINDS.into_iter().find(|k| *k == kind).unwrap_or(self.kind);
                self.would = None;
            }
            ("text", Some(text)) => text.clone_into(&mut self.text),
            _ => {}
        }
    }

    fn deactivate(&mut self, _cx: &ToolContext) -> Vec<Action> {
        (self.would, self.from) = (None, None);
        vec![]
    }
}
