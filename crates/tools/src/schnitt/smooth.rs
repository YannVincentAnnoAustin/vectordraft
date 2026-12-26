//! The Round Out Lines tool: two clicks on two lines, or on two parts of a piece's edge, show the one
//! rounded line that takes their place, with the length before and after. Enter puts it there.

use std::cell::RefCell;

use craft_geom::Point;
use craft_geom::kurbo::{Affine, BezPath, ParamCurve};
use schnitt_kern::Line;
use schnitt_kern::measure::{Seam, seam_line};
use schnitt_kern::smooth::{ROUNDNESS, SmoothError, Smoothed, Way, one_line, stretch, stretches, two_lines};
use serde_json::{Value, json};
use vectorcraft_doc::{Document, NodeId};

use super::bridge::{self, PT_PER_CM, to_cm, to_pt};
use super::draft::is_dashed;
use super::pick::{lines_at, seam_at};
use crate::{Action, Cursor, Mods, Overlay, PointerEvent, PointerKind, Tool, ToolContext, ToolKey};

pub const ID: &str = "schnittSmooth";
pub const COMMAND: &str = "schnitt.smooth";
pub const NO_LINE: &str = "Click the first line, then the second one";
pub const NOT_TOGETHER: &str = "Choose two parts of the edge of one piece, or two lines drawn on their own";
/// The names of the ways in options and commands; the first lets the program find out.
pub const WAYS: [&str; 3] = ["auto", "along", "between"];

const FIRST: [u8; 3] = [0, 120, 215];
const SECOND: [u8; 3] = [230, 90, 20];
const NEW: [u8; 3] = [0, 130, 70];

/// The way with this name; `None` when the program is to find out.
pub fn way_named(name: &str) -> Option<Way> {
    match name {
        "along" => Some(Way::Along),
        "between" => Some(Way::Between),
        _ => None,
    }
}

pub fn name_of(way: Way) -> &'static str {
    match way {
        Way::Along => "along",
        Way::Between => "between",
    }
}

/// A line that was chosen: a path, and the place on it that was clicked (pt).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Picked {
    pub id: NodeId,
    pub at: Point,
}

/// The line that takes the place of two.
#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    pub smoothed: Smoothed,
    /// The path it takes the place of, and the one that goes.
    pub path: NodeId,
    pub gone: Option<NodeId>,
}

/// The line of path `id` (cm): the outline of a piece, or an open line in one part.
fn line(d: &Document, id: NodeId) -> Option<Line> {
    if let Some(found) = bridge::piece_of(d, id).filter(|f| f.outline == id) {
        return Some(found.piece.outline);
    }
    let n = d.node(id)?;
    match n.path_data()?.subpaths.as_slice() {
        [only] if !only.closed => Some(bridge::line_in(n, only)).filter(|l| l.segments() > 0),
        _ => None,
    }
}

/// What rounding the lines `a` and `b` gives, or why it can't be done.
pub fn make(d: &Document, a: Picked, b: Picked, way: Option<Way>, roundness: f64) -> Result<Made, String> {
    let of = |p: Picked| {
        let l = line(d, p.id)?;
        let seg = l.nearest(to_cm(p.at))?.seg;
        Some((l, seg))
    };
    let (Some((one, i)), Some((two, k))) = (of(a), of(b)) else { return Err(NOT_TOGETHER.into()) };
    let done = |r: Result<Smoothed, SmoothError>| r.map_err(|e| e.to_string());
    if a.id == b.id {
        return Ok(Made { smoothed: done(one_line(&one, i, k, way, roundness))?, path: a.id, gone: None });
    }
    if one.closed || two.closed {
        return Err(NOT_TOGETHER.into());
    }
    Ok(Made { smoothed: done(two_lines(&one, &two, [i, k], way, roundness))?, path: a.id, gone: Some(b.id) })
}

/// What was worked out last, and for what.
struct Known {
    revision: (u64, u64),
    picks: Vec<Picked>,
    way: Option<Way>,
    roundness: f64,
    made: Result<Made, String>,
}

pub struct SmoothTool {
    picks: Vec<Picked>,
    hover: Option<Picked>,
    way: Option<Way>,
    roundness: f64,
    known: RefCell<Option<Known>>,
    asked: Option<bool>,
}

impl Default for SmoothTool {
    fn default() -> Self {
        Self { picks: vec![], hover: None, way: None, roundness: ROUNDNESS, known: RefCell::default(), asked: None }
    }
}

