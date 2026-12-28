//! The Set Point tool: a point on a line, a typed distance from another place on it. It divides the line and
//! leaves its shape alone.
//!
//! The first click says where the distance is measured from, the second one where on the line the point goes,
//! about. A value box opens there with the distance so far; Enter puts the point exactly as far away as it
//! says, along the line and past its corners. Both clicks catch on the points of the line and on what lies on
//! it without belonging to it: free points, the ends of other lines and places where lines cross. A click on
//! one of those gives the line a point there at once.

use craft_geom::Point;
use craft_geom::kurbo::{Affine, BezPath, ParamCurve, ParamCurveArclen};
use schnitt_kern::Line;
use schnitt_kern::measure::is_corner;
use schnitt_kern::points::{ON_LINE, along, crossings_near, on_line, way};
use serde_json::{Value, json};
use vectorcraft_doc::NodeId;

use super::bridge::{PT_PER_CM, to_cm, to_pt};
use super::points::{OnPage, change_kind, lines_near, marks};
use crate::value_box::ValueCell;
use crate::{Action, Cursor, Mods, Overlay, PointerEvent, PointerKind, Tool, ToolContext, ToolKey};

pub const ID: &str = "schnittPoint";
pub const COMMAND: &str = "schnitt.point";
pub const NO_LINE: &str = "Click a line";
pub const OTHER_LINE: &str = "Click the line that the starting point is on";
pub const SAME_PLACE: &str = "Click where on the line the new point goes";

const MEASURED: [u8; 3] = [230, 90, 20];
const CAUGHT: [u8; 3] = [0, 120, 215];
/// How near the pointer must be to a line, and to a point on it that it catches on (screen pixels).
const REACH: f64 = 8.0;
const CATCH: f64 = 10.0;
/// A place this near to a point of the line is that point (cm).
const SAME: f64 = 0.05;
/// A closed path up to this wide and high is a dot that stands for its middle (cm).
const DOT: f64 = 0.4;
/// The longest measure that can be typed, in characters and in centimetres.
const MAX_CHARS: usize = 8;
const LONGEST: f64 = 1000.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum State {
    /// The next click says where the distance is measured from.
    #[default]
    Idle,
    /// It is measured from here (cm); the next click says where the point goes, about.
    From(Point),
    /// The value box is open: `at` was clicked on line `id`, `long` cm from `from`.
    Ask { id: NodeId, part: usize, from: Point, at: Point, long: f64 },
}

#[derive(Default)]
pub struct PointTool {
    state: State,
    hover: Option<Point>,
    /// The measure as it is typed (cm).
    typed: String,
}

/// A place on a line under the pointer.
struct Spot {
    on: OnPage,
    /// In centimetres.
    p: Point,
    /// It caught on something there.
    caught: bool,
    /// That does not belong to the line, which gets a point there.
    new: bool,
}

/// The free points, ends of other lines and crossings on `line` near `p` (cm).
fn on_it(line: &OnPage, all: &[OnPage], p: Point, reach: f64) -> Vec<Point> {
    let mut out = vec![];
    for other in all.iter().filter(|o| (o.id, o.part) != (line.id, line.part)) {
        let l = &other.line;
        let bounds =
            l.nodes.iter().fold(None, |r: Option<craft_geom::Rect>, n| Some(r.map_or(craft_geom::Rect::from_points(n.p, n.p), |r| r.union_pt(n.p))));
        match bounds {
            Some(b) if l.closed && b.width() <= DOT && b.height() <= DOT => out.push(b.center()),
            _ => {
                out.extend(l.nodes.iter().enumerate().filter(|(i, _)| l.nodes.len() == 1 || is_corner(l, *i)).map(|(_, n)| n.p));
                out.extend(crossings_near(&line.line, l, p, reach));
            }
        }
    }
    out.retain(|q| q.distance(p) <= reach + ON_LINE);
    out
}

