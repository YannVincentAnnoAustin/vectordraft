//! Copying a piece out by its lines: a click picks the first one, the right button all others, and the
//! next click copies what they go around.

use std::cell::RefCell;
use std::sync::Arc;

use craft_geom::kurbo::{Affine, BezPath, Circle, ParamCurve, Shape};
use craft_geom::{Point, Rect};
use schnitt_kern::Line;
use schnitt_kern::measure::{length, seam_line, seams};
use schnitt_kern::picked::{Around, PickError, around};
use serde_json::json;
use vectorcraft_doc::{Document, NodeId};

use super::super::bridge::{PT_PER_CM, to_cm, to_pt};
use super::super::draft::{board_at, constructions};
use super::super::pick::REACH;
use super::{HOVER, TAKEN, draft_lines};
use crate::{Action, Overlay, PointerKind, ToolContext};

const TINT: [u8; 4] = [230, 90, 20, 60];
const OPEN: [u8; 3] = [200, 30, 30];
/// The radius of the ring around an open end (screen pixels).
const RING: f64 = 7.0;
/// How much farther away a less likely line counts, as a share of the reach.
const BESIDE: f64 = 0.4;
pub const NO_LINE: &str = "There is no line here";
const OTHER_BOARD: &str = "This line is on another artboard. Escape clears the choice, then you can begin there";

/// A line as it is picked: one drawn path, or where it has corners the stretch between two of them.
#[derive(Clone, Debug)]
pub struct Stroke {
    pub line: Line,
    /// The number of the drawn line it is of, in [`Strokes::lines`].
    pub of: usize,
    /// It is a construction line.
    helps: bool,
    /// The pieces it was drawn for, none when it lies on any.
    names: Vec<String>,
    length: f64,
    /// What it lies in (cm).
    bounds: Rect,
}

/// The lines on an artboard that can be picked.
#[derive(Clone, Debug, Default)]
pub struct Strokes {
    /// The drawn lines, each with its path.
    pub lines: Vec<(NodeId, Line)>,
    pub all: Vec<Stroke>,
}

impl Strokes {
    /// Those on the artboard at `at` (pt).
    pub fn on(doc: &Document, isolation: Option<NodeId>, at: Point) -> Self {
        let lines = draft_lines(doc, isolation, Some(at));
        let mut all = vec![];
        let drawn = constructions(doc, &lines);
        for (of, ((_, line), how)) in lines.iter().zip(&drawn).enumerate() {
            let parts = seams(line);
            let whole = parts.len() < 2;
            let stretches = if whole { vec![line.clone()] } else { parts.iter().map(|s| seam_line(line, s)).collect() };
            all.extend(stretches.into_iter().filter(|l| l.segments() > 0).map(|line| Stroke {
                bounds: line.to_path().control_box(),
                length: length(&line),
                line,
                of,
                helps: how.dashed,
                names: how.of.clone(),
            }));
        }
        Self { lines, all }
    }

    /// The number of the line nearest to `p`, no farther away than `reach` (pt). Of lines on each other it
    /// is one that bounds a piece, then the shortest one, as a longer one is found where it goes on, then
    /// the upper one.
    pub fn at(&self, p: Point, reach: f64) -> Option<usize> {
        self.best(p, reach, |_| 0.0)
    }

    /// The number of the line that is meant by a click at `p` when `picked` are picked already. Of lines
    /// close beside each other that is one that bounds a piece, and one for the same piece as those picked.
    pub fn aimed(&self, p: Point, reach: f64, picked: &[usize]) -> Option<usize> {
        let named: Vec<&Vec<String>> = picked.iter().filter_map(|i| self.all.get(*i)).map(|s| &s.names).filter(|n| !n.is_empty()).collect();
        let other = |s: &Stroke| {
            let shared = |of: &[String]| of.iter().any(|n| named.iter().all(|names| names.contains(n)));
            !s.names.is_empty() && named.first().is_some_and(|names| shared(names)) && !shared(&s.names)
        };
        let back = reach / PT_PER_CM * BESIDE;
        self.best(p, reach, |s| f64::from(u8::from(s.helps) + u8::from(other(s))) * back)
    }

