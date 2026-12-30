//! One tool for all functions of the pattern books ([`schnitt_kern::book`]): each group of them is a tool of
//! its own that asks for clicks one after the other, shows what comes of them and of the values in the panel,
//! and draws it with Enter.

use std::cell::RefCell;

use craft_geom::kurbo::{Affine, BezPath, Shape};
use craft_geom::{Point, Rect, Vec2};
use schnitt_kern::book::{Entry, Field, Given, Group, Input, Kind, Look, Outcome, Part, Pick, Taken, Unit, Values};
use schnitt_kern::measure::{Seam, is_corner, seams};
use schnitt_kern::{Line, book};
use serde_json::{Value, json};
use vectorcraft_doc::{Document, NodeId};

use super::bridge::{self, Found, PT_PER_CM, to_cm, to_pt};
use super::pick::{lines_at, middle_of, path_of, pieces_at, seam_at};
use crate::{Action, Cursor, Mods, Overlay, PointerEvent, PointerKind, Tool, ToolContext, ToolKey};

pub const COMMAND: &str = "schnitt.book";
/// The tools and the group of functions each one has.
pub const TOOLS: [(&str, &str); 15] = [
    ("schnittCollar", "collar"),
    ("schnittShape", "shape"),
    ("schnittDarts", "darts"),
    ("schnittPleats", "pleats"),
    ("schnittArms", "arms"),
    ("schnittTops", "tops"),
    ("schnittTailored", "tailored"),
    ("schnittSkirts", "skirts"),
    ("schnittTrousers", "trousers"),
    ("schnittDetails", "details"),
    ("schnittParts", "parts"),
    ("schnittLining", "lining"),
    ("schnittCompare", "compare"),
    ("schnittFit", "fit"),
    ("schnittSizes", "sizes"),
];

const DONE: [u8; 3] = [0, 120, 215];
const NOW: [u8; 3] = [230, 90, 20];
/// Two points nearer than this are the same corner (cm).
const SAME: f64 = 1e-3;
/// How near the pointer must be to an edge, and to a corner that it catches on (screen pixels).
const REACH: f64 = 8.0;
const CATCH: f64 = 10.0;
/// A place beside the cloth counts when it is no farther from it than this (cm).
const BESIDE: f64 = 1.5;

/// A click, by what it hit in the document.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Click {
    /// Seam `index` of a piece, clicked at `at` (cm).
    Seam { outline: NodeId, index: usize, at: Point },
    /// A place on a piece or its edge, or the piece itself (cm).
    On { outline: NodeId, at: Point },
    /// A drawn line, clicked at `at` (cm).
    Line { id: NodeId, at: Point },
}

/// The pieces that were clicked, and what a function works on.
pub fn gather(doc: &Document, clicks: &[Vec<Click>]) -> Option<(Vec<Found>, Input)> {
    let mut pieces: Vec<Found> = vec![];
    let mut place = |id: NodeId| {
        let found = bridge::piece_of(doc, id).filter(|f| f.outline == id)?;
        let at = pieces.iter().position(|f| f.outline == id);
        Some(at.unwrap_or_else(|| {
            pieces.push(found);
            pieces.len() - 1
        }))
    };
    let mut taken = vec![];
    for ask in clicks {
        let mut all = vec![];
        for click in ask {
            all.push(match *click {
                Click::Seam { outline, index, at } => Taken { piece: place(outline)?, seam: index, at, line: None },
                Click::On { outline, at } => Taken { piece: place(outline)?, seam: 0, at, line: None },
                Click::Line { id, at } => Taken { piece: 0, seam: 0, at, line: Some(bridge::first_line(doc.node(id)?)?) },
            });
        }
        taken.push(all);
    }
    let notches = |f: &Found| {
        let on = f.others.iter().filter_map(|(id, _)| doc.node(*id)).filter(|n| bridge::is_notch(n));
        on.filter_map(|n| bridge::first_line(n)?.nodes.first().map(|n| n.p)).collect()
    };
    let up = |f: &Found| {
        let grain = f.others.iter().filter_map(|(id, _)| doc.node(*id)).find(|n| bridge::is_grain(n))?;
        let tips = &grain.path_data()?.subpaths.first()?.anchors;
        let along = tips.get(1)?.p - tips.get(4)?.p;
        let along = if along.y > 0.0 { -along } else { along };
        // One that lies flatter is that of a piece cut across the grain, which stands upright all the same.
        (along.y < -0.5 * along.hypot()).then_some(along)
    };
    let given = pieces.iter().map(|f| Given { piece: f.piece.clone(), notches: notches(f), up: up(f) }).collect();
    Some((pieces, Input { pieces: given, taken }))
}

