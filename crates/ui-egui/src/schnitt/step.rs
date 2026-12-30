//! A change to a piece goes on in a new step beside the state before. The view goes with the piece, so that it stays
//! under the pointer ([`came`]), and comes back when the change is undone ([`turned`]).

use craft_geom::{Point, Rect, Vec2};
use serde_json::json;
use vectorcraft_doc::NodeId;
use vectorcraft_engine::{NewStep, PatternWords};
use vectorcraft_tools::schnitt::step;

use crate::VectorcraftApp;
use crate::i18n::LangExt as _;

/// Of so many moves of the view the undo is remembered.
const REMEMBERED: usize = 400;

/// How the names of steps are written: in the interface language, with its decimal sign.
pub(crate) fn words() -> PatternWords {
    PatternWords { say, number }
}

fn say(text: &str) -> String {
    crate::panels::history::step_name(crate::i18n::current(), text).unwrap_or_else(|| text.to_owned())
}

fn number(cm: f64) -> String {
    let region = craft::i18n::Region::from_tag(crate::i18n::current().code());
    let whole = (cm - cm.round()).abs() < 0.05;
    craft::i18n::Format::new(&region, craft::i18n::Digits::Latin).number_ungrouped(cm, usize::from(!whole))
}

/// A move of the view with a piece into another step.
pub(crate) struct Shift {
    doc: u64,
    /// The outline of a piece that moved, and the middle of it where it is now.
    outline: NodeId,
    to: Point,
    by: Vec2,
    /// The artboard shown from then on and the one before, by their ids.
    board: u32,
    before: Option<u32>,
    /// It was undone.
    back: bool,
}

/// What became of the view with the step that the last change made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Came {
    /// There is none.
    No,
    /// The view moved with its pieces.
    Along,
    /// New pieces came, that are in this box (pt).
    New(Rect),
}

/// Fetch the step that the last change made, and move the view with the pieces that moved.
pub(crate) fn came(app: &mut VectorcraftApp) -> Came {
    let Some((doc, step)) = app.session.take_new_step() else { return Came::No };
    if app.session.active().is_none_or(|st| st.uid != doc) {
        return Came::No;
    }
    app.sync_views();
    match step.by {
        Some(by) => {
            along(app, doc, &step, by);
            Came::Along
        }
        // By hand it is where the pointer is.
        None if board_of(app, step.index).is_some_and(|(_, by_hand)| by_hand) => Came::No,
        None => Came::New(step.bounds),
    }
}

/// The id of the artboard `index`, and whether it is a step made by hand.
fn board_of(app: &VectorcraftApp, index: usize) -> Option<(u32, bool)> {
    let board = app.session.active()?.doc.artboards.get(index)?;
    Some((board.id, board.role.step().is_some_and(|s| s.by_hand)))
}

fn middle_of(app: &VectorcraftApp, outline: NodeId) -> Option<Point> {
    Some(app.session.active()?.doc.node(outline)?.geometric_bounds()?.center())
}

fn along(app: &mut VectorcraftApp, doc: u64, step: &NewStep, by: Vec2) {
    let before = app.view().and_then(|v| board_of(app, v.artboard)).map(|(id, _)| id);
    if let Some(v) = app.view_mut() {
        v.artboard = step.index;
    }
    move_view(app, by);
    app.canvas.grab = app.canvas.grab.map(|p| p + by);
    let revision = app.session.active().map(|st| (st.uid, st.revision));
    app.canvas.stepped = revision;
    let shifts = &mut app.canvas.shifts;
    // What was undone cannot come back after a change.
    shifts.retain(|s| s.doc != doc || !s.back);
    if shifts.len() >= REMEMBERED {
        shifts.remove(0);
    }
    if let Some((outline, to)) = step.moved.iter().find_map(|(id, _)| Some((*id, middle_of(app, *id)?))) {
        app.canvas.shifts.push(Shift { doc, outline, to, by, board: step.board, before, back: false });
    }
}

fn move_view(app: &mut VectorcraftApp, by: Vec2) {
    let Some(v) = app.view_mut() else { return };
    v.center += by;
    // The canvas, which may be in the middle of a pass, takes its view from here.
    let center = v.center;
    app.canvas.draft_center = Some(center);
}

/// Did the view just move with the pieces of the last change? What the change asks to show is in it then.
pub(crate) fn went_along(app: &VectorcraftApp) -> bool {
    app.canvas.stepped.is_some() && app.canvas.stepped == app.session.active().map(|st| (st.uid, st.revision))
}

/// Before an undo or redo: is the piece of each move of the view in sight, so that the view goes with it?
pub(crate) fn in_sight(app: &VectorcraftApp) -> Vec<bool> {
    let seen = |s: &Shift| {
        let bounds = app.session.active().filter(|st| st.uid == s.doc).and_then(|st| st.doc.node(s.outline)?.geometric_bounds());
        bounds.is_some_and(|b| touches_view(app, b))
    };
    app.canvas.shifts.iter().map(seen).collect()
}

/// After an undo or redo: move the view with the pieces that went back to where they were, or forth again.
/// `seen` is what [`in_sight`] said before.
pub(crate) fn turned(app: &mut VectorcraftApp, seen: &[bool]) {
    let Some(doc) = app.session.active().map(|st| st.uid) else { return };
    let mut by = Vec2::ZERO;
    let mut board = None;
    let mut shifts = std::mem::take(&mut app.canvas.shifts);
    let all = shifts.iter_mut().zip(seen.iter().copied().chain(std::iter::repeat(false)));
    for (s, seen) in all.filter(|(s, _)| s.doc == doc) {
        let Some(at) = middle_of(app, s.outline) else { continue };
        let back = at.distance(s.to - s.by) < at.distance(s.to);
        if back == s.back {
            continue;
        }
        s.back = back;
        if seen {
            by += if back { -s.by } else { s.by };
        }
        // Of several that went back the first one tells where the work was, of those that came again the last one.
        match (back, &board) {
            (true, Some(_)) => {}
            (true, None) => board = Some(s.before),
            (false, _) => board = Some(Some(s.board)),
        }
    }
    app.canvas.shifts = shifts;
    if by != Vec2::ZERO {
        move_view(app, by);
    }
    let index = board.flatten().and_then(|id| app.session.active()?.doc.artboards.iter().position(|a| a.id == id));
    // Only then: looking at the view takes an artboard that is gone away from it, which `undone` asks about.
    if let Some(index) = index
        && let Some(v) = app.view_mut()
    {
        v.artboard = index;
    }
}

/// Is any part of `r` in view?
fn touches_view(app: &VectorcraftApp, r: Rect) -> bool {
    let scaling = app.ui_scaling();
    app.view().is_some_and(|v| {
        let cv = v.canvas(scaling, v.rect);
        let corners = [(r.x0, r.y0), (r.x1, r.y0), (r.x0, r.y1), (r.x1, r.y1)].map(|p| cv.to_screen(p.into()));
        v.rect.intersects(egui::Rect::from_points(&corners))
    })
}

/// Make the step with the artboard `index` the active one, without moving the view; the Steps tool then puts pieces
/// into it.
pub(crate) fn choose(app: &mut VectorcraftApp, index: usize) {
    crate::panels::artboards::select(app, index);
    let id = board_of(app, index).map(|(id, _)| id);
    if app.session.tool_id() == step::ID {
        super::set_options(app, step::ID, id.map(|id| json!({ "step": id })));
    }
}
