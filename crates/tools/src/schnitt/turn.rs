//! The Cut and Turn tool: cuts a piece from its edge to a dart's tip and turns one of the two parts
//! around it, so that the old dart closes and a new one opens where the cut starts.
//!
//! A drag from the edge draws the cut; both its ends snap. The part that turns is outlined then. A
//! click on it closes the old dart, a drag turns it, and typed centimetres or percent turn it
//! exactly. A click or drag on the other part turns that one instead. With Shift the line is upright,
//! level or at 45 degrees. Enter keeps the turn as one undo step, Escape
//! puts everything back. Every change runs `schnitt.turn` as the preview of one interaction.
//!
//! A click on a line drawn beforehand, straight or curved, cuts exactly along it, from the edge to the
//! dart's tip, or from edge to edge. The line goes once the part is turned. A line drawn with the tool
//! bends when it is dragged itself, before the part is turned.

use std::sync::Arc;

use craft_geom::kurbo::{Affine, BezPath, CubicBez, Line as Straight, ParamCurve};
use craft_geom::{Point, Vec2};
use schnitt_kern::cut::EVENED;
use schnitt_kern::measure::is_corner;
use schnitt_kern::meet::hits;
use schnitt_kern::shape::bowed;
use schnitt_kern::{Amount, Cut, CutError, DrawnError, Line, Node, Side, dart_tips, drawn_cut};
use serde_json::{Value, json};
use vectorcraft_doc::{Document, NodeId};

use super::bridge::{self, Found, PT_PER_CM, to_cm, to_pt};
use super::draft::Draft;
use super::pick::{lines_at, lines_near, pieces_at};
use crate::value_box::ValueCell;
use crate::{Action, Cursor, Mods, Overlay, PointerEvent, PointerKind, Tool, ToolContext, ToolKey};

pub const ID: &str = "schnittTurn";
/// The command that turns.
pub const COMMAND: &str = "schnitt.turn";
/// The undo step's name.
pub const LABEL: &str = "Cut and Turn";

/// How near the pointer a point or edge of the piece pulls the end of the cut (screen pixels).
const POINT_REACH: f64 = 12.0;
const EDGE_REACH: f64 = 8.0;
/// A point of a curve without a corner pulls only this far (screen pixels): it is a place on the edge.
const ON_POINT: f64 = 3.0;
/// With Shift the start slides along the edge to keep the end at its corner, as long as the line drawn is
/// off the straight one by less than this (degrees).
const SLIDES: f64 = 10.0;
/// How near the pointer must come to "exactly closed" to catch there (screen pixels).
const CATCH: f64 = 7.0;
/// How near the pointer must be to the cut to bend it, and how far from its ends (screen pixels).
const GRIP: f64 = 7.0;
const OFF_ENDS: f64 = 14.0;
/// A cut pulled back this near to the straight way is straight again (screen pixels).
const LEVEL: f64 = 4.0;
/// A press that moves less than this is a click (screen pixels).
const CLICK: f64 = 3.0;
/// The most characters a typed value has.
const MAX_CHARS: usize = 12;

const PART: [u8; 3] = [230, 90, 20];
const CUT: [u8; 3] = [0, 120, 215];
const BAD: [u8; 3] = [200, 30, 30];

pub const START_AT_EDGE: &str = "Start the line at the edge of a piece";
/// Shown at the round point of the cut.
pub const BENDS: &str = "Drag to bend the line";
pub const NO_DART: &str = "There is no dart here: drag the part or type how many centimetres it opens";

/// Which of the two values the typed text is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Field {
    #[default]
    Cm,
    Percent,
}

/// Where the pointer catches on a piece.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Catch {
    /// In centimetres.
    pub p: Point,
    /// It is a point of the outline, not a place on an edge.
    pub corner: bool,
}

/// A drawn line under the pointer, on a piece.
struct Pick {
    found: Found,
    line: NodeId,
    /// Where the pointer was (cm).
    near: Point,
    /// The cut along it, from where it starts to the point it turns around, or why it is none.
    cut: Result<Line, DrawnError>,
}

struct Press {
    from: Point,
    angle: f64,
    moved: bool,
    /// The press is on the cut itself, at this place of it (0 to 1): it bends.
    bends: Option<f64>,
}

/// A cut that is drawn, with the turn so far.
struct Open {
    found: Found,
    cut: Cut,
    /// The drawn line it was cut along, and where that was clicked.
    line: Option<(NodeId, Point)>,
    side: Side,
    amount: Amount,
    /// The turn `amount` makes (radians).
    angle: f64,
    /// The interaction is open.
    began: bool,
    press: Option<Press>,
    field: Field,
    typed: String,
}

