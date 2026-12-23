//! The Divide Piece tool: divides a piece in two along a line. A drag from edge to edge divides it
//! straight. Let go inside the piece, the line goes on from click to click until it reaches the edge.
//! A click on a line drawn over the piece from edge to edge divides it along that line. A line through a
//! dart drawn on the piece takes the dart's legs as edges.
//!
//! After dividing, both new seams are measured, and a click on a corner of one makes it round.

use craft_geom::kurbo::{Affine, BezPath};
use craft_geom::{Point, Vec2};
use schnitt_kern::measure::is_corner;
use schnitt_kern::split::{self, Dart, Half, SplitError};
use schnitt_kern::{Line, Piece, measure};
use serde_json::{Value, json};
use vectorcraft_doc::NodeId;

use super::bridge::{self, Found, PT_PER_CM, to_cm, to_pt};
use super::pick::pieces_at;
use super::turn::leaves;
use crate::{Action, Cursor, Mods, Overlay, PointerEvent, PointerKind, Tool, ToolContext, ToolKey};

mod sewn;
use sewn::Sewn;

pub const ID: &str = "schnittSplit";
pub const COMMAND: &str = "schnitt.split";
/// The command that makes a corner round.
pub const ROUND: &str = "schnitt.round";
pub const START: &str = "Start the dividing line at the edge of a piece";
pub const GO_ON: &str = "Click where the line goes on, up to the edge. Esc drops it.";

const CUT: [u8; 3] = [0, 120, 215];
const BAD: [u8; 3] = [200, 30, 30];
/// How near the pointer must be to a drawn line (screen pixels).
const LINE_REACH: f64 = 6.0;
/// How far the ends of a drawn line may be off the edge (pt).
const END_REACH: f64 = 3.0;
/// How near a drawn line must come to both tips of a dart to run through it (cm).
const NEAR_TIP: f64 = 0.3;
/// How near the pointer a corner or tip, or else an edge, pulls the line's end (screen pixels).
const POINT_REACH: f64 = 12.0;
const EDGE_REACH: f64 = 8.0;

/// Where the pointer catches.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Catch {
    p: Point,
    corner: bool,
}

/// A line that is being drawn.
struct Drawing {
    found: Found,
    darts: Vec<Dart>,
    /// Its points so far (cm).
    points: Vec<Point>,
    end: Point,
    snapped: bool,
    pressed: bool,
    moved: bool,
    would: Result<Division, SplitError>,
}

/// What a line would do: where it runs, with the legs of the darts on its way.
struct Division {
    line: Line,
    seams: [BezPath; 2],
}

/// A drawn line that divides a piece.
struct Drawn {
    outline: NodeId,
    line: NodeId,
    seams: [BezPath; 2],
    halves: Box<[Half; 2]>,
}

pub struct SplitTool {
    drawing: Option<Box<Drawing>>,
    hover: Option<Catch>,
    drawn: Option<Drawn>,
    /// Where the button went down.
    pressed: Option<Point>,
    /// How far the smaller part moves away at least (cm).
    gap: f64,
    /// How far before and behind a corner its curve begins and ends (cm).
    round: f64,
    /// The seams made last.
    sewn: Sewn,
    /// What the panel's buttons ask for: the part whose corners become round.
    asked: Vec<usize>,
}

impl Default for SplitTool {
    fn default() -> Self {
        Self { drawing: None, hover: None, drawn: None, pressed: None, gap: 4.0, round: 3.0, sewn: Sewn::default(), asked: vec![] }
    }
}

/// Where `p` catches on the piece: on a corner or the tip of a dart, else on the edge.
fn catch_on(found: &Found, darts: &[Dart], p: Point, cx: &ToolContext) -> Option<Catch> {
    let at = to_cm(p);
    let near = |px: f64| cx.tol(px) / PT_PER_CM;
    let outline = &found.piece.outline;
    let corners = outline.nodes.iter().enumerate().filter(|(i, _)| is_corner(outline, *i)).map(|(_, n)| n.p);
    let nearest = corners.chain(darts.iter().flat_map(Dart::tips)).min_by(|a, b| a.distance(at).total_cmp(&b.distance(at)));
    if let Some(p) = nearest.filter(|q| q.distance(at) <= near(POINT_REACH)) {
        return Some(Catch { p, corner: true });
    }
    outline.nearest(at).filter(|n| n.distance <= near(EDGE_REACH)).map(|n| Catch { p: n.p, corner: false })
}

