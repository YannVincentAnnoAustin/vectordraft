//! The Match Seams tool: measures two seams that are sewn together and makes one as long as the
//! other. A click takes a seam, a second click the other one; with Shift a click adds the seam
//! beside the one taken last, also beyond an open dart, so that both count as one. The end that will move is marked: it is the
//! one the click was nearer to.

use std::cell::RefCell;

use craft_geom::kurbo::BezPath;
use craft_geom::{Point, Vec2};
use schnitt_kern::measure::{Seam, seams};
use schnitt_kern::over::Seams;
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
pub const NOT_BESIDE: &str = "This seam is not beside the one you took. Click it without Shift to take it as the second one";
/// Two points nearer than this are the same corner (cm).
const SAME: f64 = 1e-3;

/// One or more seams in a row, taken as one.
#[derive(Clone, Debug, PartialEq)]
struct Taken {
    outline: NodeId,
    /// The numbers of the seams along the outline. The legs of a dart between two of them are left out.
    parts: Vec<usize>,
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

/// The seams with the numbers `parts`.
fn row<'a>(all: &'a [Seam], parts: &'a [usize]) -> impl Iterator<Item = &'a Seam> {
    parts.iter().filter_map(|i| all.get(*i))
}

fn taken(outline: NodeId, all: &[Seam], parts: Vec<usize>, at_end: bool) -> Option<Taken> {
    let (start, end) = (row(all, &parts).next()?.start, row(all, &parts).last()?.end);
    let length = row(all, &parts).map(|s| s.length).sum();
    Some(Taken { outline, parts, at_end, ends: [start, end], length })
}

/// The seams `parts` with seam `i`, when it is right beside them or beyond the dart beside them, and
/// whether it is at their end.
fn joined(at: &Seams, parts: &[usize], i: usize) -> Option<(Vec<usize>, bool)> {
    let n = at.all.len();
    let (first, last) = (*parts.first()?, *parts.last()?);
    let beside = |k: usize, on: bool| i == if on { (k + 1) % n } else { (k + n - 1) % n } || at.beyond(k, on).is_some_and(|(_, next)| next == i);
    if beside(last, true) {
        return Some((parts.iter().copied().chain([i]).collect(), true));
    }
    beside(first, false).then(|| ([i].into_iter().chain(parts.iter().copied()).collect(), false))
}

/// The seams at the end that moves which follow each other without a dart between them.
fn moving(t: &Taken, n: usize) -> &[usize] {
    let next = |w: &[usize]| matches!(w, [a, b] if (a + 1) % n == *b);
    let from = t.parts.windows(2).rposition(|w| !next(w)).map_or(0, |i| i + 1);
    let to = t.parts.windows(2).position(|w| !next(w)).map_or(t.parts.len(), |i| i + 1);
    (if t.at_end { t.parts.get(from..) } else { t.parts.get(..to) }).unwrap_or(&[])
}

/// The seams `t` had, on the piece as it is now.
fn again(t: &Taken, all: &[Seam]) -> Option<Taken> {
    let near = |a: Point, b: Point| a.distance(b) < SAME;
    let n = all.len();
    let first = t.parts.first().copied().unwrap_or(0);
    let from = |i: usize| t.parts.iter().map(|k| (k + i) % n).collect();
    let at = |i: usize| taken(t.outline, all, from(i + n - first % n), t.at_end);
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
        let all = Seams::of(&at.found.piece.outline);
        if add && let Some(last) = state.taken.last_mut().filter(|t| t.outline == at.found.outline && !t.parts.contains(&at.index)) {
            let more = joined(&all, &last.parts, at.index).filter(|_| last.parts.len() + 2 <= all.all.len());
            let Some(t) = more.and_then(|(parts, at_end)| taken(last.outline, &all.all, parts, at_end)) else {
                return vec![Action::Status(NOT_BESIDE.into())];
            };
            *last = t;
            return vec![Action::Status(String::new())];
        }
        if state.taken.len() > 1 {
            state.taken.clear();
        }
        let new = taken(at.found.outline, &all.all, vec![at.index], at.at_end);
        match (new, state.taken.first()) {
            // The same seam again: its other end moves.
            (Some(new), Some(old)) if new.outline == old.outline && old.parts.starts_with(&new.parts) => state.taken = vec![new],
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
        let part = moving(t, all.len());
        let (Some(first), Some(a), Some(b)) = (part.first(), row(&all, part).next(), row(&all, part).last()) else { return vec![] };
        // Beyond a dart the seam keeps its length.
        let rest = t.length - row(&all, part).map(|s| s.length).sum::<f64>();
        let length = length - rest;
        let made = match seam::fit(&f.piece.outline, Stretch { from: a.from, to: b.to }, t.at_end, length) {
            Ok(made) => made,
            Err(e) => return vec![Action::Status(e.to_string())],
        };
        let p = json!({ "id": t.outline.0, "seam": first, "count": part.len(), "length": length, "atEnd": t.at_end });
        // What the panel shows until the document is at hand again.
        t.length = rest + seam::length(&made.line, made.stretch);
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

    fn pieces_moved(&mut self, outlines: &[NodeId], by: Vec2) {
        for t in self.state.get_mut().taken.iter_mut().filter(|t| outlines.contains(&t.outline)) {
            t.ends.iter_mut().for_each(|p| *p += by / bridge::PT_PER_CM);
        }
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
            row(&all, &t.parts).for_each(|s| path.extend(path_of(line, s)));
            out.push(Overlay::Path { path, color, width: 3.0, dashed: false });
            let end = to_pt(if t.at_end { t.ends[1] } else { t.ends[0] });
            out.push(Overlay::Anchor { p: end, color, filled: true, size: 9.0 });
            if let Some(s) = row(&all, &t.parts).max_by(|a, b| a.length.total_cmp(&b.length)) {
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