#[derive(Default)]
enum State {
    #[default]
    Idle,
    /// The cut is being drawn from `start` on the piece's edge to the pointer. It began at `from`, from
    /// where Shift may move it.
    Drawing {
        found: Box<Found>,
        from: Point,
        start: Point,
        end: Point,
        snapped: bool,
        problem: Option<CutError>,
        moved: bool,
    },
    Open(Box<Open>),
}

/// What an option asks for, done once the document is at hand ([`Tool::options_set`]).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ask {
    Turn(Amount),
    Close,
    Flip,
    Done,
    Cancel,
}

#[derive(Default)]
pub struct TurnTool {
    state: State,
    hover: Option<Catch>,
    /// The cut along the drawn line under the pointer.
    over: Option<Line>,
    /// Where the button went down on a drawn line.
    pressed: Option<(Point, Box<Pick>)>,
    asked: Vec<Ask>,
}

pub(super) fn catch_on(found: &Found, p: Point, cx: &ToolContext) -> Option<Catch> {
    let at = to_cm(p);
    let near = |px: f64| cx.tol(px) / PT_PER_CM;
    let outline = &found.piece.outline;
    let point = |corner: bool| {
        let all = outline.nodes.iter().enumerate().filter(move |(i, _)| is_corner(outline, *i) == corner).map(|(_, n)| n.p);
        all.min_by(|a, b| a.distance(at).total_cmp(&b.distance(at)))
    };
    if let Some(p) = point(true).filter(|q| q.distance(at) <= near(POINT_REACH)) {
        return Some(Catch { p, corner: true });
    }
    let edge = outline.nearest(at).filter(|n| n.distance <= near(EDGE_REACH))?;
    Some(Catch { p: point(false).filter(|q| q.distance(at) <= near(ON_POINT)).unwrap_or(edge.p), corner: false })
}

/// Where a line drawn from `start` on the edge ends with the pointer at `p`, and whether that is on the
/// outline.
pub(super) fn end_at(found: &Found, start: Point, p: Point, cx: &ToolContext) -> (Point, bool) {
    let caught = catch_on(found, p, cx).map(|c| c.p).or_else(|| leaves(&found.piece.outline, start, to_cm(p)));
    caught.map_or_else(|| (to_cm(p), false), |end| (end, true))
}

/// Where a line from `from`, on the edge or inside, leaves the piece when it is drawn out beyond it to
/// `to`. `None` when it ends inside, or crosses the outline more than once, as at an open dart.
pub(super) fn leaves(outline: &Line, from: Point, to: Point) -> Option<Point> {
    let far = from.distance(to);
    if far < 0.2 || schnitt_kern::shape::inside(&outline.to_path(), to) {
        return None;
    }
    let way = Straight::new(from.lerp(to, 0.1 / far), to);
    let mut all = outline.iter_segments().flat_map(|c| hits(&c, way)).map(|h| way.eval(h.on_line));
    let first = all.next()?;
    // At a point two parts of the outline meet, and both are hit there.
    all.all(|q| q.distance(first) < 1e-3).then_some(first)
}

/// The nearest of the directions upright, level and at 45 degrees to `v`.
fn straightened(v: Vec2) -> Vec2 {
    let eighth = std::f64::consts::FRAC_PI_4;
    Vec2::from_angle((v.atan2() / eighth).round() * eighth)
}

/// Where the line from `p` along `way`, on both sides, meets the outline, except at `p`.
fn meets(outline: &Line, p: Point, way: Vec2) -> Vec<Point> {
    const FAR: f64 = 1_000.0;
    let line = Straight::new(p - way * FAR, p + way * FAR);
    let all = outline.iter_segments().flat_map(|c| hits(&c, line)).map(|h| line.eval(h.on_line));
    all.filter(|q| q.distance(p) > 1e-3).collect()
}