/// The clicks as the command takes them.
fn written(clicks: &[Vec<Click>]) -> Value {
    let one = |c: &Click| match c {
        Click::Seam { outline, index, at } => json!({ "piece": outline.0, "seam": index, "at": xy(*at) }),
        Click::On { outline, at } => json!({ "piece": outline.0, "at": xy(*at) }),
        Click::Line { id, at } => json!({ "line": id.0, "at": xy(*at) }),
    };
    clicks.iter().map(|ask| ask.iter().map(one).collect::<Vec<_>>()).collect::<Vec<_>>().into()
}

fn xy(cm: Point) -> [f64; 2] {
    let p = to_pt(cm);
    [p.x, p.y]
}

/// A value as commands and options have it.
pub fn shown(field: &Field, v: f64) -> Value {
    match field.entry {
        Entry::Tick(_) => json!(v > 0.5),
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        Entry::Choice(all) => json!(all.get(v.round().max(0.0) as usize).map(|(key, _)| *key)),
        Entry::Number { .. } => json!(v),
    }
}

/// `value` for `field`, or why it can't be.
pub fn read(field: &Field, value: &Value) -> Result<f64, String> {
    match field.entry {
        Entry::Tick(_) => value.as_bool().map(|on| f64::from(u8::from(on))).ok_or_else(|| format!("`{}` must be true or false", field.key)),
        Entry::Choice(all) => {
            let at = value.as_str().and_then(|key| all.iter().position(|(k, _)| *k == key));
            let keys = || all.iter().map(|(k, _)| format!("\"{k}\"")).collect::<Vec<_>>().join(", ");
            at.map(|i| i as f64).ok_or_else(|| format!("`{}` must be one of {}", field.key, keys()))
        }
        Entry::Number { least, most, .. } => {
            crate::option_check::number(field.key, value, least, most)?;
            value.as_f64().ok_or_else(|| format!("`{}` must be a number", field.key))
        }
    }
}

/// A click that finds its seam again when the document changed.
#[derive(Clone, Copy, Debug)]
struct Kept {
    click: Click,
    ends: Option<[Point; 2]>,
}

impl Kept {
    fn find(&self, doc: &Document) -> Option<Click> {
        let Click::Seam { outline, at, .. } = self.click else { return Some(self.click) };
        let found = bridge::piece_of(doc, outline).filter(|f| f.outline == outline)?;
        let [a, b] = self.ends?;
        let same = |s: &Seam| s.start.distance(a) < SAME && s.end.distance(b) < SAME;
        Some(Click::Seam { outline, index: seams(&found.piece.outline).iter().position(same)?, at })
    }
}

/// What will be drawn (pt).
struct Shown {
    /// Changed pieces, and new ones.
    changed: BezPath,
    parts: BezPath,
    lines: BezPath,
    folds: BezPath,
}

#[derive(Default)]
struct State {
    revision: Option<(u64, u64)>,
    taken: Vec<Vec<Kept>>,
    /// The ask the next click is for.
    now: usize,
    clicks: Vec<Vec<Click>>,
    made: Option<Result<(Outcome, Shown), String>>,
    /// The document they were drawn in: once it changed they are done with.
    drawn: Option<(u64, u64)>,
    /// Drawn without a click: what the same measures make again is not shown until one of them changes.
    quiet: bool,
}