/// The place under the pointer: on the line that runs through `from`, or on any without it.
fn spot(cx: &ToolContext, pointer: Point, from: Option<Point>) -> Option<Spot> {
    let (p, reach, catch) = (to_cm(pointer), cx.tol(REACH) / PT_PER_CM, cx.tol(CATCH) / PT_PER_CM);
    let all = lines_near(cx, pointer, cx.tol(CATCH) + ON_LINE * PT_PER_CM);
    let mut best: Option<(f64, Spot)> = None;
    for on in &all {
        let Some(place) = on.line.nearest(p).filter(|at| at.distance <= reach.max(catch)) else { continue };
        if from.is_some_and(|f| on_line(&on.line, f).is_none()) {
            continue;
        }
        let point = on.line.nodes.iter().map(|n| n.p).min_by(|a, b| a.distance(p).total_cmp(&b.distance(p))).filter(|q| q.distance(p) <= catch);
        let known = |q: &Point| on.line.nodes.iter().any(|n| n.p.distance(*q) <= SAME);
        let other = on_it(on, &all, p, catch).into_iter().filter_map(|q| on_line(&on.line, q)).map(|at| at.p).filter(|q| !known(q));
        let other = other.min_by(|a, b| a.distance(p).total_cmp(&b.distance(p))).filter(|q| q.distance(p) <= catch);
        let spot = |p, caught, new| Spot { on: on.clone(), p, caught, new };
        let found = match (point, other) {
            (Some(a), Some(b)) if b.distance(p) < a.distance(p) => spot(b, true, true),
            (None, Some(b)) => spot(b, true, true),
            (Some(a), _) => spot(a, true, false),
            (None, None) if place.distance <= reach => spot(place.p, false, false),
            (None, None) => continue,
        };
        // Where lines cross, the one that has no point there yet comes first.
        let far = place.distance + if found.new { 0.0 } else { 0.1 * reach };
        if best.as_ref().is_none_or(|(d, _)| far < d - 1e-9) {
            best = Some((far, found));
        }
    }
    best.map(|(_, s)| s)
}

/// The part of a line of the page that `id` and `part` name.
fn line_of(cx: &ToolContext, id: NodeId, part: usize) -> Option<Line> {
    super::points::lines_of(cx.doc.node(id)?)?.into_iter().nth(part)
}

impl PointTool {
    fn measure(&self) -> Option<f64> {
        self.typed.replace(',', ".").parse().ok().filter(|v: &f64| (0.0..=LONGEST).contains(v))
    }

    fn put(on: NodeId, p: Point) -> Action {
        let at = to_pt(p);
        Action::Exec(COMMAND.into(), json!({ "id": on.0, "at": [at.x, at.y] }))
    }

    fn click(&mut self, cx: &ToolContext, p: Point) -> Vec<Action> {
        self.typed.clear();
        let from = match self.state {
            State::Idle => None,
            State::From(from) | State::Ask { from, .. } => Some(from),
        };
        let Some(spot) = spot(cx, p, from) else {
            // A click beside the line while the box is open leaves it open.
            let other = from.is_some() && spot(cx, p, None).is_some();
            return vec![Action::Status(if other { OTHER_LINE } else { NO_LINE }.into())];
        };
        let set = spot.new.then(|| Self::put(spot.on.id, spot.p));
        self.state = match from {
            None => State::From(spot.p),
            Some(_) if spot.new => State::Idle,
            Some(from) => match way(&spot.on.line, from, spot.p) {
                Some(w) if w.long * PT_PER_CM > cx.tol(3.0) => State::Ask { id: spot.on.id, part: spot.on.part, from, at: spot.p, long: w.long },
                _ => return vec![Action::Status(SAME_PLACE.into())],
            },
        };
        set.into_iter().chain([Action::Status(String::new())]).collect()
    }

