//! Copying a piece out by its lines: a click picks the first one, the right button all others, and the
//! next click copies what they go around.

use std::cell::RefCell;
use std::sync::Arc;

use craft_geom::kurbo::{Affine, BezPath, Circle, ParamCurve, Shape};
use craft_geom::{Point, Rect};
use schnitt_kern::Line;
use schnitt_kern::measure::{seam_line, seams};
use schnitt_kern::picked::{Around, PickError, around};
use serde_json::json;
use vectorcraft_doc::{Document, NodeId};

use super::super::bridge::{PT_PER_CM, to_cm, to_pt};
use super::super::draft::board_at;
use super::super::pick::REACH;
use super::{HOVER, TAKEN, draft_lines};
use crate::{Action, Overlay, PointerKind, ToolContext};

const TINT: [u8; 4] = [230, 90, 20, 60];
const OPEN: [u8; 3] = [200, 30, 30];
/// The radius of the ring around an open end (screen pixels).
const RING: f64 = 7.0;
pub const NO_LINE: &str = "There is no line here";
const OTHER_BOARD: &str = "This line is on another artboard. Escape clears the choice, then you can begin there";

/// A line as it is picked: one drawn path, or where it has corners the stretch between two of them.
#[derive(Clone, Debug)]
pub struct Stroke {
    pub line: Line,
    /// The number of the drawn line it is of, in [`Strokes::lines`].
    pub of: usize,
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
        for (of, (_, line)) in lines.iter().enumerate() {
            let parts = seams(line);
            let whole = parts.len() < 2;
            let stretches = if whole { vec![line.clone()] } else { parts.iter().map(|s| seam_line(line, s)).collect() };
            all.extend(stretches.into_iter().filter(|l| l.segments() > 0).map(|line| Stroke { bounds: line.to_path().control_box(), line, of }));
        }
        Self { lines, all }
    }

    /// The number of the line nearest to `p`, no farther away than `reach` (pt). Of two lines on each other
    /// it is the upper one.
    pub fn at(&self, p: Point, reach: f64) -> Option<usize> {
        let (p, reach) = (to_cm(p), reach / PT_PER_CM);
        let mut best: Option<(f64, usize)> = None;
        for (i, s) in self.all.iter().enumerate().filter(|(_, s)| s.bounds.inflate(reach, reach).contains(p)) {
            let Some(d) = s.line.nearest(p).map(|n| n.distance).filter(|d| *d <= reach) else { continue };
            if best.is_none_or(|(least, _)| d < least + 1e-9) {
                best = Some((d.min(best.map_or(d, |b| b.0)), i));
            }
        }
        best.map(|(_, i)| i)
    }

    /// A place on line `i` near `p` at which it is found again, not one that crosses it there (pt).
    fn place(&self, i: usize, p: Point) -> Option<Point> {
        let line = &self.all.get(i)?.line;
        let near = to_pt(line.nearest(to_cm(p))?.p);
        let along = line.iter_segments().flat_map(|s| [0.5, 0.3, 0.7, 0.1, 0.9].map(|t| to_pt(s.eval(t))));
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
        let Some(i) = strokes.at(p, reach) else {
            let elsewhere = self.places.first().is_some_and(|q| board_at(cx.doc, *q) != board_at(cx.doc, p))
                && Strokes::on(cx.doc, cx.isolation, p).at(p, reach).is_some();
            return vec![Action::Status(if elsewhere { OTHER_BOARD } else { NO_LINE }.into())];
        };
        match self.picked(&strokes).iter().position(|k| *k == i) {
            Some(k) => {
                self.places.remove(k);
            }
            None => self.places.extend(strokes.place(i, p)),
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
        out.extend(self.hover.and_then(|p| strokes.at(p, cx.tol(REACH))).and_then(|i| line(i, HOVER, 1.5)));
        let ring = |p: Point| Circle::new(to_pt(p), cx.tol(RING)).to_path(cx.tol(0.1));
        out.extend(ends.into_iter().map(|p| Overlay::Path { path: ring(p), color: OPEN, width: 2.0, dashed: false }));
        out
    }
}
