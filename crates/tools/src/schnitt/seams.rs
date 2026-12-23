//! The Match Seams tool: measures two seams that are sewn together and makes one as long as the
//! other. A click takes a seam, a second click the other one; with Shift a click adds the seam
//! beside the one taken last, so that both count as one. The end that will move is marked: it is the
//! one the click was nearer to.

use std::cell::RefCell;

use craft_geom::Point;
use craft_geom::kurbo::BezPath;
use schnitt_kern::measure::{Seam, seams};
use schnitt_kern::seam::{self, Stretch};
use serde_json::{Value, json};
use vectorcraft_doc::NodeId;

use super::bridge::{self, Found, to_pt};
use super::pick::{path_of, place_on, seam_at};
use crate::{Action, Cursor, Mods, Overlay, PointerEvent, PointerKind, Tool, ToolContext, ToolKey};

pub const ID: &str = "schnittSeams";
pub const COMMAND: &str = "schnitt.fit";

const FIRST: [u8; 3] = [0, 120, 215];
const SECOND: [u8; 3] = [230, 90, 20];
pub const NO_SEAM: &str = "Click a seam of a piece";
/// Two points nearer than this are the same corner (cm).
const SAME: f64 = 1e-3;

/// One or more seams in a row, taken as one.
#[derive(Clone, Debug, PartialEq)]
struct Taken {
    outline: NodeId,
    /// The number of the first seam, and how many there are.
    first: usize,
    count: usize,
    /// The end of the last seam moves, not the start of the first.
    at_end: bool,
    /// Where they start and end, by which they are found again once the piece changed (cm).
    ends: [Point; 2],
    length: f64,
}

/// The seams taken, as they are in the document of `revision`.
#[derive(Default)]
struct State {
    revision: (u64, u64),
    taken: Vec<Taken>,
}

#[derive(Default)]
pub struct SeamTool {
    /// Looked at again wherever the document is at hand, so that the lengths shown stay right.
    state: RefCell<State>,
    hover: Option<(NodeId, usize)>,
    asked: Vec<Ask>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Ask {
    /// Make the seam taken first (0) or second (1) as long as the other.
    Match(usize),
    /// Make the seam taken last so long (cm).
    Length(f64),
    /// Let the other end of the seams taken move.
    Flip,
    Clear,
}

/// The seams from number `first` on.
fn row(all: &[Seam], first: usize, count: usize) -> impl Iterator<Item = &Seam> {
    (0..count.min(all.len())).filter_map(move |k| all.get((first + k) % all.len()))
}

fn taken(outline: NodeId, all: &[Seam], first: usize, count: usize, at_end: bool) -> Option<Taken> {
    let (start, end) = (row(all, first, count).next()?.start, row(all, first, count).last()?.end);
    let length = row(all, first, count).map(|s| s.length).sum();
    Some(Taken { outline, first, count, at_end, ends: [start, end], length })
}

/// The seams `t` had, on the piece as it is now.
fn again(t: &Taken, all: &[Seam]) -> Option<Taken> {
    let near = |a: Point, b: Point| a.distance(b) < SAME;
    let at = |i: usize| taken(t.outline, all, i, t.count, t.at_end);
    let candidates: Vec<Taken> = (0..all.len()).filter_map(at).collect();
    let both = candidates.iter().find(|c| near(c.ends[0], t.ends[0]) && near(c.ends[1], t.ends[1]));
    // After its length changed, the end that stayed tells.
    let kept = usize::from(!t.at_end);
    both.or_else(|| candidates.iter().find(|c| near(c.ends[kept], t.ends[kept]))).cloned()
}

fn found(cx: &ToolContext, outline: NodeId) -> Option<Found> {
    bridge::piece_of(cx.doc, outline).filter(|f| f.outline == outline)
}

impl SeamTool {
    /// Bring the seams taken up to date with the document.
    fn refresh(&self, cx: &ToolContext) {
        let mut state = self.state.borrow_mut();
        if state.revision != cx.revision {
            state.revision = cx.revision;
            let now = |t: &Taken| again(t, &seams(&found(cx, t.outline)?.piece.outline));
            let all = std::mem::take(&mut state.taken);
            state.taken = all.iter().filter_map(now).collect();
        }
    }

    fn click(&mut self, cx: &ToolContext, p: Point, add: bool) -> Vec<Action> {
        self.refresh(cx);
        let state = self.state.get_mut();
        let Some(at) = seam_at(cx, p) else {
            state.taken.clear();
            return vec![Action::Status(NO_SEAM.into())];
        };
        let all = seams(&at.found.piece.outline);
        if add
            && let Some(last) = state.taken.last_mut().filter(|t| t.outline == at.found.outline)
            && last.count + 2 <= all.len()
        {
            let n = all.len();
            let (before, after) = ((last.first + n - 1) % n, (last.first + last.count) % n);
            let first = if at.index == before { before } else { last.first };
            if (at.index == before || at.index == after)
                && let Some(t) = taken(last.outline, &all, first, last.count + 1, at.index == after)
            {
                *last = t;
                return vec![];
            }
        }
        if state.taken.len() > 1 {
            state.taken.clear();
        }
        let new = taken(at.found.outline, &all, at.index, 1, at.at_end);
        match (new, state.taken.first()) {
            // The same seam again: its other end moves.
            (Some(new), Some(old)) if (new.outline, new.first) == (old.outline, old.first) => state.taken = vec![new],
            (Some(new), _) => state.taken.push(new),
            _ => {}
        }
        vec![Action::Status(String::new())]
    }

