//! Loose drafts: lines that are no pieces yet, such as an inserted basic block, and the pieces that
//! can be taken from them.

use craft_geom::Point;
use craft_geom::kurbo::Affine;
use schnitt_kern::draft::{enclosed, off};
use schnitt_kern::{Line, meet};
use vectorcraft_doc::{Document, NodeId, NodeKind};

use super::bridge::{self, PT_PER_CM, to_cm};
use super::copy::draft_lines;
use super::profile::{Role, profile_of, role_of};

/// How near a line must run to one of the draft to take its look along (cm).
const ALONG: f64 = 0.05;

/// How a line is drawn on a piece.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Drawn {
    /// Dashed, as construction lines are.
    pub dashed: bool,
    /// The path with a line profile that it is copied from: it keeps the look and the profile.
    pub from: Option<NodeId>,
}

impl From<bool> for Drawn {
    fn from(dashed: bool) -> Self {
        Self { dashed, from: None }
    }
}

/// A line with how it is drawn.
pub type Stroked = (Line, Drawn);

/// A line of a draft.
#[derive(Clone, Debug, PartialEq)]
pub struct Construction {
    pub line: Line,
    /// It bounds no piece: it is drawn dashed, as construction lines are, or has a line profile that says so.
    pub dashed: bool,
    /// Its path, when that has a line profile, which its copies keep.
    pub from: Option<NodeId>,
    /// The pieces it was drawn for, as the pattern file names them. None when it lies on any.
    pub of: Vec<String>,
}

impl Construction {
    /// May it lie on `piece`?
    pub fn goes_on(&self, piece: &DraftPiece) -> bool {
        self.of.is_empty() || piece.known_as.as_ref().is_none_or(|name| self.of.contains(name))
    }
}

/// A piece that a draft holds, in centimetres and at its place in the draft.
#[derive(Clone, Debug, PartialEq)]
pub struct DraftPiece {
    pub name: Option<String>,
    /// What the draft's lines call it, when it was given with them.
    pub known_as: Option<String>,
    pub outline: Line,
    /// The path with a line profile that its outline takes the look and the profile of.
    pub edge: Option<NodeId>,
    /// Its darts and other lines drawn on it.
    pub inner: Vec<Stroked>,
    pub notches: Vec<Point>,
    /// It is a piece already, not only lines of a draft.
    pub finished: bool,
}

impl DraftPiece {
    /// Its outline on the page (pt).
    pub fn path(&self) -> craft_geom::kurbo::BezPath {
        Affine::scale(PT_PER_CM) * self.outline.to_path()
    }
}

/// The draft on an artboard.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draft {
    /// The artboard it is on.
    pub board: Option<usize>,
    pub pieces: Vec<DraftPiece>,
    /// How many narrow strips beside its pieces were left out, because it cannot be told whether
    /// they belong to them. None when the draft knows its pieces.
    pub strips: usize,
    /// All its lines.
    pub lines: Vec<Construction>,
}

impl Draft {
    /// The smallest piece that `p` (pt) is on, or else the nearest one within `reach` (pt).
    pub fn piece_at(&self, p: Point, reach: f64) -> Option<usize> {
        let p = to_cm(p);
        let all = || self.pieces.iter().enumerate();
        let size = |a: &DraftPiece| schnitt_kern::measure::area(&a.outline);
        let on = all().filter(|(_, a)| meet::inside(&a.outline.to_path(), p)).min_by(|a, b| size(a.1).total_cmp(&size(b.1)));
        let near = || {
            let far = |a: &DraftPiece| a.outline.nearest(p).map_or(f64::MAX, |n| n.distance);
            all().map(|(i, a)| (i, far(a))).filter(|(_, d)| *d * PT_PER_CM <= reach).min_by(|a, b| a.1.total_cmp(&b.1))
        };
        on.map(|(i, _)| i).or_else(|| near().map(|(i, _)| i))
    }
}

/// The number of the artboard at `p`.
pub fn board_at(doc: &Document, p: Point) -> Option<usize> {
    doc.artboards.iter().rposition(|a| a.rect.contains(p))
}

