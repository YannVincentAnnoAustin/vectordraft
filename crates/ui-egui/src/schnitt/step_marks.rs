//! The steps of a pattern on the canvas: every piece tinted in the colour of its step, the former shape under a piece
//! that changed, and above each step its tag with the number and the name. Nothing of it is in the document. It shows
//! where the area has steps ([`super::areas::has_steps`]) and only while they are turned on; the tags of sheets always.
//!
//! A click on a tag makes its step the active one, a drag moves the whole step. A tag gives way to the tool where it
//! lies on a piece.

use std::sync::Arc;

use craft::behavior::{CursorIcon, HitLevel, HitPriority, Metrics, PartKey, PressPhase, Sense};
use craft::ui::canvas::{CanvasSpace, canvas_space};
use craft::ui::canvas_controls::path_runs;
use craft::ui::contract::{
    Access, Common, Component, Cx, MeasureCx, Name, Outcome, PaintUi, PartsCx, Pointer as _, Props as _, Remember as _, Role, Show as _,
};
use craft::ui::primitives::{DataWidth, PaintShape, TextRun, fill_polygon};
use craft::ui::runtime::focus::KeyUse;
use craft::ui::style::{ComponentStyle, DataColor, StyleCx, TypeRole};
use craft_geom::{BezPath, Rect as DocRect, Vec2 as DocVec};
use egui::{Color32, CornerRadius, Pos2, Rect, Response, Ui, Vec2, vec2};
use serde_json::json;
use vectorcraft_doc::{BoardRole, Document};
use vectorcraft_tools::schnitt::steps;

use crate::VectorcraftApp;
use crate::canvas::BodyKind;
use crate::canvas::overlays::stroke_run;
use crate::doc_windows::Win;
use crate::state::UiState;

const TAG: PartKey = PartKey::new("stepTag");
/// How strong the tint of a piece and the colour along its outline are.
pub(super) const TINT: u8 = 26;
const EDGE: u8 = 90;
const EDGE_WIDTH: f32 = 3.0;
/// The former shape of a piece.
const FORMER: Color32 = Color32::from_rgb(140, 140, 140);
/// Between a tag and the frame of its step, and around what is in it (screen points).
const GAP: f32 = 6.0;
const PAD: f32 = 3.0;
/// A tag reaches so far beyond the frame of its step, and is only a number below the least width (screen points).
const BEYOND: f32 = 60.0;
const LEAST: f32 = 90.0;

/// A piece as it is drawn over.
struct Piece {
    path: BezPath,
    bounds: DocRect,
    former: Option<BezPath>,
}

/// The colour of the tag of a sheet, which is no step.
const SHEET: [u8; 3] = [100, 100, 100];

/// A step that shows, or a sheet that pieces are laid out on.
pub(crate) struct Mark {
    /// The index of its artboard.
    pub index: usize,
    /// None for a sheet, whose tag only says its name.
    pub number: Option<usize>,
    pub name: String,
    pub color: [u8; 3],
    pub rect: DocRect,
    pieces: Vec<Piece>,
}

/// The steps of a document, kept while it stays as it is.
pub(crate) struct Known {
    doc: u64,
    revision: u64,
    marks: Arc<Vec<Mark>>,
    /// How many pieces belong to each artboard, hidden ones too.
    counts: Arc<Vec<Option<usize>>>,
}

/// What a step is called where it shows.
pub(crate) fn name_of(name: &str, number: usize) -> String {
    let name = name.trim();
    if name.is_empty() { crate::i18n::fmt(tl!("Pattern Step {n}"), &[("n", &number.to_string())]) } else { name.to_owned() }
}