/// The line under the pointer. After a first one, a second that goes with it comes first.
fn under(cx: &ToolContext, p: Point, first: Option<Picked>) -> Option<Picked> {
    let at = to_cm(p);
    let edge = seam_at(cx, p).map(|s| (s.found.piece.outline.nearest(at).map_or(f64::MAX, |n| n.distance), s.found.outline, true));
    let drawn = lines_at(cx, p).into_iter().map(|(id, l)| (l.nearest(at).map_or(f64::MAX, |n| n.distance), id, false));
    // The outline of a piece goes before a line that lies on it.
    let mut all: Vec<(f64, NodeId, bool)> = edge.into_iter().chain(drawn).collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    // A construction line beside it, which is drawn dashed or has the profile of one, comes after both.
    all.sort_by_key(|(_, id, _)| is_dashed(cx.doc, *id));
    let fits = |id: NodeId, closed: bool| first.is_none_or(|f| f.id == id || (!closed && line(cx.doc, f.id).is_some_and(|l| !l.closed)));
    let found = all.iter().find(|(_, id, closed)| fits(*id, *closed)).or_else(|| all.first())?;
    Some(Picked { id: found.1, at: p })
}

/// The stretch of the line that `p` names, on the page (pt).
fn shown(d: &Document, p: Picked) -> Option<BezPath> {
    let l = line(d, p.id)?;
    let seam = stretch(&l, l.nearest(to_cm(p.at))?.seg).ok()?;
    Some(on_page(&l, &seam))
}

fn on_page(l: &Line, seam: &Seam) -> BezPath {
    Affine::scale(PT_PER_CM) * seam_line(l, seam).to_path()
}

/// Both stretches of what was chosen; of one edge with a kink, its two parts.
fn both(d: &Document, a: Picked, b: Picked) -> [Option<BezPath>; 2] {
    if a.id == b.id
        && let Some(l) = line(d, a.id)
        && let (Some(i), Some(k)) = (l.nearest(to_cm(a.at)), l.nearest(to_cm(b.at)))
        && let Ok(two) = stretches(&l, i.seg, k.seg)
    {
        return two.map(|s| Some(on_page(&l, &s)));
    }
    [shown(d, a), shown(d, b)]
}

impl SmoothTool {
    /// What the lines chosen give now; None until there are two.
    fn made(&self, cx: &ToolContext) -> Option<Result<Made, String>> {
        let &[a, b] = self.picks.as_slice() else { return None };
        let mut known = self.known.borrow_mut();
        let same = |k: &Known| k.revision == cx.revision && k.picks == self.picks && k.way == self.way && k.roundness == self.roundness;
        if !known.as_ref().is_some_and(same) {
            let made = make(cx.doc, a, b, self.way, self.roundness);
            *known = Some(Known { revision: cx.revision, picks: self.picks.clone(), way: self.way, roundness: self.roundness, made });
        }
        known.as_ref().map(|k| k.made.clone())
    }

    fn click(&mut self, cx: &ToolContext, p: Point) -> Vec<Action> {
        // A third click begins anew.
        if self.picks.len() > 1 {
            self.clear();
        }
        let Some(picked) = under(cx, p, self.picks.first().copied()) else { return vec![Action::Status(NO_LINE.into())] };
        self.picks.push(picked);
        match self.made(cx) {
            Some(Err(e)) => {
                // The first one stays, so that another second one can be clicked.
                self.picks.pop();
                vec![Action::Status(e)]
            }
            _ => vec![Action::Status(String::new())],
        }
    }

    fn apply(&mut self, cx: &ToolContext) -> Vec<Action> {
        let one = |p: &Picked| json!({ "id": p.id.0, "at": [p.at.x, p.at.y] });
        match (self.made(cx), self.picks.as_slice()) {
            (Some(Ok(_)), [a, b]) => {
                let way = self.way.map_or(WAYS[0], name_of);
                let p = json!({ "a": one(a), "b": one(b), "way": way, "roundness": self.roundness });
                self.clear();
                vec![Action::Exec(COMMAND.into(), p)]
            }
            (Some(Err(e)), _) => vec![Action::Status(e)],
            _ => vec![Action::Status(NO_LINE.into())],
        }
    }

    fn clear(&mut self) {
        self.picks.clear();
        self.hover = None;
        *self.known.get_mut() = None;
    }
}

/// About the middle of a line on the page.
fn halfway(path: &BezPath) -> Option<Point> {
    let all: Vec<_> = path.segments().collect();
    all.get(all.len() / 2).map(|s| s.eval(if all.len().is_multiple_of(2) { 0.0 } else { 0.5 }))
}

/// The middle of the curve on the page.
fn middle(l: &Line) -> Option<Point> {
    let i = l.segments() / 2;
    let t = if l.segments().is_multiple_of(2) { 0.0 } else { 0.5 };
    l.segment(i).map(|c| to_pt(c.eval(t)))
}