pub struct BookTool {
    id: &'static str,
    group: &'static Group,
    kind: usize,
    /// For every kind that was looked at.
    values: Vec<(usize, Values)>,
    state: RefCell<State>,
    hover: Option<Point>,
    asked: Option<Ask>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Ask {
    Draw,
    Clear,
    Back,
}

fn page(line: &Line) -> BezPath {
    Affine::scale(PT_PER_CM) * line.to_path()
}

/// What was made with the new pieces that lie on none of those clicked moved into a row: beside them, or at
/// the top left of the page.
fn placed(doc: &Document, found: &[Found], o: &Outcome) -> Vec<Part> {
    const GAP: f64 = 3.0;
    let on: Vec<Rect> = found.iter().map(|f| f.piece.outline.to_path().bounding_box()).collect();
    let page = doc.artboards.first().map_or(Point::ZERO, |a| to_cm(a.rect.origin()));
    let mut at = match on.first() {
        Some(b) => Point::new(on.iter().fold(b.x1, |x, b| x.max(b.x1)) + GAP, b.y0),
        None => page + Vec2::new(GAP, GAP),
    };
    let one = |p: &Part| {
        let b = p.outline.to_path().bounding_box();
        if p.from.is_some() || on.iter().any(|o| o.overlaps(b)) {
            return p.clone();
        }
        let by = Affine::translate((at.x - b.x0, at.y - b.y0));
        at.x += b.width() + GAP;
        p.clone().turned(by)
    };
    o.parts.iter().map(one).collect()
}

fn picture(o: &Outcome, parts: &[Part]) -> Shown {
    let lines = || o.changes.iter().flat_map(|c| &c.lines).chain(parts.iter().flat_map(|p| &p.lines));
    let of = |fold: bool| lines().filter(move |d| (d.look == Look::Fold) == fold).flat_map(|d| page(&d.line)).collect::<BezPath>();
    let inner = o.changes.iter().filter_map(|c| c.inner.as_ref()).flatten().flat_map(|i| page(&i.line));
    Shown {
        changed: o.changes.iter().filter_map(|c| c.outline.as_ref()).flat_map(page).collect(),
        parts: parts.iter().flat_map(|p| page(&p.outline)).collect(),
        lines: of(false).into_iter().chain(inner).chain(o.shown.iter().flat_map(page)).collect(),
        folds: of(true),
    }
}

impl BookTool {
    /// The tool with the id `id`.
    pub fn of(id: &str) -> Option<Self> {
        let (id, group) = TOOLS.iter().find(|(own, _)| *own == id)?;
        let group = Group::of(group)?;
        Some(Self { id, group, kind: 0, values: vec![], state: RefCell::default(), hover: None, asked: None })
    }

    fn kind(&self) -> Option<&'static Kind> {
        self.group.kinds.get(self.kind)
    }

    fn values(&self) -> Values {
        self.values.iter().find(|(k, _)| *k == self.kind).map(|(_, v)| v.clone()).unwrap_or_default()
    }

    fn own_values(&mut self) -> Option<&mut Values> {
        if !self.values.iter().any(|(k, _)| *k == self.kind) {
            self.values.push((self.kind, Values::default()));
        }
        self.values.iter_mut().find(|(k, _)| *k == self.kind).map(|(_, v)| v)
    }