/// The piece whose edge is under the pointer, and where on it.
fn piece_at(cx: &ToolContext, p: Point) -> Option<(Found, Catch)> {
    let all = pieces_at(cx, p).filter_map(|f| catch_on(&f, &[], p, cx).map(|c| (f, c)));
    all.min_by(|a, b| to_pt(a.1.p).distance(p).total_cmp(&to_pt(b.1.p).distance(p)))
}

/// The direction from `a` to `b` in steps of 45 degrees, and how far `b` is along it.
fn straight(a: Point, b: Point) -> (Vec2, f64) {
    let step = std::f64::consts::FRAC_PI_4;
    let v = b - a;
    let way = (v.atan2() / step).round();
    // Upright and level exactly.
    let on = Vec2::from_angle(way * step);
    let exact = |v: f64| if v.abs() < 1e-9 { 0.0 } else { v };
    let on = Vec2::new(exact(on.x), exact(on.y));
    (on, v.dot(on))
}

/// Would `line` divide the piece? With both halves, without the lines on them.
fn halves(found: &Found, darts: &[Dart], line: &Line) -> Result<[Half; 2], SplitError> {
    let bare = Piece { outline: found.piece.outline.clone(), inner: vec![] };
    split::split_at_darts(&bare, line, END_REACH / PT_PER_CM, darts, NEAR_TIP)
}

/// The new seam of a half, on the page.
fn seam_path(half: &Half) -> BezPath {
    let n = half.piece.outline.nodes.len().max(1);
    let nodes = (half.seam.from..=half.seam.to).filter_map(|i| half.piece.outline.nodes.get(i % n).copied()).collect();
    Affine::scale(PT_PER_CM) * Line { nodes, closed: false }.to_path()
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
    let pieces: Vec<(Found, Vec<Dart>)> =
        if open.is_empty() { vec![] } else { pieces_at(cx, p).map(|f| (split::darts(&f.piece), f)).map(|(d, f)| (f, d)).collect() };
    open.iter().find_map(|(_, id, line)| {
        pieces.iter().find_map(|(f, darts)| {
            let line = split::trimmed(&f.piece.outline, line, END_REACH / PT_PER_CM)?;
            let halves = halves(f, darts, &line).ok()?;
            Some(Drawn { outline: f.outline, line: *id, seams: halves.each_ref().map(seam_path), halves: Box::new(halves) })
        })
    })
}

impl Drawing {
    fn new(found: Found, start: Point) -> Self {
        let darts = split::darts(&found.piece);
        Self { found, darts, points: vec![start], end: start, snapped: true, pressed: true, moved: false, would: Err(SplitError::NoLine) }
    }

    fn last(&self) -> Point {
        self.points.last().copied().unwrap_or(self.end)
    }

    /// Lead the line's end to the pointer; `level` keeps it upright, level or at 45 degrees.
    fn aim(&mut self, cx: &ToolContext, p: Point, level: bool) {
        let caught = if level { self.on_way(cx, p) } else { catch_on(&self.found, &self.darts, p, cx) };
        let free = || {
            let (way, far) = straight(self.last(), to_cm(p));
            if level { self.last() + way * far } else { to_cm(p) }
        };
        // Drawn out beyond the piece it ends at the edge.
        let end = caught.map(|c| c.p).or_else(|| leaves(&self.found.piece.outline, self.last(), free()));
        (self.end, self.snapped) = (end.unwrap_or_else(free), end.is_some());
        self.moved |= to_pt(self.last()).distance(p) >= cx.tol(POINT_REACH);
        self.would = self.divides(cx);
    }