fn marks_in(doc: &Document) -> Vec<Mark> {
    let shown = steps::steps(doc).enumerate().filter(|(_, (_, step))| !step.hidden);
    let mut all: Vec<Mark> = shown
        .filter_map(|(n, (index, step))| {
            let board = doc.artboards.get(index)?;
            let name = name_of(&board.name, n + 1);
            Some(Mark { index, number: Some(n + 1), name, color: steps::color_of(step), rect: board.rect, pieces: vec![] })
        })
        .collect();
    if steps::steps(doc).next().is_none() {
        return all;
    }
    for n in steps::objects(doc) {
        let Some(mark) = steps::board_of(doc, n).and_then(|i| all.iter_mut().find(|m| m.index == i)) else { continue };
        for id in steps::pieces_in(doc, n) {
            let path = doc.node(id).filter(|_| doc.is_visible(id)).and_then(|n| n.path_data());
            let Some((path, bounds)) = path.and_then(|p| Some((p.to_bezpath(), p.control_bounds()?))) else { continue };
            let former = steps::former_shape(doc, id).and_then(|n| n.path_data()).map(|p| p.to_bezpath());
            mark.pieces.push(Piece { path, bounds, former });
        }
    }
    let sheets = doc.artboards.iter().enumerate().filter(|(_, a)| a.role == BoardRole::Sheet);
    all.extend(sheets.map(|(index, a)| Mark { index, number: None, name: a.name.trim().to_owned(), color: SHEET, rect: a.rect, pieces: vec![] }));
    all
}

fn counts_in(doc: &Document) -> Vec<Option<usize>> {
    let mut all = vec![None; doc.artboards.len()];
    if steps::steps(doc).next().is_some() {
        for n in steps::objects(doc) {
            if let Some(count) = steps::board_of(doc, n).and_then(|i| all.get_mut(i)) {
                *count = Some(count.unwrap_or(0) + steps::pieces_in(doc, n).len());
            }
        }
    }
    all
}

/// How many pieces belong to each artboard of the document in front, none where nothing is.
pub(super) fn piece_counts(app: &mut VectorcraftApp) -> Arc<Vec<Option<usize>>> {
    app.session.active_index().and_then(|i| known(app, i)).map(|k| k.counts.clone()).unwrap_or_default()
}

fn marks_of(app: &mut VectorcraftApp, win: Win) -> Option<Arc<Vec<Mark>>> {
    known(app, win.0).map(|k| k.marks.clone())
}

/// The steps of the document `index`, worked out once for each state of it.
fn known(app: &mut VectorcraftApp, index: usize) -> Option<&Known> {
    let st = app.session.documents().get(index)?;
    let (doc, revision) = (st.uid, st.revision);
    if let Some(at) = app.canvas.step_marks.iter().position(|k| k.doc == doc && k.revision == revision) {
        return app.canvas.step_marks.get(at);
    }
    let (marks, counts) = (Arc::new(marks_in(&st.doc)), Arc::new(counts_in(&st.doc)));
    let open: Vec<u64> = app.session.documents().iter().map(|d| d.uid).collect();
    app.canvas.step_marks.retain(|k| k.doc != doc && open.contains(&k.doc));
    app.canvas.step_marks.push(Known { doc, revision, marks, counts });
    app.canvas.step_marks.last()
}

/// Shows the steps of window `win`'s document, and does what the tags are told.
pub(crate) fn show(app: &mut VectorcraftApp, ui: &mut Ui, space: &CanvasSpace, win: Win, kind: BodyKind) {
    // A preview in a panel or window that was kept changed a piece without a command or tool event.
    if kind == BodyKind::Live
        && let super::step::Came::New(around) = super::step::came(app)
    {
        super::reveal(app, around);
    }
    if app.ui.screen_mode == 3 || app.session.tool_id() == "artboard" {
        return;
    }
    let live = kind == BodyKind::Live;
    let all = marks_of(app, win).unwrap_or_default();
    let marks = shown(&app.ui, &all);
    if marks.is_empty() {
        app.canvas.step_held &= !live;
        return;
    }
    let held = live && app.canvas.step_held;
    let takes = live && (held || takes_press(app, ui, space, marks));
    let active = crate::doc_windows::view(app, win).map(|v| v.artboard);
    let done = StepMarks::new(tl!("Pattern Steps"), marks, takes, active).show_at(ui, space.view.rect);
    if !live {
        return;
    }
    app.canvas.step_held = done.held;
    if let Some(index) = done.clicked {
        super::step::choose(app, index);
    }
    if let Some((index, by)) = done.moved
        && let Err(e) = app.run("schnitt.stepMove", json!({ "step": index, "by": [by.x, by.y] }))
    {
        app.status(e);
    }
}