/// Is there a piece to work on at `at` (pt), or within `reach` (pt) of it?
pub fn on_piece(doc: &Document, isolation: Option<NodeId>, at: Point, reach: f64) -> bool {
    let p = to_cm(at);
    bridge::outlines(doc, isolation).into_iter().any(|id| {
        let Some((n, path)) = doc.node(id).and_then(|n| Some((n, n.path_data()?))) else { return false };
        let near = path.control_bounds().is_some_and(|b| b.inflate(reach, reach).contains(at));
        near && bridge::first_line(n).is_some_and(|l| meet::inside(&l.to_path(), p) || l.nearest(p).is_some_and(|n| n.distance * PT_PER_CM <= reach))
    })
}

/// The draft at `at`: every visible line of its artboard that is not on a piece already, and the
/// pieces it holds. A basic block from a file knows its pieces; otherwise they are what the solid
/// lines enclose.
pub fn draft_at(doc: &Document, isolation: Option<NodeId>, at: Point) -> Draft {
    draft_without(doc, isolation, at, None)
}

/// The draft at `at` in which the line `cut`, which a piece is to be cut along, bounds no piece. It
/// stays among the draft's lines.
pub fn draft_without(doc: &Document, isolation: Option<NodeId>, at: Point, cut: Option<NodeId>) -> Draft {
    let loose = |id: NodeId| bridge::outline_of(doc, id).is_none();
    let all: Vec<(NodeId, Line)> = draft_lines(doc, isolation, Some(at)).into_iter().filter(|(id, _)| loose(*id)).collect();
    let lines = constructions(doc, &all);
    let board = board_at(doc, at);
    let known = known(doc, board, &lines);
    let dressed = |pieces: Vec<DraftPiece>| pieces.into_iter().map(|p| dressed(doc, p, &lines)).collect();
    if !known.is_empty() {
        return Draft { board, pieces: dressed(known), strips: 0, lines };
    }
    let solid: Vec<Line> = all.iter().zip(&lines).filter(|((id, _), l)| !l.dashed && Some(*id) != cut).map(|(_, l)| l.line.clone()).collect();
    let found = enclosed(&solid).unwrap_or_default();
    let piece = |e: schnitt_kern::draft::Enclosed| DraftPiece {
        name: None,
        known_as: None,
        outline: e.outline,
        edge: None,
        inner: e.darts.into_iter().map(|d| (d, false.into())).collect(),
        notches: vec![],
        finished: false,
    };
    Draft { board, pieces: dressed(found.pieces.into_iter().map(piece).collect()), strips: found.strips, lines }
}

/// `piece` with the looks its lines get from those `lines` of the draft that have a profile. The lines
/// of a piece are put together from the draft's, or lie on them.
pub fn dressed(doc: &Document, mut piece: DraftPiece, lines: &[Construction]) -> DraftPiece {
    let lines: Vec<(NodeId, &Line)> = lines.iter().filter_map(|l| Some((l.from?, &l.line))).collect();
    let main: Vec<(NodeId, &Line)> = lines.iter().filter(|(id, _)| bounds(doc, *id)).copied().collect();
    piece.edge = piece.edge.or_else(|| under(doc, &piece.outline, &main));
    for (line, drawn) in &mut piece.inner {
        drawn.from = drawn.from.or_else(|| under(doc, line, &lines));
    }
    piece
}

/// The first of `lines` that `line` runs along, when it runs along them all the way and they have one
/// and the same profile.
fn under(doc: &Document, line: &Line, lines: &[(NodeId, &Line)]) -> Option<NodeId> {
    use craft_geom::kurbo::ParamCurve;
    if lines.is_empty() {
        return None;
    }
    let near = |p: Point| lines.iter().find(|(_, l)| l.nearest(p).is_some_and(|n| n.distance < ALONG)).map(|(id, _)| *id);
    let profile = |id: NodeId| doc.node(id).and_then(profile_of);
    let mut first = None;
    for p in line.iter_segments().flat_map(|s| [0.1, 0.5, 0.9].map(|t| s.eval(t))) {
        let id = near(p)?;
        if profile(*first.get_or_insert(id)) != profile(id) {
            return None;
        }
    }
    first
}

