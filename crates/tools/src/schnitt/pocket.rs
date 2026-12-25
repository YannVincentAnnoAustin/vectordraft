//! The Pocket tool. For a pocket that is cut into the piece or sewn on it, a drag gives where the opening
//! begins and which way it runs. An opening at the front goes from a place on the waist to one on the side
//! seam, and one in a seam along the seam clicked: both stay as a preview while the measures change, and
//! Enter draws them. Everything is free once it is drawn.

use std::cell::RefCell;

use craft_geom::kurbo::Affine;
use craft_geom::{Point, Vec2};
use schnitt_kern::measure::{length, seams};
use schnitt_kern::pocket::{At, Corner, Made, STANDS_OUT, Settings, What, pocket};
/// What the panel shows.
pub use schnitt_kern::pocket::{Field, Kind, Tick};
use schnitt_kern::{Line, shape};
use serde_json::{Map, Value, json};
use vectorcraft_doc::NodeId;

use super::bridge::{self, Found, PT_PER_CM, to_cm, to_pt};
use super::marks::NO_PIECE;
use super::pick::{path_of, pieces_at, seam_at};
use crate::{Action, Cursor, Mods, Overlay, PointerEvent, PointerKind, Tool, ToolContext, ToolKey, option_check};

pub mod place;
use place::{between, corner_at, down_of};

pub const ID: &str = "schnittPocket";
pub const COMMAND: &str = "schnitt.pocket";
pub const NO_WAIST: &str = "Click the waist first, then the side seam beside it";
pub const NO_SEAM: &str = "Click the seam the pocket goes into";

/// What changes on the piece, and what is cut for the pocket.
const ON_PIECE: [u8; 3] = [0, 120, 215];
const OWN: [u8; 3] = [230, 90, 20];
/// A press that moves farther is a drag (screen pixels).
const DRAG: f64 = 12.0;
/// How near a press must be to a corner or an end of the opening to mean it (screen pixels).
const POINT: f64 = 9.0;
/// Two places nearer than this are the same one (cm).
const SAME: f64 = 1e-3;