    /// Work it out again when the document or a value changed.
    fn refresh(&self, cx: &ToolContext) {
        let mut state = self.state.borrow_mut();
        let Some(kind) = self.kind().filter(|_| state.revision != Some(cx.revision)) else { return };
        if state.drawn.is_some_and(|r| r != cx.revision) {
            *state = State { quiet: kind.asks.iter().all(|a| a.least == 0), ..State::default() };
        }
        state.revision = Some(cx.revision);
        state.taken.resize_with(kind.asks.len(), Vec::new);
        for ask in &mut state.taken {
            ask.retain(|k| k.find(cx.doc).is_some_and(|c| gather(cx.doc, &[vec![c]]).is_some()));
        }
        state.clicks = state.taken.iter().map(|ask| ask.iter().filter_map(|k| k.find(cx.doc)).collect()).collect();
        let full = kind.asks.iter().zip(&state.clicks).all(|(a, c)| c.len() >= a.least);
        state.made = full.then(|| {
            let (found, input) = gather(cx.doc, &state.clicks).ok_or(book::NO_ROOM)?;
            let made = self.group.work(kind, &self.values(), &input)?;
            let shown = picture(&made, &placed(cx.doc, &found, &made));
            Ok((made, shown))
        });
    }

    /// What `p` hits, as the ask wants it.
    fn hit(&self, cx: &ToolContext, what: Pick, p: Point) -> Option<Kept> {
        let at = to_cm(p);
        let plain = |click| Some(Kept { click, ends: None });
        match what {
            Pick::Seam => {
                let s = seam_at(cx, p)?;
                let seam = *seams(&s.found.piece.outline).get(s.index)?;
                let at = s.found.piece.outline.nearest(at).map_or(at, |n| n.p);
                Some(Kept { click: Click::Seam { outline: s.found.outline, index: s.index, at }, ends: Some([seam.start, seam.end]) })
            }
            Pick::Edge => {
                let near = |f: Found| f.piece.outline.nearest(at).map(|n| (n, f));
                let (place, found) = pieces_at(cx, p).filter_map(near).min_by(|a, b| a.0.distance.total_cmp(&b.0.distance))?;
                if place.distance * PT_PER_CM > cx.tol(CATCH) {
                    return None;
                }
                let outline = &found.piece.outline;
                let corners = outline.nodes.iter().enumerate().filter(|(i, _)| is_corner(outline, *i)).map(|(_, n)| n.p);
                let corner = corners.min_by(|a, b| a.distance(at).total_cmp(&b.distance(at))).filter(|c| c.distance(at) * PT_PER_CM <= cx.tol(CATCH));
                let at = corner.or((place.distance * PT_PER_CM <= cx.tol(REACH)).then_some(place.p))?;
                plain(Click::On { outline: found.outline, at })
            }
            Pick::Place | Pick::Piece => {
                let path = |f: &Found| page(&f.piece.outline);
                let on = pieces_at(cx, p).filter(|f| schnitt_kern::shape::inside(&path(f), p));
                // Of pieces that lie on each other the smallest.
                let small = on.min_by(|a, b| schnitt_kern::measure::area(&a.piece.outline).total_cmp(&schnitt_kern::measure::area(&b.piece.outline)));
                // The mouth of an open dart or a slit is no cloth, but a click there means the piece around it.
                let gap = |f: Found| f.piece.outline.nearest(at).filter(|n| n.distance < BESIDE).map(|n| (n.distance, f));
                let around = || pieces_at(cx, p).filter_map(gap).min_by(|a, b| a.0.total_cmp(&b.0)).map(|n| n.1);
                let found = small.or_else(|| if what == Pick::Place { around() } else { None })?;
                plain(Click::On { outline: found.outline, at })
            }
            Pick::Line => {
                let (id, _) = lines_at(cx, p).into_iter().next()?;
                plain(Click::Line { id, at })
            }
        }
    }

    /// The ask the next click is for.
    fn now(&self, state: &State) -> Option<(usize, book::Ask)> {
        let asks = &self.kind()?.asks;
        let i = state.now.min(asks.len().saturating_sub(1));
        asks.get(i).map(|a| (i, *a))
    }

