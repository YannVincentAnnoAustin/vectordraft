//! Working on a loose draft at once: the pattern-cutting tools change pieces, and a draft has only
//! lines. A press on one takes its pieces onto the next step's artboard first, moves the view there
//! by exactly as far, and then reaches the tool, so that the drag goes on on the copy. For Cut and Turn
//! a line drawn across the draft is shown, and it bounds no piece when it is pressed.

use std::sync::Arc;

use craft_geom::{Point, Vec2};
use serde_json::json;
use vectorcraft_doc::NodeId;
use vectorcraft_engine::ViewInfo;
use vectorcraft_tools::schnitt::draft::{Draft, board_at, draft_at, draft_without, on_piece};
use vectorcraft_tools::schnitt::pick::LINE_REACH;
use vectorcraft_tools::schnitt::{TOOLS, copy, label, smooth, turn};
use vectorcraft_tools::{Mods, Overlay, PointerEvent, PointerKind};

use crate::VectorcraftApp;

/// How near the pointer must be to a piece or a draft (screen pixels).
const REACH: f64 = 12.0;
const COLOR: [u8; 3] = [0, 120, 215];

/// The draft looked at last, kept while the document stays as it is.
#[derive(Clone)]
pub(crate) struct Known {
    revision: (u64, u64),
    board: Option<usize>,
    draft: Arc<Draft>,
    /// The draft looked at with one of its lines bounding no piece.
    without: Option<(NodeId, Arc<Draft>)>,
}

/// Where a press on a draft took its pieces from: undoing that brings the view back.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Taken {
    doc: u64,
    /// The new artboard, and the one that was active before.
    board: usize,
    before: usize,
    by: Vec2,
}

/// The draft at `at` when a press there takes its pieces, and the number of the one it is on: the
/// tool works on pieces and has not begun anything, and there is a draft but no piece at `at`.
fn loose(app: &mut VectorcraftApp, at: Point, view: ViewInfo) -> Option<(Arc<Draft>, usize)> {
    let tool = app.session.tool_id();
    if [copy::ID, label::ID, smooth::ID].contains(&tool) || !TOOLS.iter().any(|t| t.id == tool) || !at.is_finite() {
        return None;
    }
    if app.session.tool_busy() || app.session.tool_ends_on_escape(view) {
        return None;
    }
    let reach = REACH / view.zoom.max(1e-6);
    let st = app.session.active()?;
    if on_piece(&st.doc, st.isolation, at, reach) {
        return None;
    }
    let (revision, board) = ((st.uid, st.revision), board_at(&st.doc, at));
    let known = app.canvas.draft.take().filter(|k| k.revision == revision && k.board == board);
    let known = known.unwrap_or_else(|| Known { revision, board, draft: Arc::new(draft_at(&st.doc, st.isolation, at)), without: None });
    let draft = known.draft.clone();
    app.canvas.draft = Some(known);
    let on = draft.piece_at(at, reach)?;
    Some((draft, on))
}

/// The line at `at` that Cut and Turn would cut a piece of the draft along.
fn cut_line(app: &mut VectorcraftApp, at: Point, view: ViewInfo) -> Option<turn::DraftLine> {
    if app.session.tool_id() != turn::ID {
        return None;
    }
    let st = app.session.active()?;
    let known = app.canvas.draft.as_mut()?;
    turn::draft_line(&st.doc, st.isolation, at, LINE_REACH / view.zoom.max(1e-6), |id| {
        let without = match &known.without {
            Some((line, draft)) if *line == id => draft.clone(),
            _ => Arc::new(draft_without(&st.doc, st.isolation, at, Some(id))),
        };
        known.without = Some((id, without.clone()));
        without
    })
}