impl Tool for SmoothTool {
    fn id(&self) -> &'static str {
        ID
    }

    fn pointer(&mut self, cx: &ToolContext, ev: &PointerEvent) -> Vec<Action> {
        if !ev.pos.is_finite() {
            return vec![];
        }
        match ev.kind {
            PointerKind::Move => {
                let first = self.picks.first().copied().filter(|_| self.picks.len() < 2);
                self.hover = under(cx, ev.pos, first);
                vec![]
            }
            PointerKind::Down => self.click(cx, ev.pos),
            _ => vec![],
        }
    }

    fn key(&mut self, cx: &ToolContext, key: ToolKey, _mods: Mods) -> Vec<Action> {
        match key {
            ToolKey::Enter if self.picks.len() > 1 => self.apply(cx),
            ToolKey::Escape => {
                self.clear();
                vec![Action::Status(String::new())]
            }
            _ => vec![],
        }
    }

    fn claims_key(&self, _cx: &ToolContext, key: ToolKey) -> bool {
        match key {
            ToolKey::Enter => self.picks.len() > 1,
            ToolKey::Escape => !self.picks.is_empty(),
            _ => false,
        }
    }

    fn ends_on_escape(&self, _cx: &ToolContext) -> bool {
        !self.picks.is_empty()
    }

    fn overlays(&self, cx: &ToolContext) -> Vec<Overlay> {
        let path = |path: BezPath, color, width| Overlay::Path { path, color, width, dashed: false };
        let mut out = vec![];
        if self.picks.len() < 2 {
            let color = if self.picks.is_empty() { FIRST } else { SECOND };
            out.extend(self.hover.and_then(|h| shown(cx.doc, h)).map(|p| path(p, color, 1.5)));
        }
        let taken = match *self.picks.as_slice() {
            [a, b] => both(cx.doc, a, b),
            [a] => [shown(cx.doc, a), None],
            _ => [None, None],
        };
        let beside: Vec<Point> = taken.iter().flatten().filter_map(halfway).collect();
        out.extend(taken.into_iter().zip([FIRST, SECOND]).filter_map(|(p, color)| Some(path(p?, color, 3.0))));
        if let Some(Ok(made)) = self.made(cx) {
            let s = &made.smoothed;
            out.push(path(Affine::scale(PT_PER_CM) * s.curve.to_path(), NEW, 2.5));
            if let Some(p) = middle(&s.curve) {
                let before = |p, cm: f64| Overlay::Measure { p, text: format!("Before: {cm:.2} cm") };
                match s.way {
                    Way::Along => out.push(before(p, s.before[0] + s.before[1])),
                    Way::Between => out.extend(beside.into_iter().zip(s.before).map(|(p, cm)| before(p, cm))),
                }
                out.push(Overlay::Measure { p, text: format!("After: {:.2} cm", s.after) });
            }
        }
        out
    }

    fn cursor(&self, _cx: &ToolContext, _p: Point, _mods: Mods) -> Cursor {
        if self.hover.is_some() { Cursor::Hand } else { Cursor::Crosshair }
    }

    /// `roundness` (0 to 100) and `way`. Only to read: `lengths` before (cm), `after`, and the way `found`,
    /// once there are two lines. `do`: `"apply"` or `"clear"`.
    fn options(&self) -> Value {
        let mut out = json!({ "roundness": self.roundness, "way": self.way.map_or(WAYS[0], name_of), "lengths": [], "after": null, "found": null });
        out["picked"] = json!(self.picks.len());
        if let Some(Ok(made)) = self.known.borrow().as_ref().map(|k| &k.made) {
            out["lengths"] = json!(made.smoothed.before);
            out["after"] = json!(made.smoothed.after);
            out["found"] = json!(name_of(made.smoothed.way));
        }
        out
    }

    fn check_option(&self, key: &str, value: &Value) -> Result<(), String> {
        match key {
            "roundness" => crate::option_check::number(key, value, 0.0, 100.0),
            "way" => crate::option_check::one_of(key, value, &WAYS),
            "do" if matches!(value.as_str(), Some("apply" | "clear")) => Ok(()),
            "do" => Err("`do` must be \"apply\" or \"clear\"".into()),
            _ => Err(crate::option_check::unknown(key)),
        }
    }

    fn set_option(&mut self, key: &str, value: &Value) {
        match (key, value.as_f64(), value.as_str()) {
            ("roundness", Some(v), _) => self.roundness = v.clamp(0.0, 100.0),
            ("way", _, Some(name)) => self.way = way_named(name),
            ("do", _, Some(what)) => self.asked = Some(what == "apply"),
            _ => {}
        }
    }

    fn options_set(&mut self, cx: &ToolContext) -> Vec<Action> {
        match self.asked.take() {
            Some(true) => self.apply(cx),
            Some(false) => {
                self.clear();
                vec![Action::Status(String::new())]
            }
            None => match self.made(cx) {
                Some(Err(e)) => vec![Action::Status(e)],
                Some(Ok(_)) => vec![Action::Status(String::new())],
                None => vec![],
            },
        }
    }

    fn deactivate(&mut self, _cx: &ToolContext) -> Vec<Action> {
        self.clear();
        vec![]
    }

    fn history_moved(&mut self) {
        self.clear();
    }
}