    /// The click at `p`, with `more` (Shift) for another one of what was clicked last.
    fn click(&mut self, cx: &ToolContext, p: Point, more: bool) -> Vec<Action> {
        self.refresh(cx);
        if more {
            self.go_back(cx);
        }
        let Some((i, ask)) = self.now(&self.state.borrow()) else { return vec![] };
        let Some(hit) = self.hit(cx, ask.what, p) else {
            let what = match ask.what {
                Pick::Seam => "Click a seam of a pattern piece",
                Pick::Edge => "Click a place on the edge of a pattern piece",
                Pick::Place | Pick::Piece => "Click a pattern piece",
                Pick::Line => "Click a drawn line",
            };
            return vec![Action::Status(what.into())];
        };
        let count = self.kind().map_or(0, |k| k.asks.len());
        let goes_on = self.goes_on(i);
        let state = self.state.get_mut();
        let Some(all) = state.taken.get_mut(i) else { return vec![] };
        let same = |k: &Kept| match (k.click, hit.click) {
            (Click::Seam { outline: a, index: i, .. }, Click::Seam { outline: b, index: j, .. }) => a == b && i == j,
            (Click::On { outline: a, at: p }, Click::On { outline: b, at: q }) => a == b && (ask.what == Pick::Piece || p.distance(q) < SAME),
            (Click::Line { id: a, .. }, Click::Line { id: b, .. }) => a == b,
            _ => false,
        };
        if ask.most > 1 && all.iter().any(same) {
            // Clicked again it is let go.
            all.retain(|k| !same(k));
        } else {
            if all.len() >= ask.most {
                all.pop();
            }
            all.push(hit);
            if (all.len() >= ask.most || goes_on) && i + 1 < count {
                state.now = i + 1;
            }
        }
        state.revision = None;
        self.refresh(cx);
        vec![Action::Status(String::new())]
    }

    /// Is one click enough for the ask `i`, and the next one is waiting for its first?
    fn goes_on(&self, i: usize) -> bool {
        let next = self.kind().and_then(|k| k.asks.get(i + 1)).is_some_and(|a| a.least > 0);
        next && self.state.borrow().taken.get(i + 1).is_none_or(Vec::is_empty)
    }

    /// The ask before is the next one again when it takes more and nothing was clicked since.
    fn go_back(&mut self, cx: &ToolContext) {
        let Some((i, _)) = self.now(&self.state.borrow()).filter(|(i, _)| *i > 0) else { return };
        let before = self.kind().and_then(|k| k.asks.get(i - 1)).map_or(0, |a| a.most);
        let state = self.state.get_mut();
        let has = |i: usize| state.taken.get(i).map_or(0, Vec::len);
        if has(i) == 0 && has(i - 1) > 0 && has(i - 1) < before {
            state.now = i - 1;
            state.revision = None;
            self.refresh(cx);
        }
    }

    fn back(&mut self) {
        let state = self.state.get_mut();
        if let Some(i) = state.taken.iter().rposition(|a| !a.is_empty()) {
            state.taken.get_mut(i).map(Vec::pop);
            state.now = i;
        }
        state.revision = None;
    }

    fn draw(&mut self, cx: &ToolContext) -> Vec<Action> {
        self.refresh(cx);
        let Some(kind) = self.kind() else { return vec![] };
        let values = self.values();
        let state = self.state.get_mut();
        match &state.made {
            Some(Ok(_)) => {}
            Some(Err(e)) => return vec![Action::Status(e.clone())],
            None => return vec![Action::Status("Click what the panel asks for first".into())],
        }
        let mut p = json!({ "group": self.group.key, "kind": kind.key, "clicks": written(&state.clicks) });
        let own: serde_json::Map<String, Value> = kind.fields.iter().map(|f| (f.key.to_owned(), shown(f, values.get(f)))).collect();
        p["values"] = own.into();
        state.drawn = Some(cx.revision);
        vec![Action::Exec(COMMAND.into(), p)]
    }