/// The ends of a line drawn with Shift from `from` on the edge to the pointer at `to`, and whether its
/// end lies on the outline. At a corner or a dart's tip the end stays and the start moves along the edge.
fn drawn_straight(found: &Found, from: Point, to: Point, cx: &ToolContext) -> (Point, Point, bool) {
    let outline = &found.piece.outline;
    let way = straightened(to_cm(to) - from);
    let nearest = |all: Vec<Point>, to: Point| all.into_iter().min_by(|a, b| a.distance(to).total_cmp(&b.distance(to)));
    let near = cx.tol(EDGE_REACH) / PT_PER_CM;
    if let Some(corner) = catch_on(found, to, cx).filter(|c| c.corner)
        && way.dot((corner.p - from).normalize()) > SLIDES.to_radians().cos()
    {
        let there = meets(outline, corner.p, way).into_iter().filter(|q| (*q - corner.p).dot(way) < 0.0).collect();
        if let Some(start) = nearest(there, from) {
            return (start, corner.p, true);
        }
    }
    let end = from + way * (to_cm(to) - from).dot(way);
    match nearest(meets(outline, from, way), end).filter(|q| q.distance(end) <= near) {
        Some(q) => (from, q, true),
        None => (from, end, false),
    }
}

/// The piece whose edge is under the pointer, and where on it.
pub(super) fn piece_at(cx: &ToolContext, p: Point) -> Option<(Found, Catch)> {
    let reach = cx.tol(POINT_REACH);
    let near = |id: &vectorcraft_doc::NodeId| {
        let bounds = cx.doc.node(*id).and_then(|n| n.path_data()).and_then(|d| d.control_bounds());
        bounds.is_some_and(|b| b.inflate(reach, reach).contains(p))
    };
    let found = bridge::outlines(cx.doc, cx.isolation).into_iter().filter(near).filter_map(|id| bridge::piece_of(cx.doc, id));
    found.filter_map(|f| catch_on(&f, p, cx).map(|c| (f, c))).min_by(|a, b| to_pt(a.1.p).distance(p).total_cmp(&to_pt(b.1.p).distance(p)))
}

/// The line under the pointer that lies on a piece: the first one that cuts it, else why the nearest
/// one does not.
fn line_at(cx: &ToolContext, p: Point) -> Option<Pick> {
    let lines = lines_at(cx, p);
    if lines.is_empty() {
        return None;
    }
    let near = to_cm(p);
    let pieces: Vec<Found> = pieces_at(cx, p).collect();
    let mut why = None;
    for (id, line) in lines.into_iter().filter(|(id, _)| !cx.doc.node(*id).is_some_and(bridge::is_mark)) {
        for found in pieces.iter().filter(|f| f.outline != id) {
            let Some(cut) = drawn_cut(&found.piece.outline, &line, near) else { continue };
            let pick = Pick { found: found.clone(), line: id, near, cut };
            if pick.cut.is_ok() {
                return Some(pick);
            }
            why.get_or_insert(pick);
        }
    }
    why
}

/// A line of a loose draft that a piece can be cut along.
pub struct DraftLine {
    pub id: NodeId,
    /// The cut along it, from where it starts to the point it turns around (pt).
    pub path: BezPath,
    /// It turns around a dart's tip.
    pub to_tip: bool,
}

/// The line under `p` (pt), within `reach` (pt), that is no line of a piece yet and cuts the piece of
/// the draft there. `draft` gives the draft with that line bounding no piece.
pub fn draft_line(doc: &Document, isolation: Option<NodeId>, p: Point, reach: f64, mut draft: impl FnMut(NodeId) -> Arc<Draft>) -> Option<DraftLine> {
    let lines = lines_near(doc, isolation, p, reach).into_iter().filter(|(id, _)| bridge::outline_of(doc, *id).is_none());
    lines.into_iter().find_map(|(id, line)| {
        let draft = draft(id);
        let outline = &draft.pieces.get(draft.piece_at(p, reach)?)?.outline;
        let cut = drawn_cut(outline, &line, to_cm(p))?.ok()?;
        let to_tip = cut.nodes.last().is_some_and(|n| dart_tips(outline).contains(&n.p));
        Some(DraftLine { id, path: on_page(&cut), to_tip })
    })
}

/// `line` on the page (pt).
fn on_page(line: &Line) -> BezPath {
    Affine::scale(PT_PER_CM) * line.to_path()
}

/// An open line of the one segment `s`.
fn of_segment(s: &CubicBez) -> Line {
    Line { nodes: vec![Node::new(s.p0, s.p0, s.p1), Node::new(s.p3, s.p2, s.p3)], closed: false }
}

impl Open {
    /// The place of the cut under `p` that a drag bends it at. A line that was drawn beforehand has its own
    /// shape, and once the part turned the cut stays as it is.
    fn grip(&self, cx: &ToolContext, p: Point) -> Option<f64> {
        if self.line.is_some() || self.angle != 0.0 {
            return None;
        }
        let ends = [self.cut.start(), self.cut.tip()];
        if ends.iter().any(|e| to_pt(*e).distance(p) < cx.tol(OFF_ENDS)) {
            return None;
        }
        self.cut.line().nearest(to_cm(p)).filter(|at| at.distance * PT_PER_CM <= cx.tol(GRIP)).map(|at| at.t)
    }