/// The press `ev` as the tool is to get it: on a loose draft it takes the pieces first, and is on
/// the copy then.
pub(crate) fn press(app: &mut VectorcraftApp, ev: &PointerEvent, view: ViewInfo) -> PointerEvent {
    let mut ev = *ev;
    if ev.kind != PointerKind::Down || app.session.press_lends_tool(&ev, view) || loose(app, ev.pos, view).is_none() {
        return ev;
    }
    // A line to a dart's tip would divide the draft in two there.
    let cut = cut_line(app, ev.pos, view).filter(|c| c.to_tip).map(|c| c.id.0);
    match app.run("schnitt.take", json!({ "at": [ev.pos.x, ev.pos.y], "cut": cut })) {
        Ok(done) => {
            let by = |i: usize| done["by"][i].as_f64().unwrap_or(0.0);
            let by = Vec2::new(by(0), by(1));
            let index = done["index"].as_u64().and_then(|i| usize::try_from(i).ok());
            app.sync_views();
            let doc = app.session.active().map(|d| d.uid);
            if let (Some(v), Some(board), Some(doc)) = (app.view_mut(), index, doc) {
                let before = std::mem::replace(&mut v.artboard, board);
                v.center += by;
                // The canvas, which may be in the middle of a pass, takes its view from here.
                let center = v.center;
                app.canvas.draft_center = Some(center);
                app.canvas.taken = Some(Taken { doc, board, before, by });
            }
            ev.pos += by;
            app.canvas.said = Some(app.ui.status.clone());
            app.canvas.grab = app.canvas.grab.map(|p| p + by);
        }
        Err(e) => app.status(e),
    }
    ev
}

/// After the tool got `kind`: what was said about the pieces shows until the button is up, unless the
/// tool has something to say itself.
pub(crate) fn told(app: &mut VectorcraftApp, kind: PointerKind) {
    let said = match kind {
        PointerKind::Up => app.canvas.said.take(),
        _ => app.canvas.said.clone(),
    };
    if let Some(said) = said.filter(|_| app.ui.status.is_empty()) {
        app.status(said);
    }
}

/// Where the view was in a document before it moved to the pieces of its last step.
pub struct Left {
    doc: u64,
    steps: usize,
    zoom: f64,
    center: craft_geom::Point,
}

pub(crate) fn leave(app: &mut VectorcraftApp) {
    let at = app.session.active().map(|d| (d.uid, d.history.undo.len()));
    app.canvas.left = at.zip(app.view()).map(|((doc, steps), v)| Left { doc, steps, zoom: v.zoom, center: v.center });
}

/// After an undo: when it took the artboard on show away, go back to where the work came from.
pub(crate) fn undone(app: &mut VectorcraftApp) {
    let Some((doc, boards)) = app.session.active().map(|d| (d.uid, d.doc.artboards.len())) else { return };
    let Some(shown) = app.view().map(|v| v.artboard) else { return };
    // The step had moved the view to pieces that are gone.
    let steps = app.session.active().map(|d| d.history.undo.len() + 1);
    if let Some(left) = app.canvas.left.take_if(|l| l.doc == doc && Some(l.steps) >= steps)
        && Some(left.steps) == steps
        && let Some(v) = app.view_mut()
    {
        (v.zoom, v.center) = (left.zoom, left.center);
        v.artboard = shown.min(boards.saturating_sub(1));
        return;
    }
    if shown < boards || boards == 0 {
        return;
    }
    match app.canvas.taken.take().filter(|t| t.doc == doc && t.board == shown && t.before < boards) {
        Some(taken) => {
            if let Some(v) = app.view_mut() {
                v.center -= taken.by;
                v.artboard = taken.before;
                let center = v.center;
                app.canvas.draft_center = Some(center);
            }
        }
        // The Artboard tool keeps the selection it has among the artboards that are left.
        None if app.session.tool_id() == "artboard" => {}
        None => super::show_board(app, boards - 1),
    }
}

/// The outlines that a press at the pointer takes, the one it is on stronger than the others.
pub(crate) fn overlays(app: &mut VectorcraftApp, view: ViewInfo) -> Vec<Overlay> {
    let Some(at) = app.hover_doc.filter(|_| app.session.lent_tool_id(&Mods::default()).is_none()) else { return vec![] };
    let Some((draft, on)) = loose(app, at, view) else { return vec![] };
    let width = |i: usize| if i == on { 2.0 } else { 1.0 };
    let mut out: Vec<Overlay> =
        draft.pieces.iter().enumerate().map(|(i, p)| Overlay::Path { path: p.path(), color: COLOR, width: width(i), dashed: false }).collect();
    if let Some(cut) = cut_line(app, at, view) {
        out.push(Overlay::Path { path: cut.path, color: COLOR, width: 3.5, dashed: false });
    }
    out
}