    /// Make seam `i` of those taken `length` long.
    fn fit(&mut self, cx: &ToolContext, i: usize, length: f64) -> Vec<Action> {
        self.refresh(cx);
        let state = self.state.get_mut();
        let Some(t) = state.taken.get_mut(i) else { return vec![] };
        let Some(f) = found(cx, t.outline) else { return vec![] };
        let all = seams(&f.piece.outline);
        let (Some(a), Some(b)) = (all.get(t.first), all.get((t.first + t.count - 1) % all.len().max(1))) else { return vec![] };
        let made = match seam::fit(&f.piece.outline, Stretch { from: a.from, to: b.to }, t.at_end, length) {
            Ok(made) => made,
            Err(e) => return vec![Action::Status(e.to_string())],
        };
        let p = json!({ "id": t.outline.0, "seam": t.first, "count": t.count, "length": length, "atEnd": t.at_end });
        // What the panel shows until the document is at hand again.
        t.length = seam::length(&made.line, made.stretch);
        vec![Action::Exec(COMMAND.into(), p)]
    }
}

/// `1.234` as a length in centimetres with the unit.
fn cm(v: f64) -> String {
    format!("{v:.2} cm")
}

impl Tool for SeamTool {
    fn id(&self) -> &'static str {
        ID
    }

    fn pointer(&mut self, cx: &ToolContext, ev: &PointerEvent) -> Vec<Action> {
        if !ev.pos.is_finite() {
            return vec![];
        }
        self.refresh(cx);
        match ev.kind {
            PointerKind::Move => {
                self.hover = seam_at(cx, ev.pos).map(|s| (s.found.outline, s.index));
                vec![]
            }
            PointerKind::Down => self.click(cx, ev.pos, ev.mods.shift),
            _ => vec![],
        }
    }

    fn key(&mut self, _cx: &ToolContext, key: ToolKey, _mods: Mods) -> Vec<Action> {
        if key == ToolKey::Escape {
            self.state.get_mut().taken.clear();
        }
        vec![]
    }

    fn claims_key(&self, _cx: &ToolContext, key: ToolKey) -> bool {
        key == ToolKey::Escape && !self.state.borrow().taken.is_empty()
    }

    fn ends_on_escape(&self, _cx: &ToolContext) -> bool {
        !self.state.borrow().taken.is_empty()
    }

    fn overlays(&self, cx: &ToolContext) -> Vec<Overlay> {
        self.refresh(cx);
        let state = self.state.borrow();
        let mut out = vec![];
        if let Some((id, index)) = self.hover
            && let Some(f) = found(cx, id)
            && let Some(s) = seams(&f.piece.outline).get(index)
        {
            out.push(Overlay::Path { path: path_of(&f.piece.outline, s), color: FIRST, width: 1.5, dashed: false });
        }
        // The lengths stand apart, also where the two seams lie side by side.
        for (t, (color, share)) in state.taken.iter().zip([(FIRST, 0.35), (SECOND, 0.65)]) {
            let Some(f) = found(cx, t.outline) else { continue };
            let line = &f.piece.outline;
            let all = seams(line);
            let mut path = BezPath::new();
            row(&all, t.first, t.count).for_each(|s| path.extend(path_of(line, s)));
            out.push(Overlay::Path { path, color, width: 3.0, dashed: false });
            let end = to_pt(if t.at_end { t.ends[1] } else { t.ends[0] });
            out.push(Overlay::Anchor { p: end, color, filled: true, size: 9.0 });
            if let Some(s) = row(&all, t.first, t.count).max_by(|a, b| a.length.total_cmp(&b.length)) {
                out.push(Overlay::Measure { p: place_on(line, s, share * s.length), text: cm(t.length) });
            }
        }
        out
    }

    fn cursor(&self, _cx: &ToolContext, _p: Point, _mods: Mods) -> Cursor {
        if self.hover.is_some() { Cursor::Hand } else { Cursor::Crosshair }
    }

    /// `lengths`: of the seams taken (cm). `do` and `length` change them.
    fn options(&self) -> Value {
        let state = self.state.borrow();
        json!({ "lengths": state.taken.iter().map(|t| t.length).collect::<Vec<_>>() })
    }

    fn check_option(&self, key: &str, value: &Value) -> Result<(), String> {
        match key {
            "length" => crate::option_check::number(key, value, 0.01, 10_000.0),
            "do" if ask(value).is_some() => Ok(()),
            "do" => Err("`do` must be \"first\", \"second\", \"flip\" or \"clear\"".into()),
            _ => Err(crate::option_check::unknown(key)),
        }
    }

    fn set_option(&mut self, key: &str, value: &Value) {
        let asked = match key {
            "length" => value.as_f64().map(Ask::Length),
            "do" => ask(value),
            _ => None,
        };
        self.asked.extend(asked);
    }

    fn options_set(&mut self, cx: &ToolContext) -> Vec<Action> {
        self.refresh(cx);
        let mut out = vec![];
        for asked in std::mem::take(&mut self.asked) {
            let state = self.state.get_mut();
            match asked {
                Ask::Match(i) => {
                    if let Some(length) = state.taken.get(1 - i.min(1)).map(|t| t.length) {
                        out.extend(self.fit(cx, i, length));
                    }
                }
                Ask::Length(v) => {
                    if let Some(i) = state.taken.len().checked_sub(1) {
                        out.extend(self.fit(cx, i, v));
                    }
                }
                Ask::Flip => state.taken.iter_mut().for_each(|t| t.at_end = !t.at_end),
                Ask::Clear => state.taken.clear(),
            }
        }
        out
    }

    fn deactivate(&mut self, _cx: &ToolContext) -> Vec<Action> {
        *self = Self::default();
        vec![]
    }
}

fn ask(value: &Value) -> Option<Ask> {
    Some(match value.as_str()? {
        "first" => Ask::Match(0),
        "second" => Ask::Match(1),
        "flip" => Ask::Flip,
        "clear" => Ask::Clear,
        _ => return None,
    })
}