    /// Bend the cut so that its place `t` comes to `p`. Where that is no cut it stays as it was.
    fn bend(&mut self, cx: &ToolContext, p: Point, t: f64) -> Vec<Action> {
        let Some(s) = self.cut.line().segment(0) else { return vec![] };
        let (a, b) = (s.p0, s.p3);
        let to = to_cm(p);
        let off = (to - a).cross(b - a).abs() / a.distance(b);
        let line = if off * PT_PER_CM <= cx.tol(LEVEL) { Line::polyline([a, b]) } else { of_segment(&bowed(&s, t, to)) };
        match Cut::plan_along(&self.found.piece, &line, 1e-3) {
            Ok(cut) => {
                self.cut = cut;
                vec![Action::Status(String::new())]
            }
            Err(e) => vec![Action::Status(e.to_string())],
        }
    }

    fn dart(&self) -> Option<schnitt_kern::Dart> {
        self.cut.dart(self.side)
    }

    /// The part's turn so far.
    fn motion(&self) -> Affine {
        self.cut.motion(self.side, self.angle)
    }

    fn on_part(&self, p: Point) -> bool {
        self.cut.contains(self.side, self.motion().inverse() * to_cm(p))
    }

    fn on_rest(&self, p: Point) -> bool {
        self.cut.contains(self.side.other(), to_cm(p))
    }

    fn percent(&self) -> Option<f64> {
        self.dart().map(|d| 100.0 * self.angle / d.angle)
    }

    fn closed(&self) -> bool {
        self.dart().is_some_and(|d| (d.angle - self.angle).abs() < 1e-9)
    }

    fn params(&self) -> Value {
        let mut p = json!({
            "id": self.found.outline.0,
            "side": if self.side == Side::A { "a" } else { "b" },
        });
        let point = |p: Point| json!([to_pt(p).x, to_pt(p).y]);
        match self.line {
            Some((line, at)) => {
                p["line"] = json!(line.0);
                p["at"] = point(at);
            }
            None => {
                p["start"] = point(self.cut.start());
                p["tip"] = point(self.cut.tip());
                if let Some(s) = self.cut.line().segment(0).filter(|s| s.p1 != s.p0 || s.p2 != s.p3) {
                    p["handles"] = json!([point(s.p1), point(s.p2)]);
                }
            }
        }
        let (key, v) = match self.amount {
            Amount::Percent(v) => ("percent", v),
            Amount::Cm(v) => ("cm", v),
            Amount::Degrees(v) => ("degrees", v),
        };
        p[key] = json!(v);
        p
    }

    /// Turn the part by `amount` from where it was cut.
    fn turn(&mut self, amount: Amount) -> Vec<Action> {
        let angle = match self.cut.angle_for(amount, self.side) {
            Ok(a) => a,
            Err(CutError::NoDart) => return vec![Action::Status(NO_DART.into())],
            Err(e) => return vec![Action::Status(e.to_string())],
        };
        self.amount = amount;
        self.angle = angle;
        let mut out = vec![];
        if !self.began {
            out.push(Action::Begin(LABEL.into()));
            self.began = true;
        }
        out.push(Action::Preview(COMMAND.into(), self.params()));
        out
    }

    /// Let the other part turn instead; the one turned so far goes back.
    fn flip(&mut self) -> Vec<Action> {
        self.side = self.side.other();
        self.typed.clear();
        let amount = self.amount;
        if self.angle == 0.0 {
            return vec![];
        }
        // The same opening, made by the other part.
        let amount = match amount {
            Amount::Percent(_) if self.dart().is_none() => Amount::Degrees(self.angle.to_degrees()),
            a => a,
        };
        self.turn(amount)
    }

    fn close(&mut self) -> Vec<Action> {
        self.typed.clear();
        self.turn(Amount::Percent(100.0))
    }