    fn confirm(&mut self) -> Vec<Action> {
        let State::Ask { id, from, at, long, .. } = self.state else { return vec![] };
        let cm = if self.typed.is_empty() { Some(long) } else { self.measure() };
        let Some(cm) = cm else { return vec![Action::Status("Type a measure in cm".into())] };
        let (from, at) = (to_pt(from), to_pt(at));
        *self = Self { hover: self.hover, ..Self::default() };
        let p = json!({ "id": id.0, "at": [at.x, at.y], "distance": cm, "from": [from.x, from.y] });
        vec![Action::Exec(COMMAND.into(), p), Action::Status(String::new())]
    }

    /// The stretch of `line` from `from` for `cm` towards `at`, and its end (cm).
    fn stretch(line: &Line, from: Point, at: Point, cm: Option<f64>) -> Option<(BezPath, Point, f64)> {
        let w = way(line, from, at)?;
        let cm = cm.unwrap_or(w.long);
        let (end, parts) = along(line, &w.from, w.forwards, cm).ok()?;
        let mut path = BezPath::new();
        path.move_to(w.from.p);
        parts.iter().for_each(|s| path.curve_to(s.p1, s.p2, s.p3));
        Some((Affine::scale(PT_PER_CM) * path, end.p, cm))
    }

    fn measured(out: &mut Vec<Overlay>, line: &Line, from: Point, at: Point, cm: Option<f64>, says: bool) {
        out.extend(marks(line));
        if let Some((path, end, long)) = Self::stretch(line, from, at, cm) {
            if says {
                out.push(Overlay::Label { p: halfway(&path), text: format!("{long:.2} cm"), color: MEASURED });
            }
            out.push(Overlay::Path { path, color: MEASURED, width: 3.0, dashed: false });
            out.push(Overlay::Anchor { p: to_pt(end), color: MEASURED, filled: true, size: 8.0 });
        }
        out.push(Overlay::Anchor { p: to_pt(from), color: CAUGHT, filled: true, size: 9.0 });
    }
}

/// The place halfway along `path`.
fn halfway(path: &BezPath) -> Point {
    let all: Vec<_> = path.segments().collect();
    let mut left = 0.5 * all.iter().map(|s| s.arclen(1e-4)).sum::<f64>();
    for s in &all {
        let long = s.arclen(1e-4);
        if left <= long {
            return s.eval(s.inv_arclen(left, 1e-4));
        }
        left -= long;
    }
    all.last().map_or(Point::ZERO, |s| s.eval(1.0))
}