/// `lines` of the document with how they are drawn and the pieces they are for: those noted on them, or the
/// piece that they are drawn on already.
pub fn constructions(doc: &Document, lines: &[(NodeId, Line)]) -> Vec<Construction> {
    let noted = |id: NodeId| doc.node(id).and_then(|n| bridge::data(n, bridge::OF)).map(|names| names.split('\n').map(str::to_owned).collect());
    // Two pieces may have the same name, so its number tells which one it is.
    let on = |id: NodeId| bridge::holder_of(doc, id).map(|outline| vec![format!("#{}", outline.0)]);
    let of = |id: NodeId| noted(id).or_else(|| on(id)).unwrap_or_default();
    lines.iter().map(|(id, l)| Construction { line: l.clone(), dashed: !bounds(doc, *id), from: profiled(doc, *id), of: of(*id) }).collect()
}

/// The pieces that the draft on artboard `board` was given, as long as all of them still fit its lines.
fn known(doc: &Document, board: Option<usize>, lines: &[Construction]) -> Vec<DraftPiece> {
    let board = board.and_then(|i| doc.artboards.get(i)).map(|a| a.rect);
    let mut groups = vec![];
    doc.walk(|n| {
        let there = board.is_none_or(|b| n.geometric_bounds().is_some_and(|r| b.contains(r.center())));
        if matches!(n.kind, NodeKind::Group { .. }) && there && bridge::data(n, bridge::WHOLE).is_some() {
            groups.push(n.id);
        }
    });
    let plain: Vec<Line> = lines.iter().map(|l| l.line.clone()).collect();
    let all: Option<Vec<DraftPiece>> = groups.into_iter().map(|id| known_piece(doc, id, &plain)).collect();
    all.unwrap_or_default()
}

fn known_piece(doc: &Document, group: NodeId, lines: &[Line]) -> Option<DraftPiece> {
    let n = doc.node(group)?;
    let was: usize = bridge::data(n, bridge::WHOLE)?.parse().ok()?;
    let found = bridge::piece_of(doc, n.children()?.first()?.id)?;
    (off(&found.piece.outline, lines) <= was).then(|| DraftPiece { known_as: n.name.clone(), ..drawn_piece(doc, found, n.name.clone()) })
}

fn drawn_piece(doc: &Document, found: bridge::Found, name: Option<String>) -> DraftPiece {
    let on = |id: NodeId| doc.node(id).filter(|n| bridge::is_notch(n))?.path_data()?.subpaths.first()?.anchors.first().map(|a| to_cm(a.p));
    let notches = found.others.iter().filter_map(|(id, _)| on(*id)).collect();
    let drawn = |id: NodeId| Drawn { dashed: is_dashed(doc, id), from: profiled(doc, id) };
    let inner = found.piece.inner.into_iter().zip(found.lines.iter().map(|(id, _)| drawn(*id))).collect();
    DraftPiece { name, known_as: None, outline: found.piece.outline, edge: profiled(doc, found.outline), inner, notches, finished: false }
}

/// [`draft_at`] with the finished pieces of the artboard, too: what can be copied from it.
pub fn copyable_at(doc: &Document, isolation: Option<NodeId>, at: Point) -> Draft {
    let mut draft = draft_at(doc, isolation, at);
    let here = |id: &NodeId| doc.node(*id).and_then(|n| n.geometric_bounds()).is_some_and(|b| board_at(doc, b.center()) == draft.board);
    let finished = bridge::outlines(doc, isolation).into_iter().filter(here).filter_map(|id| bridge::piece_of(doc, id));
    let finished: Vec<DraftPiece> = finished
        .map(|f| {
            let name = bridge::name_of(doc, f.outline).map(str::to_owned);
            DraftPiece { finished: true, ..drawn_piece(doc, f, name) }
        })
        .collect();
    draft.pieces.extend(finished);
    draft
}

/// Is path `id` a construction line? Its line profile tells; without one, it is when it is drawn dashed.
pub fn is_dashed(doc: &Document, id: NodeId) -> bool {
    doc.node(id).is_some_and(|n| role_of(n) == Role::Construction)
}

/// May path `id` bound a piece of a draft? Construction lines and lines drawn to cut along do not.
pub fn bounds(doc: &Document, id: NodeId) -> bool {
    doc.node(id).is_some_and(|n| role_of(n) == Role::Main)
}

/// `id` when that path has a line profile.
fn profiled(doc: &Document, id: NodeId) -> Option<NodeId> {
    doc.node(id).and_then(profile_of).map(|_| id)
}