    fn drag(&mut self, cx: &ToolContext, p: Point, free: bool) -> Vec<Action> {
        let Some(press) = &mut self.press else { return vec![] };
        press.moved |= press.from.distance(p) >= cx.tol(CLICK);
        if !press.moved {
            return vec![];
        }
        if let Some(t) = press.bends {
            return self.bend(cx, p, t);
        }
        let angle = press.angle + self.cut.angle_between(self.side, to_cm(press.from), to_cm(p));
        let arm = to_pt(self.cut.tip()).distance(p);
        let catches = |target: f64| !free && (angle - target).abs() * arm <= cx.tol(CATCH);
        self.typed.clear();
        let amount = match self.dart() {
            Some(d) if catches(d.angle) => Amount::Percent(100.0),
            _ if catches(0.0) => Amount::Degrees(0.0),
            _ => Amount::Degrees(angle.to_degrees()),
        };
        self.turn(amount)
    }

    /// Turn by the typed value, once it reads as one.
    fn turn_typed(&mut self) -> Vec<Action> {
        let Ok(v) = self.typed.replace(',', ".").parse::<f64>() else { return vec![] };
        self.turn(match self.field {
            Field::Cm => Amount::Cm(v),
            Field::Percent => Amount::Percent(v),
        })
    }

    /// Keep the turn, or leave everything as it is when nothing turned.
    fn finish(self) -> Vec<Action> {
        match (self.began, self.angle.abs() > 1e-9) {
            (true, true) => vec![Action::Commit],
            (true, false) => vec![Action::Cancel],
            _ => vec![],
        }
    }

    fn cells(&self) -> Vec<ValueCell> {
        let cell = |name, field, value: String| {
            let active = self.field == field;
            let typed = active && !self.typed.is_empty();
            let text = if typed { self.typed.replace(',', ".") } else { value };
            let invalid = typed && self.typed.replace(',', ".").parse::<f64>().is_err();
            ValueCell { name, text, typed, active, selected: false, invalid }
        };
        let mut cells = vec![cell("Opening (cm)", Field::Cm, format!("{:.2}", self.cut.opening(self.angle)))];
        if let Some(percent) = self.percent() {
            cells.push(cell("Dart closed (%)", Field::Percent, format!("{percent:.1}")));
        }
        cells
    }

    fn overlays(&self) -> Vec<Overlay> {
        let scale = Affine::scale(PT_PER_CM);
        let part: BezPath = scale * self.motion() * self.cut.region(self.side).clone();
        let tip = to_pt(self.cut.tip());
        let turned = to_pt(self.motion() * self.cut.start());
        let mut out = vec![
            Overlay::Path { path: part, color: PART, width: 2.5, dashed: false },
            Overlay::Path { path: on_page(self.cut.line()), color: CUT, width: 1.5, dashed: true },
            Overlay::Handle { p: tip, color: CUT },
        ];
        // Where the line can be taken to bend it.
        if self.line.is_none()
            && self.angle == 0.0
            && let Some(s) = self.cut.line().segment(0)
        {
            let p = to_pt(s.eval(0.5));
            out.push(Overlay::CurvePoint { p, color: CUT, filled: false, size: 8.0 });
            out.push(Overlay::HoverText { center: p, radius: 4.0, text: BENDS });
        }
        if self.closed()
            && let Some(d) = self.dart()
        {
            let mm = 10.0 * (d.legs.0 - d.legs.1).abs();
            if d.straight && mm > 10.0 * EVENED {
                out.push(Overlay::Label { p: tip, text: format!("Δ {mm:.1} mm"), color: BAD });
            }
        }
        out.push(Overlay::ValueBox { cells: self.cells(), from: tip, to: turned, room: None });
        out
    }

    fn describe(&self) -> Value {
        let dart = self.dart();
        let differ = dart.map_or(0.0, |d| (d.legs.0 - d.legs.1).abs());
        json!({
            "cut": true,
            "side": if self.side == self.cut.smaller() { "small" } else { "large" },
            "opening": self.cut.opening(self.angle),
            "degrees": self.angle.to_degrees(),
            "percent": self.percent(),
            "closed": self.closed(),
            "turned": self.angle.abs() > 1e-9,
            "bends": self.line.is_none() && self.angle == 0.0,
            "cutLength": self.cut.length(),
            "dart": dart.map(|d| json!({
                "degrees": d.angle.to_degrees(), "legs": [d.legs.0, d.legs.1], "straight": d.straight,
                "opening": self.cut.opening(d.angle), "evened": d.straight && differ <= EVENED,
            })),
            "areas": [self.cut.area(self.side), self.cut.area(self.side.other())],
        })
    }
}