    /// Where the straight way from the last point meets the edge or a tip near the pointer.
    fn on_way(&self, cx: &ToolContext, p: Point) -> Option<Catch> {
        let from = self.last();
        let (way, far) = straight(from, to_cm(p));
        let end = from + way * far;
        let near = |q: Point, px: f64| q.distance(end) <= cx.tol(px) / PT_PER_CM && q.distance(from) > 0.1;
        let outline = &self.found.piece.outline;
        let points = outline.nodes.iter().map(|n| n.p).chain(self.darts.iter().flat_map(Dart::tips));
        // A point counts as on the way when it is so near that nobody sees the line lean.
        let on = points.filter(|q| near(*q, POINT_REACH) && (*q - from).cross(way).abs() < 0.005);
        let nearest = |all: &mut dyn Iterator<Item = Point>| all.min_by(|a, b| a.distance(end).total_cmp(&b.distance(end)));
        if let Some(p) = nearest(&mut on.into_iter()) {
            return Some(Catch { p, corner: true });
        }
        let ray = craft_geom::kurbo::Line::new(from + way * 0.1, end + way * (cx.tol(POINT_REACH) / PT_PER_CM));
        let hits = outline.iter_segments().flat_map(|s| schnitt_kern::meet::hits(&s, ray)).map(|h| ray.p0.lerp(ray.p1, h.on_line));
        nearest(&mut hits.filter(|q| near(*q, POINT_REACH))).map(|p| Catch { p, corner: false })
    }

    fn divides(&self, cx: &ToolContext) -> Result<Division, SplitError> {
        let line = Line::polyline(self.points.iter().copied().chain([self.end]));
        // Near both tips of a dart the line is led through them.
        let line = split::through_tips(&self.found.piece, &line, &self.darts, cx.tol(POINT_REACH) / PT_PER_CM);
        let halves = halves(&self.found, &self.darts, &line)?;
        Ok(Division { line, seams: halves.each_ref().map(seam_path) })
    }

    /// The line ends inside the piece, so it can go on.
    fn goes_on(&self) -> bool {
        matches!(self.would, Err(SplitError::EndInside)) && schnitt_kern::shape::inside(&self.found.piece.outline.to_path(), self.end)
    }
}

impl SplitTool {
    /// Divide along the line drawn, once it runs from edge to edge.
    fn divide(&mut self) -> Option<Vec<Action>> {
        let d = self.drawing.as_ref()?;
        let line = &d.would.as_ref().ok()?.line;
        let points: Vec<[f64; 2]> = line.nodes.iter().map(|n| to_pt(n.p)).map(|p| [p.x, p.y]).collect();
        let p = json!({ "id": d.found.outline.0, "points": points, "gap": self.gap });
        self.sewn.expect(d.found.outline, halves(&d.found, &d.darts, line).ok()?);
        self.drawing = None;
        Some(vec![Action::Exec(COMMAND.into(), p)])
    }

    /// The button is let go at `p`, or a click added there, while a line is drawn.
    fn next_point(&mut self, cx: &ToolContext, p: Point, level: bool) -> Vec<Action> {
        let Some(d) = &mut self.drawing else { return vec![] };
        d.aim(cx, p, level);
        d.pressed = false;
        if d.last().distance(d.end) < 1e-3 {
            return vec![];
        }
        if d.goes_on() {
            d.points.push(d.end);
            return vec![Action::Status(GO_ON.into())];
        }
        if let Some(acts) = self.divide() {
            return acts;
        }
        let Some(d) = &self.drawing else { return vec![] };
        let why = d.would.as_ref().err().map(ToString::to_string).unwrap_or_default();
        // A first stretch that does nothing is no beginning.
        if d.points.len() < 2 {
            self.drawing = None;
        }
        vec![Action::Status(why)]
    }

    /// A press that didn't move.
    fn click(&mut self, cx: &ToolContext, p: Point) -> Vec<Action> {
        // Drawn on from a line inside the piece: that is no click on this line.
        let away = self.pressed.take().is_some_and(|q| q.distance(p) >= cx.tol(POINT_REACH));
        if !away && let Some((outline, corner)) = self.sewn.corner_at(cx, p) {
            self.drawn = None;
            return self.make_round(cx, outline, &[corner]);
        }
        match self.drawn.take() {
            Some(_) if away => vec![Action::Status(START.into())],
            Some(d) => {
                self.sewn.expect(d.outline, *d.halves);
                vec![Action::Exec(COMMAND.into(), json!({ "id": d.outline.0, "line": d.line.0, "gap": self.gap, "reach": END_REACH }))]
            }
            None => vec![],
        }
    }

