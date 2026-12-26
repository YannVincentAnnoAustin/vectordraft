//! The Curve tool: shows the points that only shape the lines, and bends a line by dragging them or
//! their handles. Points that divide a line stay where they are.

use craft_geom::Point;
use craft_geom::kurbo::Affine;
use schnitt_kern::Line;
use schnitt_kern::allowance::keep::holds;
use schnitt_kern::measure::seams;
use schnitt_kern::points::{bent, moved, shapes};
use serde_json::json;
use vectorcraft_doc::NodeId;

use super::bridge::{PT_PER_CM, to_cm, to_pt};
use super::pick::REACH;
use super::points::{OnPage, POINT, all_lines, change_kind, line_at, marks, points_at};
use crate::{Action, Cursor, Mods, Overlay, PointerEvent, PointerKind, Tool, ToolContext, ToolKey};

pub const ID: &str = "schnittCurve";
pub const COMMAND: &str = "schnitt.curve";

const BENT: [u8; 3] = [230, 90, 20];
/// A press that moves less than this is a click (screen pixels).
const STILL: f64 = 2.0;

/// What of a point is dragged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grip {
    Point,
    /// The handle before the point, and the one after it.
    In,
    Out,
}

impl Grip {
    pub const NAMES: [&str; 2] = ["in", "out"];

    pub fn named(name: &str) -> Option<Self> {
        match name {
            "in" => Some(Self::In),
            "out" => Some(Self::Out),
            _ => None,
        }
    }

    fn name(self) -> Option<&'static str> {
        match self {
            Self::Point => None,
            Self::In => Some("in"),
            Self::Out => Some("out"),
        }
    }
}

/// `line` with `grip` of point `i` at `to` (cm).
pub fn bend(line: &Line, i: usize, grip: Grip, to: Point) -> Result<Line, String> {
    let made = match grip {
        Grip::Point => moved(line, i, to),
        Grip::In => bent(line, i, false, to),
        Grip::Out => bent(line, i, true, to),
    };
    made.map_err(|e| e.to_string())
}

/// How long the line is from corner to corner where it runs through point `i` (cm).
fn seam_through(line: &Line, i: usize) -> Option<f64> {
    seams(line).into_iter().find(|s| holds(line, s, i.min(line.segments().saturating_sub(1)))).map(|s| s.length)
}

struct Drag {
    on: OnPage,
    i: usize,
    grip: Grip,
    start: Point,
    now: Point,
}

impl Drag {
    /// Where what is dragged goes (cm): it moves as far as the pointer did.
    fn to(&self) -> Option<Point> {
        let n = self.on.line.nodes.get(self.i)?;
        let was = match self.grip {
            Grip::Point => n.p,
            Grip::In => n.h_in,
            Grip::Out => n.h_out,
        };
        Some(was + (to_cm(self.now) - to_cm(self.start)))
    }

    fn made(&self) -> Option<Line> {
        bend(&self.on.line, self.i, self.grip, self.to()?).ok()
    }
}

#[derive(Default)]
pub struct CurveTool {
    /// The line whose handles show: a path and which of its parts.
    chosen: Option<(NodeId, usize)>,
    hover: Option<Point>,
    drag: Option<Drag>,
}

impl CurveTool {
    fn chosen(&self, cx: &ToolContext) -> Option<OnPage> {
        let (id, part) = self.chosen?;
        let line = super::points::lines_of(cx.doc.node(id).filter(|_| cx.doc.is_editable(id))?)?.into_iter().nth(part)?;
        Some(OnPage { id, part, line })
    }

    /// What a press at `p` takes: a handle of the chosen line, or a point that shapes any line.
    fn grip_at(&self, cx: &ToolContext, p: Point) -> Option<(OnPage, usize, Grip)> {
        let reach = cx.tol(REACH);
        if let Some(on) = self.chosen(cx) {
            let handles = on.line.nodes.iter().enumerate().flat_map(|(i, n)| {
                [(n.h_in, Grip::In), (n.h_out, Grip::Out)].into_iter().filter(|(h, _)| *h != n.p).map(move |(h, g)| (to_pt(h).distance(p), i, g))
            });
            let nearest = handles.filter(|h| h.0 <= reach).min_by(|a, b| a.0.total_cmp(&b.0));
            // The point itself, where its handle lies nearly on it.
            let point = on.line.nodes.iter().enumerate().filter(|(i, _)| shapes(&on.line, *i)).map(|(_, n)| to_pt(n.p).distance(p));
            let point = point.min_by(f64::total_cmp).unwrap_or(f64::MAX);
            if let Some((_, i, g)) = nearest.filter(|h| h.0 < point) {
                return Some((on, i, g));
            }
        }
        points_at(cx, p).into_iter().find(|(on, i)| shapes(&on.line, *i)).map(|(on, i)| (on, i, Grip::Point))
    }