impl TurnTool {
    /// Cut along `line`: the part to turn is chosen then.
    fn cut(&mut self, found: Found, line: &Line, drawn: Option<(NodeId, Point)>) -> Vec<Action> {
        match Cut::plan_along(&found.piece, line, 1e-3) {
            Ok(cut) => {
                let side = cut.smaller();
                let field = Field::default();
                let open = Open {
                    found,
                    line: drawn,
                    side,
                    cut,
                    amount: Amount::Degrees(0.0),
                    angle: 0.0,
                    began: false,
                    press: None,
                    field,
                    typed: String::new(),
                };
                self.state = State::Open(Box::new(open));
                vec![Action::Status(String::new())]
            }
            Err(e) => {
                self.state = State::Idle;
                vec![Action::Status(e.to_string())]
            }
        }
    }

    fn finish(&mut self) -> Vec<Action> {
        match std::mem::take(&mut self.state) {
            State::Open(open) => open.finish(),
            _ => vec![],
        }
    }

    fn cancel(&mut self) -> Vec<Action> {
        self.pressed = None;
        match std::mem::take(&mut self.state) {
            State::Open(open) if open.began => vec![Action::Cancel, Action::Status(String::new())],
            _ => vec![Action::Status(String::new())],
        }
    }

    /// Forget a cut whose interaction ended without the tool, or whose piece is gone.
    fn check(&mut self, cx: &ToolContext) {
        let lost = match &self.state {
            State::Open(open) => (open.began && cx.interaction_doc.is_none()) || cx.doc.node(open.found.outline).is_none(),
            State::Drawing { found, .. } => cx.doc.node(found.outline).is_none(),
            State::Idle => false,
        };
        if lost {
            self.state = State::Idle;
        }
        self.pressed.take_if(|(_, pick)| cx.doc.node(pick.found.outline).is_none() || cx.doc.node(pick.line).is_none());
    }

    fn press(&mut self, cx: &ToolContext, ev: &PointerEvent) -> Vec<Action> {
        if let State::Open(open) = &mut self.state {
            let bends = open.grip(cx, ev.pos);
            if bends.is_some() || open.on_part(ev.pos) {
                open.press = Some(Press { from: ev.pos, angle: open.angle, moved: false, bends });
                return vec![];
            }
            if open.on_rest(ev.pos) {
                // That part turns instead: released without a drag, it closes the dart.
                let out = open.flip();
                open.press = Some(Press { from: ev.pos, angle: open.angle, moved: false, bends: None });
                return out;
            }
            // Beside the piece: what was turned stays, as with Enter. On the edge of another piece the next
            // line begins with the same press.
            let turned = open.found.outline;
            let mut out = self.finish();
            let other = |found: &Found| found.outline != turned;
            if piece_at(cx, ev.pos).is_some_and(|(found, _)| other(&found)) || line_at(cx, ev.pos).is_some_and(|p| other(&p.found)) {
                out.extend(self.begin(cx, ev));
            }
            return out;
        }
        self.begin(cx, ev)
    }

    /// Begin a line at the edge under the pointer, or take note of the drawn line there.
    fn begin(&mut self, cx: &ToolContext, ev: &PointerEvent) -> Vec<Action> {
        self.pressed = line_at(cx, ev.pos).map(|pick| (ev.pos, Box::new(pick)));
        match piece_at(cx, ev.pos) {
            Some((found, at)) => {
                self.state = State::Drawing {
                    found: Box::new(found),
                    from: at.p,
                    start: at.p,
                    end: to_cm(ev.pos),
                    snapped: false,
                    problem: None,
                    moved: false,
                };
                vec![Action::Status(String::new())]
            }
            None if self.pressed.is_some() => vec![Action::Status(String::new())],
            None => vec![Action::Status(START_AT_EDGE.into())],
        }
    }

    /// The press on a drawn line stayed a click: cut along it.
    fn cut_along(&mut self, pick: Pick) -> Vec<Action> {
        self.state = State::Idle;
        match pick.cut {
            Ok(line) => self.cut(pick.found, &line, Some((pick.line, pick.near))),
            Err(e) => vec![Action::Status(e.to_string())],
        }
    }

    fn drag(&mut self, cx: &ToolContext, ev: &PointerEvent) -> Vec<Action> {
        // Moved away, the press on a line is no click on it.
        let left = self.pressed.take_if(|(from, _)| from.distance(ev.pos) >= cx.tol(CLICK)).is_some();
        match &mut self.state {
            State::Drawing { found, from, start, end, snapped, problem, moved } => {
                (*start, *end, *snapped) = if ev.mods.shift {
                    drawn_straight(found, *from, ev.pos, cx)
                } else {
                    let (end, on_edge) = end_at(found, *from, ev.pos, cx);
                    (*from, end, on_edge)
                };
                *moved |= start.distance(to_cm(ev.pos)) * PT_PER_CM >= cx.tol(POINT_REACH);
                *problem = Cut::plan(&found.piece, *start, *end, 1e-3).err();
                vec![]
            }
            State::Open(open) => open.drag(cx, ev.pos, ev.mods.alt),
            State::Idle if left => vec![Action::Status(START_AT_EDGE.into())],
            State::Idle => vec![],
        }
    }