    fn make_round(&mut self, cx: &ToolContext, outline: NodeId, corners: &[Point]) -> Vec<Action> {
        self.sewn.remember(cx);
        let corners: Vec<[f64; 2]> = corners.iter().map(|c| to_pt(*c)).map(|p| [p.x, p.y]).collect();
        vec![Action::Exec(ROUND.into(), json!({ "id": outline.0, "corners": corners, "reach": self.round }))]
    }
}

impl Tool for SplitTool {
    fn id(&self) -> &'static str {
        ID
    }

    fn busy(&self) -> bool {
        self.drawing.as_ref().is_some_and(|d| d.pressed)
    }

    fn pointer(&mut self, cx: &ToolContext, ev: &PointerEvent) -> Vec<Action> {
        if !ev.pos.is_finite() {
            return vec![];
        }
        let level = ev.mods.shift;
        if self.drawing.as_ref().is_some_and(|d| cx.doc.node(d.found.outline).is_none()) {
            self.drawing = None;
        }
        if let Some(d) = &mut self.drawing {
            match ev.kind {
                PointerKind::Move | PointerKind::Drag => d.aim(cx, ev.pos, level),
                PointerKind::Down => {
                    d.pressed = true;
                    d.aim(cx, ev.pos, level);
                }
                PointerKind::Up => {
                    d.aim(cx, ev.pos, level);
                    if d.moved {
                        self.pressed = None;
                        return self.next_point(cx, ev.pos, level);
                    }
                    self.drawing = None;
                    return self.click(cx, ev.pos);
                }
                PointerKind::DoubleClick | PointerKind::TripleClick => {}
            }
            return vec![];
        }
        match ev.kind {
            PointerKind::Move => {
                self.hover = piece_at(cx, ev.pos).map(|(_, c)| c);
                self.sewn.hover(cx, ev.pos);
                // A corner of the new seam goes before a line it lies on.
                self.drawn = drawn_at(cx, ev.pos).filter(|_| !self.sewn.on_corner());
                vec![]
            }
            PointerKind::Down => {
                self.pressed = Some(ev.pos);
                self.drawn = drawn_at(cx, ev.pos);
                self.drawing = piece_at(cx, ev.pos).map(|(found, at)| Box::new(Drawing::new(found, at.p)));
                self.hover = None;
                if self.drawing.is_none() && self.drawn.is_none() { vec![Action::Status(START.into())] } else { vec![] }
            }
            PointerKind::Up => self.click(cx, ev.pos),
            _ => vec![],
        }
    }

    fn key(&mut self, _cx: &ToolContext, key: ToolKey, _mods: Mods) -> Vec<Action> {
        match (key, &mut self.drawing) {
            (ToolKey::Escape, Some(_)) => {
                self.drawing = None;
                vec![Action::Status(String::new())]
            }
            (ToolKey::Escape, None) => {
                self.drawn = None;
                self.sewn = Sewn::default();
                vec![]
            }
            (ToolKey::Enter, Some(d)) if !d.pressed => {
                let why = d.would.as_ref().err().map(ToString::to_string);
                self.divide().unwrap_or_else(|| why.map(Action::Status).into_iter().collect())
            }
            (ToolKey::Backspace | ToolKey::Delete, Some(d)) if !d.pressed => {
                d.points.pop();
                if d.points.is_empty() {
                    self.drawing = None;
                }
                vec![]
            }
            _ => vec![],
        }
    }

    fn claims_key(&self, _cx: &ToolContext, key: ToolKey) -> bool {
        match key {
            ToolKey::Enter | ToolKey::Backspace | ToolKey::Delete => self.drawing.is_some(),
            ToolKey::Escape => self.drawing.is_some() || self.sewn.is_some(),
            _ => false,
        }
    }

    fn ends_on_escape(&self, _cx: &ToolContext) -> bool {
        self.drawing.is_some() || self.sewn.is_some()
    }

    fn overlays(&self, cx: &ToolContext) -> Vec<Overlay> {
        let anchor = |c: Point, filled, color| Overlay::Anchor { p: to_pt(c), color, filled, size: 7.0 };
        // Measured again whatever is drawn, for the panel.
        let sewn = self.sewn.overlays(cx);
        let seams = |all: &[BezPath; 2]| all.clone().map(|path| Overlay::Path { path, color: CUT, width: 2.5, dashed: false }).to_vec();
        if let Some(d) = self.drawing.as_ref().filter(|d| d.moved) {
            let color = if d.would.is_ok() || d.goes_on() { CUT } else { BAD };
            let mut out = match &d.would {
                Ok(would) => seams(&would.seams),
                Err(_) => d
                    .points
                    .windows(2)
                    .filter_map(|w| Some((*w.first()?, *w.last()?, false)))
                    .chain([(d.last(), d.end, true)])
                    .map(|(a, b, dashed)| Overlay::Path { path: super::turn::line(to_pt(a), to_pt(b)), color, width: 2.0, dashed })
                    .collect(),
            };
            out.extend(d.points.iter().map(|p| anchor(*p, true, CUT)));
            if d.snapped {
                out.push(anchor(d.end, true, color));
            }
            return out;
        }
        if let Some(d) = &self.drawn {
            return seams(&d.seams);
        }
        let mut out = sewn;
        out.extend(self.hover.map(|c| anchor(c.p, c.corner, CUT)));
        out
    }

    fn cursor(&self, _cx: &ToolContext, _p: Point, _mods: Mods) -> Cursor {
        let hand = self.drawing.as_ref().is_none_or(|d| !d.moved) && (self.drawn.is_some() || self.sewn.on_corner());
        if hand { Cursor::Hand } else { Cursor::Crosshair }
    }

    /// `gap`: how far the smaller part moves away at least (cm); `round`: how far from a corner its curve
    /// begins (cm). `sewn`: the seams made last, each with its length, the one before it was rounded, and
    /// what the seams of the outline it runs along are clicked at. `do` rounds the corners of one.
    fn options(&self) -> Value {
        json!({ "gap": self.gap, "round": self.round, "points": self.drawing.as_ref().map_or(0, |d| d.points.len()), "sewn": self.sewn.describe() })
    }

    fn check_option(&self, key: &str, value: &Value) -> Result<(), String> {
        match key {
            "gap" => crate::option_check::number(key, value, 0.0, 1_000.0),
            "round" => crate::option_check::number(key, value, 0.1, 100.0),
            "do" if part(value).is_some() => Ok(()),
            "do" => Err("`do` must be \"round1\" or \"round2\"".into()),
            _ => Err(crate::option_check::unknown(key)),
        }
    }

    fn set_option(&mut self, key: &str, value: &Value) {
        match (key, value.as_f64()) {
            ("gap", Some(v)) => self.gap = v.clamp(0.0, 1_000.0),
            ("round", Some(v)) => self.round = v.clamp(0.1, 100.0),
            ("do", _) => self.asked.extend(part(value)),
            _ => {}
        }
    }

    fn options_set(&mut self, cx: &ToolContext) -> Vec<Action> {
        let mut out = vec![];
        for i in std::mem::take(&mut self.asked) {
            if let Some((outline, corners)) = self.sewn.corners(cx, i).filter(|(_, c)| !c.is_empty()) {
                out.extend(self.make_round(cx, outline, &corners));
            }
        }
        out
    }

    /// The command answers with the new part.
    fn drew(&mut self, cx: &ToolContext, id: NodeId) {
        self.sewn.made(cx, id);
    }

    fn deactivate(&mut self, _cx: &ToolContext) -> Vec<Action> {
        *self = Self { gap: self.gap, round: self.round, ..Self::default() };
        vec![]
    }

    fn history_moved(&mut self) {
        self.drawing = None;
        self.drawn = None;
        self.sewn.moved();
    }
}

fn part(value: &Value) -> Option<usize> {
    match value.as_str()? {
        "round1" => Some(0),
        "round2" => Some(1),
        _ => None,
    }
}

/// The length of a seam of a half (cm).
fn length_of(half: &Half) -> f64 {
    schnitt_kern::seam::length(&half.piece.outline, half.seam)
}

fn area_of(half: &Half) -> f64 {
    measure::area(&half.piece.outline)
}