    /// Something that was clicked, or will be, on the page.
    fn mark(out: &mut Vec<Overlay>, cx: &ToolContext, what: Pick, k: &Kept, color: [u8; 3], says: bool) {
        let path = |path, width| Overlay::Path { path, color, width, dashed: false };
        match k.click {
            Click::Seam { outline, index, .. } => {
                let Some(f) = bridge::piece_of(cx.doc, outline) else { return };
                let Some(s) = seams(&f.piece.outline).get(index).copied() else { return };
                out.push(path(path_of(&f.piece.outline, &s), if says { 3.0 } else { 1.5 }));
                if says {
                    out.push(Overlay::Measure { p: middle_of(&f.piece.outline, &s), text: format!("{:.2} cm", s.length) });
                }
            }
            Click::On { outline, at } => {
                if what == Pick::Piece {
                    out.extend(bridge::piece_of(cx.doc, outline).map(|f| path(page(&f.piece.outline), if says { 2.5 } else { 1.5 })));
                } else {
                    out.push(Overlay::Anchor { p: to_pt(at), color, filled: says, size: 8.0 });
                }
            }
            Click::Line { id, .. } => out.extend(cx.doc.node(id).and_then(bridge::first_line).map(|l| path(page(&l), if says { 2.5 } else { 1.5 }))),
        }
    }
}