/// Where a pocket goes (cm).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Place {
    Opening {
        start: Point,
        along: Vec2,
    },
    /// Over this corner of the piece; how far from it the opening begins and ends is a measure.
    Corner(Point),
    /// In the seam with this number, found again by its ends when the document changes.
    Seam {
        index: usize,
        ends: [Point; 2],
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Placed {
    piece: NodeId,
    at: Place,
}

/// What a pocket would be like.
struct Would {
    made: Made,
    /// Where the opening begins and ends, at the front.
    ends: Option<[Point; 2]>,
}

/// What was clicked, and the pocket it would give for the document of `revision`.
#[derive(Default)]
struct State {
    revision: Option<(u64, u64)>,
    /// The place clicked on the waist, until there is one on the side seam.
    first: Option<(NodeId, Point)>,
    placed: Option<Placed>,
    would: Option<Result<Would, String>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Ask {
    Draw,
    Clear,
}

pub struct PocketTool {
    /// The kind chosen, with its measures and what belongs to it.
    now: Settings,
    /// The other kinds that were chosen before, with what was set for them.
    others: Vec<Settings>,
    state: RefCell<State>,
    /// Where the pointer is: a pocket there, and how far from the corner it would begin and end.
    trial: Option<(Placed, Option<[f64; 2]>)>,
    hover: Option<(NodeId, usize)>,
    pressed: Option<Point>,
    /// The end of the opening that is dragged: 0 at the waist, 1 at the side seam.
    held: Option<usize>,
    asked: Option<Ask>,
    /// What was set since the document was looked at, and what the measures were before: it goes for the
    /// kind that is chosen with it.
    set: Vec<(String, Value)>,
    before: Option<Settings>,
}

impl Default for PocketTool {
    fn default() -> Self {
        Self {
            now: Settings::of(Kind::default()),
            others: vec![],
            state: RefCell::default(),
            trial: None,
            hover: None,
            pressed: None,
            held: None,
            asked: None,
            set: vec![],
            before: None,
        }
    }
}

/// The direction from `a` to `b`: with Shift in steps of 45 degrees.
fn direction(a: Point, b: Point, shift: bool) -> Vec2 {
    let v = b - a;
    if !shift {
        return v;
    }
    let step = std::f64::consts::FRAC_PI_4;
    Vec2::from_angle((v.atan2() / step).round() * step)
}

fn found(cx: &ToolContext, outline: NodeId) -> Option<Found> {
    bridge::piece_of(cx.doc, outline).filter(|f| f.outline == outline)
}

/// Full millimetres, as a person types them.
fn millimetres(cm: f64) -> f64 {
    (cm * 10.0).round() / 10.0
}

/// The pocket `set` at a place of the piece, or why there is none.
fn would(cx: &ToolContext, p: &Placed, set: &Settings) -> Option<Result<Would, String>> {
    let f = found(cx, p.piece)?;
    let down = down_of(cx.doc, &f);
    let mut corner: Option<Corner> = None;
    let at = match p.at {
        Place::Opening { start, along } => At::Opening { start, along },
        Place::Seam { index, ends } => {
            let same = |s: &schnitt_kern::measure::Seam| s.start.distance(ends[0]) < SAME && s.end.distance(ends[1]) < SAME;
            seams(&f.piece.outline).get(index).filter(|s| same(s))?;
            At::Seam(index)
        }
        Place::Corner(c) => {
            let (found, at) = corner_at(&f.piece, c, down).ok().filter(|(found, _)| found.point().distance(c) < SAME)?;
            corner = Some(found);
            at
        }
    };
    let ends = corner.and_then(|c| Some([c.on_waist(set.get(Field::Waist))?, c.on_side(set.get(Field::Side))?]));
    Some(pocket(&f.piece, at, set, down).map(|made| Would { made, ends }).map_err(|e| e.to_string()))
}

impl PocketTool {
    /// Work out the pocket again when the document, a measure or the pointer changed.
    fn refresh(&self, cx: &ToolContext) {
        let mut state = self.state.borrow_mut();
        if state.revision == Some(cx.revision) {
            return;
        }
        state.revision = Some(cx.revision);
        // A piece that is gone or has changed there has no place for it any more.
        let on = |(id, p): &(NodeId, Point)| found(cx, *id).and_then(|f| f.piece.outline.nearest(*p)).is_some_and(|n| n.distance < SAME);
        state.first = state.first.take().filter(on);
        let here = state.placed.as_ref().and_then(|p| would(cx, p, &self.now));
        if here.is_none() {
            state.placed = None;
        }
        state.would = match &self.trial {
            Some((p, cm)) => {
                let mut set = self.now.clone();
                for (field, cm) in [Field::Waist, Field::Side].into_iter().zip(cm.iter().flatten()) {
                    set.set(field, *cm);
                }
                would(cx, p, &set)
            }
            None => here,
        };
    }

    fn look_again(&mut self) {
        self.state.get_mut().revision = None;
    }

    /// Leave what was clicked.
    fn clear(&mut self) {
        *self.state.get_mut() = State::default();
        (self.trial, self.pressed, self.held) = (None, None, None);
    }

    /// The pocket goes there, and stays a preview until it is drawn.
    fn put(&mut self, cx: &ToolContext, piece: NodeId, at: Place) -> Vec<Action> {
        self.trial = None;
        *self.state.get_mut() = State { placed: Some(Placed { piece, at }), ..State::default() };
        vec![Action::Status(self.remark(cx).unwrap_or_default())]
    }

    fn remark(&self, cx: &ToolContext) -> Option<String> {
        self.refresh(cx);
        match self.state.borrow().would.as_ref()? {
            Ok(w) => w.made.stands_out.then(|| STANDS_OUT.to_owned()),
            Err(e) => Some(e.clone()),
        }
    }

    /// The opening goes from `a` to `b`, on two seams of the piece.
    fn open(&mut self, cx: &ToolContext, piece: NodeId, a: Point, b: Point) -> Vec<Action> {
        let Some(f) = found(cx, piece) else { return vec![] };
        match between(&f.piece, a, b, down_of(cx.doc, &f)) {
            Ok((corner, [waist, side])) => {
                let set = &mut self.now;
                set.set(Field::Waist, millimetres(waist));
                set.set(Field::Side, millimetres(side));
                self.put(cx, piece, Place::Corner(corner))
            }
            Err(e) => vec![Action::Status(e.to_string())],
        }
    }

    /// What the pointer at `p` would give.
    fn try_at(&self, cx: &ToolContext, p: Point) -> Option<(Placed, Option<[f64; 2]>)> {
        let state = self.state.borrow();
        if self.now.kind == Kind::InSeam {
            let at = seam_at(cx, p).filter(|_| state.placed.is_none())?;
            return Some((Placed { piece: at.found.outline, at: in_seam(&at.found, at.index)? }, None));
        }
        let (piece, first) = state.first?;
        let f = seam_at(cx, p).map(|s| s.found).filter(|f| f.outline == piece)?;
        let (corner, [waist, side]) = between(&f.piece, first, to_cm(p), down_of(cx.doc, &f)).ok()?;
        Some((Placed { piece, at: Place::Corner(corner) }, Some([millimetres(waist), millimetres(side)])))
    }

    fn end_at(&self, cx: &ToolContext, p: Point) -> Option<usize> {
        let state = self.state.borrow();
        let ends = state.placed.as_ref().and(state.would.as_ref())?.as_ref().ok()?.ends?;
        ends.iter().position(|e| to_pt(*e).distance(p) <= cx.tol(POINT))
    }

    /// Drag an end of the opening along its seam.
    fn drag_end(&mut self, cx: &ToolContext, end: usize, p: Point) {
        self.refresh(cx);
        let set = &self.now;
        let state = self.state.borrow();
        let Some(Placed { piece, at: Place::Corner(corner) }) = state.placed else { return };
        let Some(f) = found(cx, piece) else { return };
        let down = down_of(cx.doc, &f);
        let Ok((c, _)) = corner_at(&f.piece, corner, down) else { return };
        let Some((waist, side)) = c.on_waist(set.get(Field::Waist)).zip(c.on_side(set.get(Field::Side))) else { return };
        let ends = if end == 0 { [to_cm(p), side] } else { [waist, to_cm(p)] };
        let new = between(&f.piece, ends[0], ends[1], down).ok().filter(|(now, _)| now.distance(corner) < SAME);
        drop(state);
        if let Some((_, cm)) = new {
            let set = &mut self.now;
            let (field, cm) = if end == 0 { (Field::Waist, cm[0]) } else { (Field::Side, cm[1]) };
            set.set(field, millimetres(cm));
            self.look_again();
        }
    }

    fn press(&mut self, cx: &ToolContext, ev: &PointerEvent) -> Vec<Action> {
        self.refresh(cx);
        let p = ev.pos;
        self.trial = None;
        if self.now.kind.is_drawn() {
            let on = |f: &Found| shape::inside(&f.piece.outline.to_path(), to_cm(p));
            let at = Place::Opening { start: to_cm(p), along: Vec2::new(1.0, 0.0) };
            self.trial = pieces_at(cx, p).find(on).map(|f| (Placed { piece: f.outline, at }, None));
            self.look_again();
            return if self.trial.is_none() { vec![Action::Status(NO_PIECE.into())] } else { vec![] };
        }
        self.held = self.end_at(cx, p);
        if self.held.is_some() {
            return vec![];
        }
        self.look_again();
        let Some(at) = seam_at(cx, p) else {
            return vec![Action::Status(if self.now.kind == Kind::InSeam { NO_SEAM } else { NO_WAIST }.into())];
        };
        let piece = at.found.outline;
        if self.now.kind == Kind::InSeam {
            return in_seam(&at.found, at.index).map(|place| self.put(cx, piece, place)).unwrap_or_default();
        }
        let Some(q) = at.found.piece.outline.nearest(to_cm(p)).map(|n| n.p) else { return vec![] };
        if let Some((_, first)) = self.state.get_mut().first.filter(|(id, _)| *id == piece) {
            return self.open(cx, piece, first, q);
        }
        // On the corner itself it opens as far from there as was typed.
        let corner = corner_at(&at.found.piece, q, down_of(cx.doc, &at.found)).map(|(c, _)| c.point());
        if let Some(corner) = corner.ok().filter(|c| to_pt(*c).distance(p) <= cx.tol(POINT)) {
            return self.put(cx, piece, Place::Corner(corner));
        }
        *self.state.get_mut() = State { first: Some((piece, q)), ..State::default() };
        self.pressed = Some(p);
        vec![Action::Status(String::new())]
    }

    fn release(&mut self, cx: &ToolContext, ev: &PointerEvent) -> Vec<Action> {
        let pressed = self.pressed.take();
        if self.now.kind.is_drawn() {
            let Some((placed, _)) = self.trial.take() else { return vec![] };
            self.look_again();
            return vec![Action::Exec(COMMAND.into(), self.params(&placed))];
        }
        if self.held.take().is_some() {
            return vec![Action::Status(self.remark(cx).unwrap_or_default())];
        }
        let far = pressed.is_some_and(|p| p.distance(ev.pos) >= cx.tol(DRAG));
        let Some((piece, first)) = self.state.get_mut().first.filter(|_| far) else { return vec![] };
        self.trial = None;
        self.look_again();
        // Let go beside a seam, the click on the waist stays.
        let end = seam_at(cx, ev.pos).filter(|s| s.found.outline == piece);
        end.map(|_| self.open(cx, piece, first, to_cm(ev.pos))).unwrap_or_default()
    }

    /// What the command takes for the pocket at `p`.
    fn params(&self, p: &Placed) -> Value {
        let mut out = self.values();
        let mut put = |key: &str, v: Value| {
            out.insert(key.into(), v);
        };
        put("id", json!(p.piece.0));
        let page = |p: Point| json!([to_pt(p).x, to_pt(p).y]);
        match p.at {
            Place::Opening { start, along } => {
                put("start", page(start));
                put("along", json!([along.x, along.y]));
            }
            Place::Corner(c) => put("corner", page(c)),
            Place::Seam { index, .. } => put("seam", json!(index)),
        }
        Value::Object(out)
    }

    /// The kind, the measures that matter for it with what is ticked, and the ticks.
    fn values(&self) -> Map<String, Value> {
        let set = &self.now;
        let mut out = Map::new();
        out.insert("kind".into(), json!(set.kind.key()));
        out.extend(set.fields().map(|(f, v)| (f.key().to_owned(), json!(v))));
        out.extend(set.ticks().map(|(t, on)| (t.key().to_owned(), json!(on))));
        out
    }

    fn draw(&mut self, cx: &ToolContext) -> Vec<Action> {
        self.trial = None;
        self.look_again();
        self.refresh(cx);
        let state = self.state.get_mut();
        let Some(placed) = state.placed else {
            return vec![Action::Status(if self.now.kind == Kind::InSeam { NO_SEAM } else { NO_WAIST }.into())];
        };
        if let Some(Err(e)) = &state.would {
            return vec![Action::Status(e.clone())];
        }
        let p = self.params(&placed);
        self.clear();
        vec![Action::Exec(COMMAND.into(), p)]
    }

    /// Take another kind of pocket, with the measures it had. Between openings at the front the place stays.
    fn take_kind(&mut self, kind: Kind) {
        if kind == self.now.kind {
            return;
        }
        if let Some(before) = self.before.take() {
            self.now = before;
        }
        let old = self.now.clone();
        let at = self.others.iter().position(|s| s.kind == kind);
        self.now = at.map_or_else(|| Settings::of(kind), |i| self.others.swap_remove(i));
        self.others.push(old.clone());
        let placed = self.state.get_mut().placed.is_some();
        if kind.is_front() && old.kind.is_front() {
            for field in [Field::Waist, Field::Side].into_iter().filter(|_| placed) {
                self.now.set(field, old.get(field));
            }
        } else {
            self.clear();
        }
        self.hover = None;
        for (key, value) in std::mem::take(&mut self.set) {
            if key != "kind" {
                self.set_option(&key, &value);
            }
        }
    }
}

fn in_seam(f: &Found, index: usize) -> Option<Place> {
    let s = *seams(&f.piece.outline).get(index)?;
    Some(Place::Seam { index, ends: [s.start, s.end] })
}

fn ask(value: &Value) -> Option<Ask> {
    match value.as_str()? {
        "draw" => Some(Ask::Draw),
        "clear" => Some(Ask::Clear),
        _ => None,
    }
}

/// The lines of a pocket over the piece: what changes there, then what is cut for it, each where it lies.
fn preview(w: &Would, drawing: Option<Vec2>) -> Vec<Overlay> {
    let line = |l: &Line, color, width, dashed| Overlay::Path { path: Affine::scale(PT_PER_CM) * l.to_path(), color, width, dashed };
    let mut out = vec![];
    out.extend(w.made.rest.iter().map(|r| line(&r.piece.outline, ON_PIECE, 2.0, false)));
    let drawn: Vec<&Line> = w.made.drawn.iter().flat_map(|(_, l)| l).collect();
    for part in &w.made.parts {
        let mut own = part.outline.clone();
        // The strip for a welt has no place on the piece: it is shown over the opening.
        if let (What::Strip, Some(along), Some((_, welts))) = (part.what, drawing, w.made.drawn.first()) {
            use craft_geom::kurbo::Shape;
            let middle = |l: &Line| l.to_path().bounding_box().center().to_vec2();
            let to = welts.first().map(middle).unwrap_or_default();
            own = own.turned(Affine::translate(to) * Affine::rotate(along.atan2()) * Affine::translate(-middle(&own)));
        }
        // The bag of a welt pocket is turned upright to be cut.
        let turned = part.what == What::Bag && drawing.is_some();
        if !turned && !drawn.contains(&&own) {
            out.push(line(&own, OWN, 1.5, false));
        }
        out.extend(part.lines.iter().filter(|_| !turned).map(|(_, l)| line(l, OWN, 1.0, true)));
    }
    for (what, lines) in &w.made.drawn {
        let behind = !matches!(what, What::Welts | What::SingleWelt | What::Flap | What::Patch | What::Opening);
        out.extend(lines.iter().map(|l| line(l, ON_PIECE, if behind { 1.5 } else { 2.0 }, behind)));
    }
    for p in w.ends.iter().flatten() {
        out.push(Overlay::Anchor { p: to_pt(*p), color: ON_PIECE, filled: true, size: 8.0 });
    }
    if let Some(open) = &w.made.opening {
        use craft_geom::kurbo::ParamCurve;
        let middle = open.segment(open.segments() / 2).map(|s| s.eval(if open.segments() > 1 { 0.0 } else { 0.5 })).unwrap_or_default();
        out.push(Overlay::Measure { p: to_pt(middle), text: format!("{:.2} cm", length(open)) });
    }
    out
}

impl Tool for PocketTool {
    fn id(&self) -> &'static str {
        ID
    }

    fn busy(&self) -> bool {
        self.held.is_some() || (self.now.kind.is_drawn() && self.trial.is_some())
    }

    fn pointer(&mut self, cx: &ToolContext, ev: &PointerEvent) -> Vec<Action> {
        if !ev.pos.is_finite() {
            return vec![];
        }
        match ev.kind {
            PointerKind::Down => return self.press(cx, ev),
            PointerKind::Up => {
                if self.now.kind.is_drawn() {
                    self.aim(cx, ev);
                }
                return self.release(cx, ev);
            }
            PointerKind::Drag if self.now.kind.is_drawn() => self.aim(cx, ev),
            PointerKind::Drag if self.held.is_some() => {
                if let Some(end) = self.held {
                    self.drag_end(cx, end, ev.pos);
                }
            }
            PointerKind::Move | PointerKind::Drag if !self.now.kind.is_drawn() => {
                self.refresh(cx);
                self.hover = seam_at(cx, ev.pos).map(|s| (s.found.outline, s.index));
                let trial = self.try_at(cx, ev.pos);
                if trial != self.trial {
                    self.trial = trial;
                    self.look_again();
                }
            }
            _ => {}
        }
        vec![]
    }

    fn key(&mut self, cx: &ToolContext, key: ToolKey, _mods: Mods) -> Vec<Action> {
        match key {
            ToolKey::Enter if self.state.borrow().placed.is_some() => self.draw(cx),
            ToolKey::Escape => {
                self.clear();
                vec![]
            }
            _ => vec![],
        }
    }

    fn claims_key(&self, cx: &ToolContext, key: ToolKey) -> bool {
        match key {
            ToolKey::Escape => self.ends_on_escape(cx),
            ToolKey::Enter => self.state.borrow().placed.is_some(),
            _ => false,
        }
    }

    fn ends_on_escape(&self, _cx: &ToolContext) -> bool {
        let state = self.state.borrow();
        state.placed.is_some() || state.first.is_some()
    }

    fn overlays(&self, cx: &ToolContext) -> Vec<Overlay> {
        self.refresh(cx);
        let state = self.state.borrow();
        let mut out = vec![];
        // The seam a click would take.
        if let Some((id, index)) = self.hover.filter(|_| state.placed.is_none())
            && let Some(f) = found(cx, id)
            && let Some(s) = seams(&f.piece.outline).get(index)
        {
            out.push(Overlay::Path { path: path_of(&f.piece.outline, s), color: ON_PIECE, width: 3.0, dashed: false });
        }
        if let Some((_, p)) = state.first {
            out.push(Overlay::Anchor { p: to_pt(p), color: ON_PIECE, filled: true, size: 8.0 });
        }
        let along = self.trial.as_ref().and_then(|(p, _)| match p.at {
            Place::Opening { along, .. } if self.now.kind == Kind::Welt => Some(along),
            _ => None,
        });
        out.extend(state.would.iter().flatten().flat_map(|w| preview(w, along)));
        out
    }

    fn cursor(&self, cx: &ToolContext, p: Point, _mods: Mods) -> Cursor {
        if !self.now.kind.is_drawn() && (self.hover.is_some() || self.end_at(cx, p).is_some()) { Cursor::Hand } else { Cursor::Crosshair }
    }

    /// `kind`, the measures that matter for it (cm) and what belongs to it, as the command takes them;
    /// `first`: the waist was clicked; `placed`: the pocket has its place and can be drawn; then `opening`:
    /// how long its edge is (cm), `error`: why it can't be drawn, or `warning`.
    fn options(&self) -> Value {
        let state = self.state.borrow();
        let mut out = self.values();
        out.insert("first".into(), json!(state.first.is_some()));
        out.insert("placed".into(), json!(state.placed.is_some()));
        match state.would.as_ref().filter(|_| state.placed.is_some()) {
            Some(Ok(w)) => {
                if let Some(open) = &w.made.opening {
                    out.insert("opening".into(), json!(length(open)));
                }
                if w.made.stands_out {
                    out.insert("warning".into(), json!(STANDS_OUT));
                }
            }
            Some(Err(e)) => {
                out.insert("error".into(), json!(e));
            }
            None => {}
        }
        Value::Object(out)
    }

    fn check_option(&self, key: &str, value: &Value) -> Result<(), String> {
        if let Some(field) = Field::from_key(key) {
            let (least, most) = field.range();
            return option_check::number(key, value, least, most);
        }
        match key {
            "kind" => option_check::one_of(key, value, &Kind::ALL.map(Kind::key)),
            "do" if ask(value).is_some() => Ok(()),
            "do" => Err("`do` must be \"draw\" or \"clear\"".into()),
            _ if Tick::from_key(key).is_none() => Err(option_check::unknown(key)),
            _ if value.is_boolean() => Ok(()),
            _ => Err(format!("`{key}` must be true or false")),
        }
    }

    /// A measure or part of another kind of pocket would be set to no effect.
    fn check_options(&self, values: &Map<String, Value>) -> Result<(), String> {
        values.iter().try_for_each(|(k, v)| self.check_option(k, v))?;
        let kind = values.get("kind").and_then(Value::as_str).and_then(Kind::from_key).unwrap_or(self.now.kind);
        values.keys().try_for_each(|k| kind.takes(k))
    }

    fn set_option(&mut self, key: &str, value: &Value) {
        if self.set.is_empty() {
            self.before = Some(self.now.clone());
        }
        self.set.push((key.to_owned(), value.clone()));
        if let (Some(field), Some(v)) = (Field::from_key(key), value.as_f64()) {
            self.now.set(field, v);
        }
        if let (Some(tick), Some(on)) = (Tick::from_key(key), value.as_bool()) {
            self.now.tick(tick, on);
        }
        match key {
            "kind" => {
                if let Some(kind) = value.as_str().and_then(Kind::from_key) {
                    self.take_kind(kind);
                }
            }
            "do" => self.asked = ask(value),
            _ => {}
        }
        self.look_again();
    }

    fn options_set(&mut self, cx: &ToolContext) -> Vec<Action> {
        self.set.clear();
        self.before = None;
        self.trial = None;
        self.look_again();
        match self.asked.take() {
            Some(Ask::Draw) => self.draw(cx),
            Some(Ask::Clear) => {
                self.clear();
                vec![]
            }
            None => {
                self.refresh(cx);
                vec![]
            }
        }
    }

    fn deactivate(&mut self, _cx: &ToolContext) -> Vec<Action> {
        self.clear();
        self.set.clear();
        (self.hover, self.before) = (None, None);
        vec![]
    }

    fn history_moved(&mut self) {
        // What is being dragged belongs to the document as it was.
        (self.trial, self.held) = (None, None);
        self.look_again();
    }
}

impl PocketTool {
    /// The opening that is dragged runs to the pointer.
    fn aim(&mut self, cx: &ToolContext, ev: &PointerEvent) {
        let Some((Placed { at: Place::Opening { start, along }, .. }, _)) = &mut self.trial else { return };
        let from = to_pt(*start);
        if from.distance(ev.pos) >= cx.tol(DRAG) {
            *along = direction(from, ev.pos, ev.mods.shift);
            self.look_again();
        }
    }
}