/// Those of `all` that show now: the steps where the area has them, unless they are turned off, and always the sheets,
/// which come last.
fn shown<'a>(ui: &UiState, all: &'a [Mark]) -> &'a [Mark] {
    if super::areas::has_steps(ui) && ui.view.step_colors {
        return all;
    }
    all.iter().position(|m| m.number.is_none()).and_then(|sheets| all.get(sheets..)).unwrap_or_default()
}

/// Would a press at the pointer be for a tag? Not while a tool or the view is in the middle of something, and not on
/// a piece.
fn takes_press(app: &VectorcraftApp, ui: &Ui, space: &CanvasSpace, marks: &[Mark]) -> bool {
    const VIEW: [&str; 3] = ["hand", "zoom", "rotateView"];
    if app.session.tool_busy() || crate::canvas::view_tool_held(app) || VIEW.contains(&app.session.tool_id()) {
        return false;
    }
    let Some(at) = ui.input(|i| i.pointer.latest_pos()).map(|p| space.view.to_doc(p)) else { return true };
    let on = |p: &Piece| p.bounds.contains(at) && schnitt_kern::meet::inside(&p.path, at);
    !marks.iter().flat_map(|m| &m.pieces).any(on)
}

/// The style of the marks; the colours are those of the steps.
#[derive(Clone, Debug, PartialEq, ComponentStyle)]
pub(crate) struct StepMarksStyle {
    #[style(metrics)]
    metrics: Metrics,
}

/// A tag as it is laid out.
#[derive(Clone, Copy)]
struct Tag {
    rect: Rect,
    /// The width of the name; none when only the number shows.
    name: Option<f32>,
}

/// The press on a tag, from its beginning to its end.
#[derive(Clone, Copy, Debug, Default)]
struct Grip {
    held: Option<(usize, Pos2)>,
    by: Vec2,
    drags: bool,
}

/// What the tags were told.
pub(crate) struct StepMarksOutput {
    response: Response,
    /// The step whose tag was clicked.
    clicked: Option<usize>,
    /// The step that was dragged, and how far (pt).
    moved: Option<(usize, DocVec)>,
    /// A tag is held.
    held: bool,
}

impl Outcome for StepMarksOutput {
    type Value = craft::ui::contract::NoValue;

    fn response(&self) -> &Response {
        &self.response
    }
}

#[derive(craft::ui::contract::Component, craft::ui::contract::Props)]
#[component(canvas_control, content_painter)]
struct StepMarks<'a> {
    #[common]
    common: Common,
    marks: &'a [Mark],
    /// The tags take a press.
    takes: bool,
    /// The index of the active artboard.
    active: Option<usize>,
    tags: Vec<Option<Tag>>,
    grip: Grip,
    clicked: Option<usize>,
    moved: Option<(usize, DocVec)>,
}

impl<'a> StepMarks<'a> {
    fn new(label: &'static str, marks: &'a [Mark], takes: bool, active: Option<usize>) -> Self {
        let common = Common::new();
        StepMarks { common, marks, takes, active, tags: vec![], grip: Grip::default(), clicked: None, moved: None }.label(label)
    }

    /// How far the step at `at` is dragged (screen points).
    fn dragged(&self, at: usize) -> Vec2 {
        if self.grip.drags && self.grip.held.is_some_and(|(i, _)| i == at) { self.grip.by } else { Vec2::ZERO }
    }
}

/// The colour of a tag, dark enough for white text.
fn tag_color(c: [u8; 3]) -> DataColor {
    let [r, g, b] = c.map(|v| (f32::from(v) * 0.8) as u8);
    DataColor::new(Color32::from_rgb(r, g, b))
}

fn rgba([r, g, b]: [u8; 3], alpha: u8) -> DataColor {
    DataColor::new(Color32::from_rgba_unmultiplied(r, g, b, alpha))
}