    fn release(&mut self, cx: &ToolContext, ev: &PointerEvent) -> Vec<Action> {
        let mut out = self.drag(cx, ev);
        if let Some((_, pick)) = self.pressed.take() {
            out.extend(self.cut_along(*pick));
            return out;
        }
        match &mut self.state {
            State::Drawing { .. } => {
                if let State::Drawing { found, start, end, moved, .. } = std::mem::take(&mut self.state)
                    && moved
                {
                    out.extend(self.cut(*found, &Line::polyline([start, end]), None));
                }
            }
            State::Open(open) => {
                // A click on the cut itself does nothing: it may be meant for either part.
                if open.press.take().is_some_and(|p| !p.moved && p.bends.is_none()) {
                    out.extend(open.close());
                }
            }
            State::Idle => {}
        }
        out
    }
}

impl Tool for TurnTool {
    fn id(&self) -> &'static str {
        ID
    }

    fn busy(&self) -> bool {
        match &self.state {
            State::Idle => self.pressed.is_some(),
            State::Drawing { .. } => true,
            State::Open(open) => open.press.is_some(),
        }
    }

    fn pointer(&mut self, cx: &ToolContext, ev: &PointerEvent) -> Vec<Action> {
        self.check(cx);
        if !ev.pos.is_finite() {
            return vec![];
        }
        match ev.kind {
            PointerKind::Move => {
                let idle = matches!(self.state, State::Idle);
                self.hover = if idle { piece_at(cx, ev.pos).map(|(_, c)| c) } else { None };
                self.over = if idle { line_at(cx, ev.pos).and_then(|pick| pick.cut.ok()) } else { None };
                vec![]
            }
            PointerKind::Down => {
                self.hover = None;
                self.over = None;
                self.press(cx, ev)
            }
            PointerKind::Drag => self.drag(cx, ev),
            PointerKind::Up => self.release(cx, ev),
            // The two clicks have done their work already.
            PointerKind::DoubleClick | PointerKind::TripleClick => vec![],
        }
    }

    fn key(&mut self, cx: &ToolContext, key: ToolKey, _mods: Mods) -> Vec<Action> {
        self.check(cx);
        match key {
            ToolKey::Enter => self.finish(),
            ToolKey::Escape => self.cancel(),
            _ => {
                let State::Open(open) = &mut self.state else { return vec![] };
                match key {
                    ToolKey::Backspace | ToolKey::Delete => {
                        open.typed.pop();
                        if open.typed.is_empty() { vec![Action::Status(String::new())] } else { open.turn_typed() }
                    }
                    ToolKey::Tab if open.dart().is_some() => {
                        open.field = if open.field == Field::Cm { Field::Percent } else { Field::Cm };
                        open.typed.clear();
                        vec![]
                    }
                    ToolKey::Digit(d) => self.text_input(cx, &d.to_string()),
                    _ => vec![],
                }
            }
        }
    }

    fn claims_key(&self, _cx: &ToolContext, key: ToolKey) -> bool {
        matches!(self.state, State::Open(_)) && matches!(key, ToolKey::Enter | ToolKey::Escape | ToolKey::Tab | ToolKey::Backspace | ToolKey::Delete)
    }

    fn ends_on_escape(&self, _cx: &ToolContext) -> bool {
        !matches!(self.state, State::Idle)
    }

    fn value_box_open(&self) -> bool {
        matches!(&self.state, State::Open(open) if open.press.is_none())
    }

    fn value_box_takes(&self, text: &str) -> bool {
        self.value_box_open() && text.chars().any(|c| c.is_ascii_digit() || matches!(c, ',' | '.' | '-' | '%'))
    }

    fn text_input(&mut self, cx: &ToolContext, text: &str) -> Vec<Action> {
        self.check(cx);
        let State::Open(open) = &mut self.state else { return vec![] };
        let has_dart = open.dart().is_some();
        for c in text.chars() {
            match c {
                '%' if has_dart => open.field = Field::Percent,
                '0'..='9' | ',' | '.' | '-' if open.typed.len() < MAX_CHARS => open.typed.push(c),
                _ => {}
            }
        }
        open.turn_typed()
    }

    fn overlays(&self, cx: &ToolContext) -> Vec<Overlay> {
        let anchor = |c: Point, corner: bool, color| Overlay::Anchor { p: to_pt(c), color, filled: corner, size: 7.0 };
        match &self.state {
            State::Idle => match &self.over {
                // The cut a click makes, with where it opens.
                Some(cut) => {
                    let mut out = vec![Overlay::Path { path: on_page(cut), color: CUT, width: 3.5, dashed: false }];
                    out.extend(cut.nodes.first().map(|n| anchor(n.p, true, CUT)));
                    out
                }
                None => self.hover.map(|c| anchor(c.p, c.corner, CUT)).into_iter().collect(),
            },
            State::Drawing { start, end, snapped, problem, .. } => {
                let color = if problem.is_some() { BAD } else { CUT };
                let mut out = vec![
                    Overlay::Path { path: line(to_pt(*start), to_pt(*end)), color, width: 2.0, dashed: problem.is_some() },
                    anchor(*start, true, CUT),
                ];
                if *snapped {
                    out.push(anchor(*end, true, color));
                }
                out
            }
            // While the part is turned away from under the document's back, nothing is shown.
            State::Open(open) if open.began && cx.interaction_doc.is_none() => vec![],
            State::Open(open) => open.overlays(),
        }
    }

    fn cursor(&self, cx: &ToolContext, p: Point, _mods: Mods) -> Cursor {
        match &self.state {
            State::Open(open) if open.press.is_some() => Cursor::HandGrab,
            State::Open(open) if open.grip(cx, p).is_some() => Cursor::Move,
            State::Open(open) if open.on_part(p) => Cursor::Hand,
            State::Open(_) => Cursor::Arrow,
            State::Idle if self.over.is_some() => Cursor::Hand,
            _ => Cursor::Crosshair,
        }
    }

    /// `percent`, `cm` and `do` turn the part; the rest tells the panel what there is.
    fn options(&self) -> Value {
        match &self.state {
            State::Open(open) => open.describe(),
            _ => json!({ "cut": false }),
        }
    }

    fn check_option(&self, key: &str, value: &Value) -> Result<(), String> {
        use crate::option_check as c;
        match key {
            "percent" => c::number(key, value, -10_000.0, 10_000.0),
            "cm" => c::number(key, value, -1_000.0, 1_000.0),
            "do" if ask(value).is_some() => Ok(()),
            "do" => Err("`do` must be \"close\", \"flip\", \"done\" or \"cancel\"".into()),
            _ => Err(c::unknown(key)),
        }
    }

    fn set_option(&mut self, key: &str, value: &Value) {
        let asked = match key {
            "percent" => value.as_f64().map(|v| Ask::Turn(Amount::Percent(v))),
            "cm" => value.as_f64().map(|v| Ask::Turn(Amount::Cm(v))),
            "do" => ask(value),
            _ => None,
        };
        self.asked.extend(asked);
    }

    fn options_set(&mut self, cx: &ToolContext) -> Vec<Action> {
        self.check(cx);
        let mut out = vec![];
        for asked in std::mem::take(&mut self.asked) {
            out.extend(match (asked, &mut self.state) {
                (Ask::Done, _) => self.finish(),
                (Ask::Cancel, _) => self.cancel(),
                (Ask::Turn(amount), State::Open(open)) => {
                    open.typed.clear();
                    open.turn(amount)
                }
                (Ask::Close, State::Open(open)) => open.close(),
                (Ask::Flip, State::Open(open)) => open.flip(),
                _ => vec![],
            });
        }
        out
    }

    fn deactivate(&mut self, cx: &ToolContext) -> Vec<Action> {
        self.check(cx);
        self.hover = None;
        self.over = None;
        self.pressed = None;
        self.finish()
    }

    fn history_moved(&mut self) {
        self.state = State::Idle;
        self.over = None;
        self.pressed = None;
    }
}

fn ask(value: &Value) -> Option<Ask> {
    Some(match value.as_str()? {
        "close" => Ask::Close,
        "flip" => Ask::Flip,
        "done" => Ask::Done,
        "cancel" => Ask::Cancel,
        _ => return None,
    })
}

pub(super) fn line(a: Point, b: Point) -> BezPath {
    let mut path = BezPath::new();
    path.move_to(a);
    // A line of no length is not drawn.
    path.line_to(if a == b { b + Vec2::new(1e-6, 0.0) } else { b });
    path
}