    fn release(&mut self, cx: &ToolContext) -> Vec<Action> {
        let Some(drag) = self.drag.take().filter(|d| d.now.distance(d.start) >= cx.tol(STILL)) else { return vec![] };
        let (Some(n), Some(to)) = (drag.on.line.nodes.get(drag.i), drag.to()) else { return vec![] };
        let (at, to) = (to_pt(n.p), to_pt(to));
        let mut p = json!({ "id": drag.on.id.0, "at": [at.x, at.y], "to": [to.x, to.y] });
        if let Some(name) = drag.grip.name() {
            p["handle"] = json!(name);
        }
        vec![Action::Exec(COMMAND.into(), p)]
    }
}

impl Tool for CurveTool {
    fn id(&self) -> &'static str {
        ID
    }

    fn pointer(&mut self, cx: &ToolContext, ev: &PointerEvent) -> Vec<Action> {
        if !ev.pos.is_finite() {
            return vec![];
        }
        match ev.kind {
            PointerKind::Move => self.hover = Some(ev.pos),
            PointerKind::Down => match self.grip_at(cx, ev.pos) {
                Some((on, i, grip)) => {
                    self.chosen = Some((on.id, on.part));
                    self.drag = Some(Drag { on, i, grip, start: ev.pos, now: ev.pos });
                }
                None => self.chosen = line_at(cx, ev.pos).map(|(on, _)| (on.id, on.part)),
            },
            PointerKind::Drag => {
                if let Some(d) = &mut self.drag {
                    d.now = ev.pos;
                }
            }
            PointerKind::Up => {
                if let Some(d) = &mut self.drag {
                    d.now = ev.pos;
                }
                return self.release(cx);
            }
            _ => {}
        }
        vec![]
    }

    fn secondary(&mut self, cx: &ToolContext, at: Point, _mods: Mods) -> Option<Vec<Action>> {
        change_kind(cx, at)
    }

    fn busy(&self) -> bool {
        self.drag.is_some()
    }

    fn key(&mut self, _cx: &ToolContext, key: ToolKey, _mods: Mods) -> Vec<Action> {
        if key == ToolKey::Escape && self.drag.take().is_none() {
            self.chosen = None;
        }
        vec![]
    }

    fn claims_key(&self, _cx: &ToolContext, key: ToolKey) -> bool {
        key == ToolKey::Escape && (self.chosen.is_some() || self.drag.is_some())
    }

    fn ends_on_escape(&self, _cx: &ToolContext) -> bool {
        self.chosen.is_some()
    }

    fn overlays(&self, cx: &ToolContext) -> Vec<Overlay> {
        let path = |l: &Line, color, width| Overlay::Path { path: Affine::scale(PT_PER_CM) * l.to_path(), color, width, dashed: false };
        let mut out = vec![];
        let made = self.drag.as_ref().filter(|d| d.now != d.start).and_then(|d| Some((d, d.made()?)));
        if let Some((_, line)) = &made {
            out.push(path(line, BENT, 2.0));
        }
        let shown = made.as_ref().map(|(d, line)| OnPage { line: line.clone(), ..d.on.clone() }).or_else(|| self.chosen(cx));
        let is_shown = |l: &OnPage| shown.as_ref().is_some_and(|s| (s.id, s.part) == (l.id, l.part));
        for l in all_lines(cx).iter().filter(|l| !is_shown(l)) {
            out.extend(marks(&l.line).filter(|m| matches!(m, Overlay::CurvePoint { .. })));
        }
        if let Some(l) = &shown {
            if made.is_none() {
                out.push(path(&l.line, POINT, 1.5));
            }
            for n in &l.line.nodes {
                for h in [n.h_in, n.h_out].into_iter().filter(|h| *h != n.p) {
                    out.push(Overlay::Line { a: to_pt(n.p), b: to_pt(h), color: POINT, dashed: false });
                    out.push(Overlay::Handle { p: to_pt(h), color: POINT });
                }
            }
            out.extend(marks(&l.line));
        } else if let Some((l, _)) = self.hover.and_then(|p| line_at(cx, p)) {
            out.push(path(&l.line, POINT, 1.5));
        }
        if let Some((d, line)) = &made
            && let Some(cm) = seam_through(line, d.i)
        {
            out.push(Overlay::Measure { p: d.now, text: format!("{cm:.2} cm") });
        }
        out
    }

    fn cursor(&self, cx: &ToolContext, p: Point, _mods: Mods) -> Cursor {
        if self.drag.is_some() || self.grip_at(cx, p).is_some() { Cursor::Hand } else { Cursor::Crosshair }
    }

    fn deactivate(&mut self, _cx: &ToolContext) -> Vec<Action> {
        *self = Self::default();
        vec![]
    }

    fn history_moved(&mut self) {
        self.drag = None;
    }
}