impl Tool for PointTool {
    fn id(&self) -> &'static str {
        ID
    }

    fn pointer(&mut self, cx: &ToolContext, ev: &PointerEvent) -> Vec<Action> {
        if !ev.pos.is_finite() {
            return vec![];
        }
        match ev.kind {
            PointerKind::Move => {
                self.hover = Some(ev.pos);
                vec![]
            }
            PointerKind::Down => {
                self.hover = Some(ev.pos);
                self.click(cx, ev.pos)
            }
            _ => vec![],
        }
    }

    fn secondary(&mut self, cx: &ToolContext, at: Point, _mods: Mods) -> Option<Vec<Action>> {
        change_kind(cx, at)
    }

    fn key(&mut self, cx: &ToolContext, key: ToolKey, _mods: Mods) -> Vec<Action> {
        match key {
            ToolKey::Enter => return self.confirm(),
            ToolKey::Backspace | ToolKey::Delete => {
                self.typed.pop();
            }
            ToolKey::Escape => {
                *self = Self { hover: self.hover, ..Self::default() };
                return vec![Action::Status(String::new())];
            }
            ToolKey::Digit(d) => return self.text_input(cx, &d.to_string()),
            _ => {}
        }
        vec![]
    }

    fn value_box_open(&self) -> bool {
        matches!(self.state, State::Ask { .. })
    }

    fn value_box_takes(&self, text: &str) -> bool {
        self.value_box_open() && text.chars().any(|c| c.is_ascii_digit() || matches!(c, ',' | '.'))
    }

    fn text_input(&mut self, _cx: &ToolContext, text: &str) -> Vec<Action> {
        if self.value_box_open() {
            let room = MAX_CHARS.saturating_sub(self.typed.len());
            self.typed.extend(text.chars().filter(|c| c.is_ascii_digit() || matches!(c, ',' | '.')).take(room));
        }
        vec![]
    }

    fn claims_key(&self, _cx: &ToolContext, key: ToolKey) -> bool {
        match self.state {
            State::Idle => false,
            State::From(_) => key == ToolKey::Escape,
            State::Ask { .. } => matches!(key, ToolKey::Escape | ToolKey::Enter | ToolKey::Backspace | ToolKey::Delete),
        }
    }

    fn ends_on_escape(&self, _cx: &ToolContext) -> bool {
        self.state != State::Idle
    }

    fn overlays(&self, cx: &ToolContext) -> Vec<Overlay> {
        let mut out = vec![];
        if let State::Ask { id, part, from, at, long } = self.state {
            let Some(line) = line_of(cx, id, part) else { return out };
            let cm = self.measure().filter(|_| !self.typed.is_empty());
            Self::measured(&mut out, &line, from, at, cm, false);
            let typed = !self.typed.is_empty();
            let invalid = typed && cm.is_none_or(|cm| Self::stretch(&line, from, at, Some(cm)).is_none());
            let text = if typed { self.typed.replace(',', ".") } else { format!("{long:.2}") };
            let cell = ValueCell { name: "Distance (cm)", text, typed, active: true, selected: !typed, invalid };
            // Beside the place that was clicked.
            let p = to_pt(at);
            out.push(Overlay::ValueBox { cells: vec![cell], from: p, to: p, room: None });
            return out;
        }
        let from = if let State::From(from) = self.state { Some(from) } else { None };
        let spot = self.hover.and_then(|p| spot(cx, p, from));
        match (&spot, from) {
            (Some(s), Some(from)) => Self::measured(&mut out, &s.on.line, from, s.p, None, true),
            (Some(s), None) => {
                out.extend(marks(&s.on.line));
                out.push(Overlay::Anchor { p: to_pt(s.p), color: CAUGHT, filled: s.caught, size: 8.0 });
            }
            (None, Some(from)) => out.push(Overlay::Anchor { p: to_pt(from), color: CAUGHT, filled: true, size: 9.0 }),
            (None, None) => {}
        }
        // What it caught on is ringed.
        if let Some(s) = spot.filter(|s| s.caught) {
            let ring = craft_geom::kurbo::Circle::new(to_pt(s.p), cx.tol(8.0));
            out.push(Overlay::Path {
                path: craft_geom::kurbo::Shape::to_path(&ring, 0.01),
                color: if s.new { MEASURED } else { CAUGHT },
                width: 1.5,
                dashed: false,
            });
        }
        out
    }

    fn cursor(&self, _cx: &ToolContext, _p: Point, _mods: Mods) -> Cursor {
        Cursor::Crosshair
    }

    /// `step`: what the next click does (`from`, `at`), or `distance` while the box is open; `distance`: what
    /// it says (cm).
    fn options(&self) -> Value {
        let (step, distance) = match self.state {
            State::Idle => ("from", None),
            State::From(_) => ("at", None),
            State::Ask { long, .. } => ("distance", if self.typed.is_empty() { Some(long) } else { self.measure() }),
        };
        json!({ "step": step, "distance": distance })
    }

    fn check_option(&self, key: &str, value: &Value) -> Result<(), String> {
        match key {
            "distance" if value.is_null() => Ok(()),
            "distance" => crate::option_check::number(key, value, 0.0, LONGEST),
            _ => Err(crate::option_check::unknown(key)),
        }
    }

    fn set_option(&mut self, key: &str, value: &Value) {
        if key == "distance" && self.value_box_open() {
            self.typed = value.as_f64().map_or_else(String::new, |v| v.to_string());
        }
    }

    fn deactivate(&mut self, _cx: &ToolContext) -> Vec<Action> {
        *self = Self::default();
        vec![]
    }

    fn history_moved(&mut self) {
        *self = Self { hover: self.hover, ..Self::default() };
    }
}