fn name_run(name: &str) -> TextRun<'_> {
    TextRun::new(name).role(TypeRole::BodyStrong).data_color(DataColor::new(Color32::WHITE)).elide()
}

fn frame_of(space: &CanvasSpace, r: DocRect) -> Rect {
    Rect::from_points(&space.view.quad(r))
}

impl Component for StepMarks<'_> {
    const ROLE: Role = Role::GROUP;
    const KEYS: KeyUse = KeyUse::CANVAS;
    const OVERLAYS: bool = false;
    type Style = StepMarksStyle;
    type Output = StepMarksOutput;

    fn style(_: &StyleCx<'_>, _: StepMarksStyleKey) -> StepMarksStyle {
        StepMarksStyle { metrics: Metrics::new() }
    }

    fn measure(&mut self, _: &MeasureCx<'_, Self>) -> Vec2 {
        Vec2::ZERO
    }

    /// The tags, each at the top left above the frame of its step, clear of the ones before.
    fn parts(&mut self, rect: Rect, cx: &mut PartsCx<'_, Self>) {
        let Some(space) = canvas_space(&cx.env) else { return };
        let mut placed: Vec<Rect> = vec![];
        self.tags = self
            .marks
            .iter()
            .map(|m| {
                let frame = frame_of(&space, m.rect);
                let high = cx.layout_at(&name_run("0"), f32::INFINITY).size().y;
                let round = m.number.map_or(0.0, |n| high.max(cx.layout_at(&name_run(&n.to_string()), f32::INFINITY).size().x + 6.0));
                let room = (frame.width() + BEYOND).max(LEAST) - round - 5.0 * PAD;
                let name = (frame.width() >= LEAST / 3.0).then(|| cx.layout_at(&name_run(&m.name), room).size().x);
                let size = vec2(round + 2.0 * PAD + name.map_or(0.0, |w| w + 3.0 * PAD), high + 2.0 * PAD);
                let mut at = Rect::from_min_size(frame.left_top() - vec2(0.0, size.y + GAP), size);
                while let Some(on) = placed.iter().find(|r| r.intersects(at.shrink(0.5))) {
                    at = at.translate(vec2(0.0, on.min.y - 1.0 - at.max.y));
                }
                placed.push(at);
                at.intersects(rect).then_some(Tag { rect: at, name })
            })
            .collect();
        if !self.takes {
            return;
        }
        for (i, tag) in self.tags.iter().enumerate() {
            let Some(tag) = tag.filter(|_| self.marks.get(i).is_some_and(|m| m.number.is_some())) else { continue };
            cx.part(TAG.at(i as u64), tag.rect.intersect(rect))
                .sense(Sense::DRAG | Sense::CLICK)
                .priority(HitPriority::new(HitLevel::Body, 0))
                .cursor(CursorIcon::Grab)
                .pointer_only("the list of the Pattern Steps panel, and the Move Step command");
        }
    }

    fn update(&mut self, cx: &mut Cx<'_, Self>) {
        let Some(space) = canvas_space(&cx.env) else { return };
        let mut grip = cx.press_slot::<Grip>().unwrap_or_default();
        for (i, mark) in self.marks.iter().enumerate() {
            let part = TAG.at(i as u64);
            let Some(result) = cx.part_if_declared(part) else { continue };
            match result.press.phase {
                PressPhase::Down { start, .. } => grip = Grip { held: Some((i, start.origin)), ..Grip::default() },
                PressPhase::DragStart { pos, .. } | PressPhase::Drag { pos, .. } => {
                    if let Some((_, from)) = grip.held {
                        grip.by = pos - from;
                        grip.drags = true;
                    }
                }
                PressPhase::Release { .. } => {
                    let done = std::mem::take(&mut grip);
                    if done.drags && done.by != Vec2::ZERO {
                        self.moved = Some((mark.index, space.view.unmap_vec(done.by)));
                    }
                }
                PressPhase::Cancel { .. } => grip = Grip::default(),
                _ => {}
            }
            if cx.part_activated(part).is_some() {
                self.clicked = Some(mark.index);
            }
        }
        self.grip = grip;
        *cx.press_slot::<Grip>() = grip.held.is_some().then_some(grip);
    }

    fn paint(&mut self, ui: &mut PaintUi<'_>, cx: &Cx<'_, Self>) {
        let Some(space) = canvas_space(&cx.env) else { return };
        let painter = ui.content_painter(cx);
        let (draw, view) = (ui.draw(), &space.view);
        for (i, mark) in self.marks.iter().enumerate() {
            let by = self.dragged(i);
            let runs = |path: &BezPath| {
                let moved = |(points, closed): (Vec<Pos2>, bool)| (points.into_iter().map(|p| p + by).collect::<Vec<_>>(), closed);
                path_runs(view, path).into_iter().map(moved).collect::<Vec<_>>()
            };
            for p in mark.pieces.iter().filter(|p| frame_of(&space, p.bounds).translate(by).intersects(view.rect)) {
                if by != Vec2::ZERO {
                    for (points, closed) in runs(&p.path) {
                        stroke_run(&draw, points, closed, false, DataWidth::points(1.5), rgba(mark.color, 255));
                    }
                    continue;
                }
                for (points, closed) in p.former.iter().flat_map(&runs) {
                    stroke_run(&draw, points, closed, true, DataWidth::points(1.0), DataColor::new(FORMER));
                }
                for (points, closed) in runs(&p.path) {
                    // Without the soft edge of other fills, which makes faint lines across a piece with a dart; the
                    // outline is drawn over it.
                    if points.len() > 2 {
                        painter.data_shapes([egui::Shape::mesh(fill_polygon(&points, rgba(mark.color, TINT).0, 0.0))]);
                    }
                    stroke_run(&draw, points, closed, false, DataWidth::points(EDGE_WIDTH), rgba(mark.color, EDGE));
                }
            }
        }
        for (i, (mark, tag)) in self.marks.iter().zip(&self.tags).enumerate() {
            let Some(tag) = tag else { continue };
            let rect = tag.rect.translate(self.dragged(i));
            let radius = CornerRadius::same((rect.height() / 2.0) as u8);
            if self.active == Some(mark.index) {
                let around = PaintShape::Rect(rect.expand(3.0), CornerRadius::same((rect.height() / 2.0 + 3.0) as u8));
                draw.stroke(&around, DataWidth::points(1.5), tag_color(mark.color));
            }
            draw.data_fill(&PaintShape::Rect(rect, radius), tag_color(mark.color));
            let high = rect.height() - 2.0 * PAD;
            let mut round = Rect::from_min_size(rect.min + Vec2::splat(PAD), vec2(0.0, high));
            if let Some(number) = mark.number.map(|n| n.to_string()) {
                let run = TextRun::new(&number).role(TypeRole::BodyStrong).data_color(tag_color(mark.color));
                let layout = draw.layout(&run, f32::INFINITY);
                round.set_width(high.max(layout.size().x + 6.0));
                draw.data_fill(&PaintShape::Rect(round, CornerRadius::same((high / 2.0) as u8)), DataColor::new(Color32::WHITE));
                draw.galley(round.center() - layout.size() / 2.0, &layout);
            }
            if let Some(width) = tag.name {
                let at = Rect::from_min_size(Pos2::new(round.max.x + 1.5 * PAD, round.min.y), vec2(width + 0.5, high));
                draw.text(at, &name_run(&mark.name));
            }
        }
    }

    fn access(&self, access: &mut Access, _: &Cx<'_, Self>) {
        if !self.takes {
            return;
        }
        for (i, (mark, tag)) in self.marks.iter().zip(&self.tags).enumerate() {
            if let (Some(_), Some(number)) = (tag, mark.number) {
                access.node(TAG.at(i as u64), Role::BUTTON).name = Name::Text(format!("{number} {}", mark.name));
            }
        }
    }

    fn finish(self, cx: Cx<'_, Self>) -> StepMarksOutput {
        StepMarksOutput { response: cx.response.clone(), clicked: self.clicked, moved: self.moved, held: self.grip.held.is_some() }
    }
}