    /// The line within `reach` (pt) of `p` that is nearest after `back` (cm) puts it back by so much.
    fn best(&self, p: Point, reach: f64, back: impl Fn(&Stroke) -> f64) -> Option<usize> {
        let (p, reach) = (to_cm(p), reach / PT_PER_CM);
        let mut best: Option<(f64, usize)> = None;
        for (i, s) in self.all.iter().enumerate().filter(|(_, s)| s.bounds.inflate(reach, reach).contains(p)) {
            let Some(d) = s.line.nearest(p).map(|n| n.distance).filter(|d| *d <= reach).map(|d| d + back(s)) else { continue };
            let over = |o: &Stroke| (s.helps, s.length).partial_cmp(&(o.helps, o.length + 1e-9)).is_some_and(|c| c.is_le());
            let wins = best.is_none_or(|(least, k)| d < least - 1e-9 || (d < least + 1e-9 && self.all.get(k).is_some_and(over)));
            if wins {
                best = Some((d.min(best.map_or(d, |b| b.0)), i));
            }
        }
        best.map(|(_, i)| i)
    }

    /// A place on line `i` near `p` at which it is found again, not one that crosses it there (pt).
    fn place(&self, i: usize, p: Point) -> Option<Point> {
        let line = &self.all.get(i)?.line;
        let near = to_pt(line.nearest(to_cm(p))?.p);
        let along = line.iter_segments().flat_map(|s| [0.5, 0.3, 0.7, 0.1, 0.9, 0.02, 0.98].map(|t| to_pt(s.eval(t))));
        std::iter::once(near).chain(along).find(|q| self.at(*q, 1e-3) == Some(i)).or(Some(near))
    }

    /// The piece that the lines `picked` go around.
    pub fn around(&self, picked: &[usize]) -> Result<Around, PickError> {
        around(&picked.iter().filter_map(|i| self.all.get(*i)).map(|s| s.line.clone()).collect::<Vec<_>>())
    }

    fn path(&self, i: usize) -> Option<BezPath> {
        self.all.get(i).map(|s| Affine::scale(PT_PER_CM) * s.line.to_path())
    }
}

/// What picked lines make.
type Made = Arc<Result<Around, PickError>>;

/// The lines of an artboard, and what the picked ones make, kept while neither changes.
struct Known {
    revision: (u64, u64),
    board: Option<usize>,
    strokes: Arc<Strokes>,
    made: Option<(Vec<usize>, Made)>,
}

/// The lines picked so far.
#[derive(Default)]
pub(super) struct Picks {
    known: RefCell<Option<Known>>,
    hover: Option<Point>,
    /// A place on each line picked (pt).
    places: Vec<Point>,
}

impl Picks {
    pub fn len(&self) -> usize {
        self.places.len()
    }

    pub fn clear(&mut self) {
        self.places.clear();
    }

    pub fn leave(&mut self) {
        self.hover = None;
        self.clear();
    }

    /// The lines on the artboard of the first one picked, or else on the one at `at`.
    fn strokes(&self, cx: &ToolContext, at: Point) -> Arc<Strokes> {
        let at = self.places.first().copied().unwrap_or(at);
        let board = board_at(cx.doc, at);
        let mut known = self.known.borrow_mut();
        if let Some(k) = known.as_ref().filter(|k| k.revision == cx.revision && k.board == board) {
            return k.strokes.clone();
        }
        let strokes = Arc::new(Strokes::on(cx.doc, cx.isolation, at));
        *known = Some(Known { revision: cx.revision, board, strokes: strokes.clone(), made: None });
        strokes
    }

    /// The numbers of the picked lines that are still there.
    fn picked(&self, strokes: &Strokes) -> Vec<usize> {
        self.places.iter().filter_map(|p| strokes.at(*p, 1e-3)).collect()
    }