impl Tool for BookTool {
    fn id(&self) -> &'static str {
        self.id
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
            PointerKind::Down => self.click(cx, ev.pos, ev.mods.shift),
            _ => vec![],
        }
    }

    fn key(&mut self, cx: &ToolContext, key: ToolKey, _mods: Mods) -> Vec<Action> {
        match key {
            ToolKey::Enter => return self.draw(cx),
            ToolKey::Backspace | ToolKey::Delete => self.back(),
            ToolKey::Escape => *self.state.get_mut() = State::default(),
            _ => {}
        }
        vec![]
    }

    fn claims_key(&self, cx: &ToolContext, key: ToolKey) -> bool {
        match key {
            ToolKey::Enter => self.state.borrow().made.is_some(),
            ToolKey::Escape | ToolKey::Backspace | ToolKey::Delete => self.ends_on_escape(cx),
            _ => false,
        }
    }

    fn ends_on_escape(&self, _cx: &ToolContext) -> bool {
        self.state.borrow().taken.iter().any(|a| !a.is_empty())
    }

    fn overlays(&self, cx: &ToolContext) -> Vec<Overlay> {
        self.refresh(cx);
        let state = self.state.borrow();
        let mut out = vec![];
        let Some(kind) = self.kind() else { return out };
        for (ask, all) in kind.asks.iter().zip(&state.taken) {
            all.iter().for_each(|k| Self::mark(&mut out, cx, ask.what, k, DONE, true));
        }
        if let Some((_, ask)) = self.now(&state)
            && let Some(hit) = self.hover.and_then(|p| self.hit(cx, ask.what, p))
        {
            Self::mark(&mut out, cx, ask.what, &hit, NOW, false);
        }
        if let Some(Ok((_, s))) = state.made.as_ref().filter(|_| !state.quiet) {
            let path = |path: &BezPath, color, width, dashed| Overlay::Path { path: path.clone(), color, width, dashed };
            out.extend([path(&s.changed, DONE, 2.0, false), path(&s.parts, NOW, 2.0, false)]);
            out.extend([path(&s.lines, DONE, 1.0, false), path(&s.folds, NOW, 1.0, true)]);
        }
        out
    }

    fn cursor(&self, cx: &ToolContext, p: Point, _mods: Mods) -> Cursor {
        let now = self.now(&self.state.borrow());
        if now.is_some_and(|(_, a)| self.hit(cx, a.what, p).is_some()) { Cursor::Hand } else { Cursor::Crosshair }
    }

    /// `kind`, its values, `ask` (the number of what the next click is for, if there is one), `taken` (how much was clicked for
    /// each), `ready`, `says` ({label, value, unit}), `notes` and the `error` when nothing comes of it.
    fn options(&self) -> Value {
        let state = self.state.borrow();
        let Some(kind) = self.kind() else { return json!({}) };
        let values = self.values();
        let mut out = json!({ "kind": kind.key });
        if let Some((i, _)) = self.now(&state) {
            out["ask"] = json!(i);
        }
        for f in &kind.fields {
            out[f.key] = shown(f, values.get(f));
        }
        out["taken"] = (0..kind.asks.len()).map(|i| state.taken.get(i).map_or(0, Vec::len)).collect();
        match &state.made {
            Some(Ok((made, _))) => {
                out["ready"] = json!(true);
                let unit = |u: Unit| match u {
                    Unit::Cm => "cm",
                    Unit::Degrees => "degrees",
                    Unit::Percent => "percent",
                    Unit::Factor => "factor",
                    Unit::Count => "count",
                };
                out["says"] = made.says.iter().map(|s| json!({ "label": s.label, "value": s.value, "unit": unit(s.unit) })).collect();
                out["notes"] = json!(made.notes);
            }
            Some(Err(e)) => out["error"] = json!(e),
            None => {}
        }
        out
    }

    fn check_option(&self, key: &str, value: &Value) -> Result<(), String> {
        let kind = self.kind().ok_or_else(|| crate::option_check::unknown(key))?;
        match key {
            "kind" => {
                let keys: Vec<&str> = self.group.kinds.iter().map(|k| k.key).collect();
                crate::option_check::one_of(key, value, &keys)
            }
            "ask" => crate::option_check::number(key, value, 0.0, kind.asks.len().saturating_sub(1) as f64),
            "do" if ask(value).is_some() => Ok(()),
            "do" => Err("`do` must be \"draw\", \"back\" or \"clear\"".into()),
            // A value is as it starts again.
            _ if value.is_null() && kind.field(key).is_some() => Ok(()),
            _ => read(kind.field(key).ok_or_else(|| crate::option_check::unknown(key))?, value).map(|_| ()),
        }
    }

    fn set_option(&mut self, key: &str, value: &Value) {
        match key {
            "kind" => {
                let at = value.as_str().and_then(|key| self.group.kinds.iter().position(|k| k.key == key));
                if let Some(at) = at.filter(|at| *at != self.kind) {
                    // What was clicked stays when the new kind asks for the same.
                    let old = self.kind().map(|k| k.asks.clone());
                    self.kind = at;
                    if old != self.kind().map(|k| k.asks.clone()) {
                        *self.state.get_mut() = State::default();
                    }
                }
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            "ask" => self.state.get_mut().now = value.as_f64().unwrap_or(0.0).max(0.0) as usize,
            "do" => self.asked = ask(value),
            _ => {
                if let Some(f) = self.kind().and_then(|k| k.field(key))
                    && let Some(own) = self.own_values()
                {
                    match read(f, value) {
                        Ok(v) => own.set(f, v),
                        Err(_) if value.is_null() => own.reset(f),
                        Err(_) => {}
                    }
                }
            }
        }
        let state = self.state.get_mut();
        (state.revision, state.quiet) = (None, false);
    }

    fn options_set(&mut self, cx: &ToolContext) -> Vec<Action> {
        match self.asked.take() {
            Some(Ask::Draw) => return self.draw(cx),
            Some(Ask::Clear) => *self.state.get_mut() = State::default(),
            Some(Ask::Back) => self.back(),
            None => {}
        }
        self.refresh(cx);
        vec![]
    }

    fn deactivate(&mut self, _cx: &ToolContext) -> Vec<Action> {
        *self.state.get_mut() = State::default();
        self.hover = None;
        vec![]
    }
}

fn ask(value: &Value) -> Option<Ask> {
    match value.as_str()? {
        "draw" => Some(Ask::Draw),
        "clear" => Some(Ask::Clear),
        "back" => Some(Ask::Back),
        _ => None,
    }
}
