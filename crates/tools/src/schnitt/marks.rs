//! The Marks tool: notches on seams and the grain line. A click on a seam sets a notch, a click on
//! one takes it away. For the grain line a click sets it lengthwise, a drag gives its direction.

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

const COLOR: [u8; 3] = [0, 120, 215];
const AWAY: [u8; 3] = [200, 30, 30];
/// A press that moves farther gives the grain line's direction (screen pixels).
const DRAG: f64 = 12.0;
/// How near a click must be to a notch to take it away (screen pixels).
const NEAR: f64 = 6.0;
pub const NO_SEAM: &str = "Click a seam of a piece";
pub const NO_PIECE: &str = "Click inside a piece";
/// How near a corner or drawn point of the edge, or the end of a line on it, catches a notch (screen pixels).
const POINT: f64 = 9.0;
/// How far a line may end off the edge to end on it (cm).
const ON_EDGE: f64 = 0.02;
/// The kinds of marks, as the option `kind` names them.
const KINDS: [&str; 2] = ["notch", "grain"];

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

/// The point of a piece's edge that a click at `p` means.
fn point_near(cx: &ToolContext, p: Point) -> Option<Point> {
    let f = seam_at(cx, p)?.found;
    let outline = &f.piece.outline;
    let at = to_cm(p);
    let ends = f.piece.inner.iter().filter(|l| !l.closed).flat_map(|l| [l.nodes.first(), l.nodes.last()]).flatten().map(|n| n.p);
    let ends = ends.filter_map(|q| outline.nearest(q)).filter(|n| n.distance < ON_EDGE).map(|n| n.p);
    let all = outline.nodes.iter().map(|n| n.p).chain(ends);
    let nearest = all.min_by(|a, b| a.distance(at).total_cmp(&b.distance(at)))?;
    (nearest.distance(at) * PT_PER_CM <= cx.tol(POINT)).then(|| bridge::to_pt(nearest))
}

impl Default for MarkTool {
    fn default() -> Self {
        Self { kind: KINDS[0], distance: 0.0, would: None, from: None }
    }
}

impl MarkTool {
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
        // Without a typed distance a point near the click catches the notch: a corner, a point drawn on
        // the edge, or where a line like the waist ends on it.
        let caught = if self.distance > 0.0 { None } else { point_near(cx, p) };
        let at = seam_at(cx, caught.unwrap_or(p))?;
        let all = seams(&at.found.piece.outline);
        let seam = all.get(at.index)?;
        let distance = if self.distance > 0.0 { self.distance.min(seam.length) } else { at.from_end };
        let on_seam = || place_on(&at.found.piece.outline, seam, if at.at_end { seam.length - distance } else { distance });
        let p = caught.unwrap_or_else(on_seam);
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

    /// `kind`: `notch` or `grain`; `distance`: how far notches are from the seam's end (cm, 0:
    /// where the click is).
    fn options(&self) -> Value {
        json!({ "kind": self.kind, "distance": self.distance })
    }

    fn check_option(&self, key: &str, value: &Value) -> Result<(), String> {
        match key {
            "kind" if value.as_str().is_some_and(|k| KINDS.contains(&k)) => Ok(()),
            "kind" => Err("`kind` must be \"notch\" or \"grain\"".into()),
            "distance" => crate::option_check::number(key, value, 0.0, 1_000.0),
            _ => Err(crate::option_check::unknown(key)),
        }
    }

    fn set_option(&mut self, key: &str, value: &Value) {
        if let ("distance", Some(v)) = (key, value.as_f64()) {
            self.distance = v.clamp(0.0, 1_000.0);
        }
        if let ("kind", Some(kind)) = (key, value.as_str()) {
            self.kind = KINDS.into_iter().find(|k| *k == kind).unwrap_or(self.kind);
            self.would = None;
        }
    }

    fn deactivate(&mut self, _cx: &ToolContext) -> Vec<Action> {
        (self.would, self.from) = (None, None);
        vec![]
    }
}