    fn made(&self, strokes: &Strokes, picked: Vec<usize>) -> Made {
        let mut known = self.known.borrow_mut();
        if let Some((_, made)) = known.as_ref().and_then(|k| k.made.as_ref()).filter(|(of, _)| *of == picked) {
            return made.clone();
        }
        let made = Arc::new(strokes.around(&picked));
        if let Some(k) = known.as_mut() {
            k.made = Some((picked, made.clone()));
        }
        made
    }

    /// Pick the line at `p`, or take it off again.
    fn pick(&mut self, cx: &ToolContext, p: Point) -> Vec<Action> {
        let strokes = self.strokes(cx, p);
        // A line that was deleted meanwhile is not picked any more.
        self.places.retain(|q| strokes.at(*q, 1e-3).is_some());
        let reach = cx.tol(REACH);
        let picked = self.picked(&strokes);
        let Some(place) = strokes.aimed(p, reach, &picked).and_then(|i| strokes.place(i, p)) else {
            let elsewhere = self.places.first().is_some_and(|q| board_at(cx.doc, *q) != board_at(cx.doc, p))
                && Strokes::on(cx.doc, cx.isolation, p).at(p, reach).is_some();
            return vec![Action::Status(if elsewhere { OTHER_BOARD } else { NO_LINE }.into())];
        };
        // Where lines are on each other all along, the place finds only one of them.
        match strokes.at(place, 1e-3).and_then(|i| picked.iter().position(|k| *k == i)) {
            Some(k) => {
                self.places.remove(k);
            }
            None => self.places.push(place),
        }
        vec![Action::Status(String::new())]
    }

    /// Copy what the lines go around, or say why that is no piece.
    pub fn copy(&mut self, cx: &ToolContext, with_lines: bool) -> Vec<Action> {
        let Some(first) = self.places.first().copied() else { return vec![] };
        let strokes = self.strokes(cx, first);
        self.places.retain(|q| strokes.at(*q, 1e-3).is_some());
        if let Err(e) = &*self.made(&strokes, self.picked(&strokes)) {
            return vec![Action::Status(e.to_string())];
        }
        let edges: Vec<[f64; 2]> = std::mem::take(&mut self.places).into_iter().map(|p| [p.x, p.y]).collect();
        vec![Action::Exec(super::COMMAND.into(), json!({ "edges": edges, "lines": with_lines }))]
    }

    pub fn pointer(&mut self, cx: &ToolContext, kind: PointerKind, p: Point, with_lines: bool) -> Vec<Action> {
        self.hover = Some(p);
        match kind {
            PointerKind::Down if self.places.is_empty() => self.pick(cx, p),
            PointerKind::Down => self.copy(cx, with_lines),
            _ => vec![],
        }
    }

    pub fn secondary(&mut self, cx: &ToolContext, p: Point) -> Vec<Action> {
        if !p.is_finite() {
            return vec![];
        }
        self.hover = Some(p);
        self.pick(cx, p)
    }

    pub fn overlays(&self, cx: &ToolContext) -> Vec<Overlay> {
        let Some(at) = self.places.first().copied().or(self.hover) else { return vec![] };
        let strokes = self.strokes(cx, at);
        let line = |i: usize, color, width| strokes.path(i).map(|path| Overlay::Path { path, color, width, dashed: false });
        let picked = self.picked(&strokes);
        let mut out = vec![];
        let mut ends = vec![];
        if !picked.is_empty() {
            match &*self.made(&strokes, picked.clone()) {
                Ok(made) => out.push(Overlay::Tint { path: Affine::scale(PT_PER_CM) * made.outline.to_path(), color: TINT }),
                Err(PickError::Open(at)) => ends.clone_from(at),
                Err(_) => {}
            }
        }
        out.extend(picked.iter().filter_map(|i| line(*i, TAKEN, 2.5)));
        out.extend(self.hover.and_then(|p| strokes.aimed(p, cx.tol(REACH), &picked)).and_then(|i| line(i, HOVER, 1.5)));
        let ring = |p: Point| Circle::new(to_pt(p), cx.tol(RING)).to_path(cx.tol(0.1));
        out.extend(ends.into_iter().map(|p| Overlay::Path { path: ring(p), color: OPEN, width: 2.0, dashed: false }));
        out
    }
}
