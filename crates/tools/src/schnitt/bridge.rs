//! Pattern pieces in the document. A piece is a closed path, or a group that holds one with the
//! lines drawn inside it. This is the only place where points become centimetres and back.

use craft_geom::{Anchor, AnchorKind, PathData, Point, SubPath};
use schnitt_kern::allowance::Corner;
use schnitt_kern::allowance::keep::{self, Given};
use schnitt_kern::measure::{bends, is_corner};
use schnitt_kern::{Line, Node as Knot, Piece};
use vectorcraft_doc::{Document, Node, NodeId, NodeKind};

use super::profile::never_bounds;

/// Points to a centimetre.
pub const PT_PER_CM: f64 = 72.0 / 2.54;

/// The object data (SVG's `data-…`) in which an outline has what its seams are given.
pub const GIVEN: &str = "schnitt-naht";
/// The object data that marks an outline whose closed darts are folded to the other side than usual.
pub const FOLDED: &str = "schnitt-abnaeher-andere-seite";
/// The object data that marks a path as the cutting line of the piece it is grouped with.
pub const CUTTING: &str = "schnitt-schnittlinie";

/// The object data that marks an outline whose two halves lay on each other when it was unfolded.
pub const DOUBLED: &str = "schnitt-ueberlappt";

/// The object data that marks a closed path as drawn on a piece: it is never a piece itself.
pub const INNER: &str = "schnitt-innen";

/// The object data that marks a path as a notch or a grain line.
pub const MARK: &str = "schnitt-zeichen";
pub const NOTCH: &str = "knips";
pub const GRAIN: &str = "fadenlauf";
pub const LABEL: &str = "beschriftung";

/// The object data in which the text on a piece has what it was made of ([`super::label::Label`]).
pub const WRITTEN: &str = "schnitt-beschriftung";

/// The object data that marks what a layout put on its sheets: [`Laid`].
pub const LAID: &str = "schnitt-ausgelegt";

/// The object data that marks a hidden group in a draft as one of its pieces: the outline as the
/// pattern file has it, with its darts and notches. Its value is how many places of the outline
/// lay on no line of the draft at first ([`schnitt_kern::draft::off`]).
pub const WHOLE: &str = "schnitt-teil";

/// The object data in which a line of a draft has the names of the pieces it was drawn for, one a row.
pub const OF: &str = "schnitt-gehoert-zu";

/// The object data that marks a path whose anchors tell which of its points divide it: a corner anchor
/// does, a smooth one only shapes the curve. In a path without it only the corners of the line do.
pub const POINTS: &str = "schnitt-punkte";

/// The names that tell nothing about a piece: what the tools call one that got no other yet.
const NO_NAMES: [&str; 3] = ["Schnittteil", "Testschnitt", "Umriss"];

/// Where something on a sheet comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Laid {
    /// The ids of the sheet's artboard, and of the one the pieces were taken from when all of it was laid out.
    pub sheet: u32,
    pub from: Option<u32>,
    /// The outline that was copied; none for a check square.
    pub piece: Option<NodeId>,
}

impl Laid {
    pub fn of(n: &Node) -> Option<Self> {
        let mut parts = data(n, LAID)?.split_whitespace();
        let sheet = parts.next()?.parse().ok()?;
        let mut rest = parts.map(|v| v.parse::<u64>().ok());
        let from = rest.next().flatten().and_then(|v| u32::try_from(v).ok());
        Some(Self { sheet, from, piece: rest.next().flatten().map(NodeId) })
    }

    pub fn note(self, n: &mut Node) {
        let or = |v: Option<u64>| v.map_or_else(|| "-".to_owned(), |v| v.to_string());
        let text = format!("{} {} {}", self.sheet, or(self.from.map(u64::from)), or(self.piece.map(|p| p.0)));
        set_data(n, LAID, Some(text));
    }
}

pub fn data<'a>(n: &'a Node, key: &str) -> Option<&'a str> {
    n.extras().attrs.as_ref()?.data.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

/// Note `value` on `n`, or take the note away.
pub fn set_data(n: &mut Node, key: &str, value: Option<String>) {
    n.edit_attrs(|a| {
        a.data.retain(|(k, _)| k != key);
        a.data.extend(value.map(|v| (key.to_owned(), v)));
    });
}

/// Is `n` the cutting line of a piece?
pub fn is_cutting_line(n: &Node) -> bool {
    data(n, CUTTING).is_some()
}

pub fn is_mark(n: &Node) -> bool {
    data(n, MARK).is_some()
}

pub fn is_notch(n: &Node) -> bool {
    data(n, MARK) == Some(NOTCH)
}

pub fn is_label(n: &Node) -> bool {
    data(n, MARK) == Some(LABEL)
}

pub fn is_grain(n: &Node) -> bool {
    data(n, MARK) == Some(GRAIN)
}

/// Where the halves of the unfolded outline `n` still lie on each other, as rows of points around it
/// (pt). Empty once the outline is corrected, and for any other path.
pub fn doubled(n: &Node) -> Vec<Vec<Point>> {
    let outline = outline_path(n).filter(|_| data(n, DOUBLED).is_some());
    let rows = outline.map(|sp| schnitt_kern::overlap::overlaps(&line_in(n, sp))).unwrap_or_default();
    rows.into_iter().map(|row| row.into_iter().map(to_pt).collect()).collect()
}

/// A place on the piece that tells which part of it mark `n` belongs to: just inside the seam for a
/// notch, the middle of a grain line.
fn place_of_mark(outline: &SubPath, n: &Node) -> Option<Point> {
    if !is_notch(n) {
        return n.geometric_bounds().map(|b| b.center());
    }
    let anchors = &n.path_data()?.subpaths.first()?.anchors;
    let (on, end) = (anchors.first()?.p, anchors.last()?.p);
    let step = (end - on).normalize() * (0.02 * PT_PER_CM);
    [on - step, on + step].into_iter().find(|p| has(outline, *p))
}

/// What the seams of outline `n` were given: `width hem length` for each, in centimetres, and the
/// name of the shape chosen for the corner at its end, if one was.
pub fn given_of(n: &Node) -> Option<Vec<Given>> {
    let one = |text: &str| {
        let mut parts = text.split_whitespace();
        let mut number = || parts.next()?.parse::<f64>().ok().filter(|v| v.is_finite());
        let (width, hem, length) = (number()?, number()?, number()?);
        let mut given = Given::new(width.clamp(0.0, 100.0), hem != 0.0, length);
        given.corner = parts.next().and_then(Corner::named);
        Some(given)
    };
    data(n, GIVEN)?.split(';').map(one).collect()
}

pub fn given_text(given: &[Given]) -> String {
    let one = |g: &Given| {
        let corner = g.corner.map_or_else(String::new, |c| format!(" {}", c.name()));
        format!("{} {} {}{corner}", g.width, u8::from(g.hem), g.length)
    };
    given.iter().map(one).collect::<Vec<_>>().join(";")
}

pub fn to_cm(p: Point) -> Point {
    Point::new(p.x / PT_PER_CM, p.y / PT_PER_CM)
}

pub fn to_pt(p: Point) -> Point {
    Point::new(p.x * PT_PER_CM, p.y * PT_PER_CM)
}

/// A pattern piece found in the document.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    /// The path that is its outline.
    pub outline: NodeId,
    pub piece: Piece,
    /// The path and subpath each inner line of `piece` comes from.
    pub lines: Vec<(NodeId, usize)>,
    /// The other objects on the piece (marks, type, images, groups), each with a place on the piece
    /// that tells which part of it they belong to (cm).
    pub others: Vec<(NodeId, Point)>,
    /// What its seams are given, once it has seam allowances.
    pub given: Option<Vec<Given>>,
    /// Its darts are folded to the other side than usual.
    pub other_side: bool,
    /// The path that is its cutting line.
    pub cutting: Option<NodeId>,
}

/// Do the anchors of path `n` tell which of its points divide it ([`POINTS`])?
pub fn tells_points(n: &Node) -> bool {
    data(n, POINTS).is_some()
}

/// Note on `n` that its anchors tell which of its points divide it, as [`subpath_of`] writes them.
pub fn note_points(n: &mut Node) {
    set_data(n, POINTS, Some("1".into()));
}

/// Does anchor `a` of path `n` only shape a curve? Such a point is for the Curve tool: the others
/// neither show nor take it.
pub fn only_shapes(n: &Node, a: &Anchor) -> bool {
    a.kind == AnchorKind::Smooth && (a.h_in != a.p || a.h_out != a.p) && tells_points(n)
}

/// Subpath `sp` of path `n` in centimetres. Points that lie on each other, as other programs write them, are one.
pub fn line_in(n: &Node, sp: &SubPath) -> Line {
    line_as(sp, tells_points(n))
}

/// The first subpath of path `n` in centimetres.
pub fn first_line(n: &Node) -> Option<Line> {
    n.path_data()?.subpaths.first().map(|sp| line_in(n, sp))
}

/// `line` as it is read again once it is written.
pub fn as_read(line: &Line) -> Line {
    line_as(&subpath_of(line), true)
}

/// A subpath on its own in centimetres: nothing tells which of its points divide it.
pub fn line_of(sp: &SubPath) -> Line {
    line_as(sp, false)
}

fn line_as(sp: &SubPath, points: bool) -> Line {
    let nodes = sp.anchors.iter().map(|a| Knot {
        smooth: a.kind == AnchorKind::Smooth,
        divides: points && a.kind == AnchorKind::Corner,
        ..Knot::new(to_cm(a.p), to_cm(a.h_in), to_cm(a.h_out))
    });
    let mut line = Line { nodes: nodes.collect(), closed: sp.closed }.without_doubles();
    // A corner needs no note: once it is straightened, the line runs through it.
    let bent: Vec<bool> = (0..line.nodes.len()).map(|i| bends(&line, i)).collect();
    line.nodes.iter_mut().zip(bent).for_each(|(n, bent)| n.divides &= !bent);
    line
}

/// `line` on the page. Its anchors tell which points divide it: a path that gets it is noted so ([`note_points`]).
pub fn subpath_of(line: &Line) -> SubPath {
    let anchor = |(i, n): (usize, &Knot)| {
        let p = to_pt(n.p);
        let handle = |h: Point| if h == n.p { p } else { to_pt(h) };
        let mut a = Anchor::with_handles(p, handle(n.h_in), handle(n.h_out));
        a.kind = if is_corner(line, i) { AnchorKind::Corner } else { AnchorKind::Smooth };
        a
    };
    SubPath::new(line.nodes.iter().enumerate().map(anchor).collect(), line.closed)
}

/// The path of node `n` when it can be the outline of a piece: closed, in one part and not given a
/// line profile that bounds nothing.
fn outline_path(n: &Node) -> Option<&SubPath> {
    match &n.kind {
        NodeKind::Path { path, guide: false, clipping: false, .. } if !is_cutting_line(n) && data(n, INNER).is_none() && !never_bounds(n) => {
            match path.subpaths.as_slice() {
                [only] if only.closed && only.anchors.len() > 1 => Some(only),
                _ => None,
            }
        }
        _ => None,
    }
}

fn has(outline: &SubPath, p: Point) -> bool {
    schnitt_kern::meet::inside(&PathData::single(outline.clone()).to_bezpath(), p)
}

/// The group that holds `id` with its other members, unless the path stands on its own. The pieces
/// that a draft was given are no part of what is drawn in it.
fn members(doc: &Document, id: NodeId) -> Vec<&Node> {
    let group = doc.parent_of(id).and_then(|p| doc.node(p)).filter(|p| matches!(p.kind, NodeKind::Group { clip: false, .. }));
    group
        .and_then(|g| g.children())
        .map(|c| c.iter().map(|n| &**n).filter(|n| data(n, WHOLE).is_none() && !n.is_former_shape()).collect())
        .unwrap_or_default()
}

/// The group that is the piece with outline `id`: it holds no other piece, and no group with one beside this piece.
pub fn group_of(doc: &Document, id: NodeId) -> Option<NodeId> {
    let own = outline_path(doc.node(id)?);
    let beside = |n: &Node| {
        let mut any = false;
        n.walk(&mut |n: &Node| {
            let drawn = outline_path(n).filter(|_| !is_mark(n)).and_then(|_| n.path_data()?.control_bounds());
            any |= drawn.zip(own).is_some_and(|(b, own)| !has(own, b.center()));
        });
        any
    };
    if members(doc, id).into_iter().any(|n| matches!(n.kind, NodeKind::Group { .. }) && !is_mark(n) && beside(n)) {
        return None;
    }
    let pieces = members(doc, id).into_iter().filter(|n| outline_path(n).is_some() && outline_of(doc, n.id) == Some(n.id)).count();
    doc.parent_of(id).filter(|_| pieces == 1)
}

/// The name a piece was given: its group's, or its outline's when it shares its group.
pub fn name_of(doc: &Document, outline: NodeId) -> Option<&str> {
    let name = |id: NodeId| doc.node(id)?.name.as_deref().map(str::trim).filter(|n| !n.is_empty() && !NO_NAMES.contains(n));
    group_of(doc, outline).and_then(name).or_else(|| name(outline))
}

/// The text object that is the label of a piece.
pub fn label_of(doc: &Document, found: &Found) -> Option<NodeId> {
    found.others.iter().map(|(id, _)| *id).find(|id| doc.node(*id).is_some_and(is_label))
}

/// The outline of the piece that path `id` belongs to: the largest closed path of its group that
/// surrounds it, or the path itself. A cutting line belongs to the piece it is grouped with.
pub fn outline_of(doc: &Document, id: NodeId) -> Option<NodeId> {
    let own = doc.node(id)?;
    if is_cutting_line(own) {
        let paths = members(doc, id).into_iter().filter_map(|n| outline_path(n).map(|sp| (n.id, sp.area())));
        return paths.max_by(|a, b| a.1.total_cmp(&b.1)).map(|(id, _)| id);
    }
    let own_path = own.path_data()?.subpaths.first()?;
    // Most of the path tells: its end may lie on the edge of the piece or beyond it.
    let inside = |sp: &SubPath| {
        use craft_geom::kurbo::ParamCurve;
        let places = (0..own_path.segment_count()).flat_map(|i| [0.1, 0.5, 0.9].map(|t| own_path.segment(i).eval(t)));
        places.map(|p| if has(sp, p) { 1i64 } else { -1 }).sum::<i64>() > 0
    };
    let size = if own_path.closed { own_path.area() } else { 0.0 };
    let around = members(doc, id)
        .into_iter()
        .filter(|n| n.id != id)
        .filter_map(|n| outline_path(n).map(|sp| (n.id, sp)))
        .filter(|(_, sp)| sp.area() > size && inside(sp))
        .max_by(|a, b| a.1.area().total_cmp(&b.1.area()));
    around.map(|(id, _)| id).or_else(|| outline_path(own).map(|_| id))
}

/// The outline of the piece that path `id` is drawn on: [`outline_of`] it, and for a line that lies mostly
/// beside the piece the only one that its group holds.
pub fn holder_of(doc: &Document, id: NodeId) -> Option<NodeId> {
    outline_of(doc, id).or_else(|| {
        let mut outlines = members(doc, id).into_iter().map(|n| n.id).filter(|n| outline_of(doc, *n) == Some(*n));
        outlines.next().filter(|_| outlines.next().is_none())
    })
}

/// The piece whose outline is path `id` (or the piece that path lies in).
pub fn piece_of(doc: &Document, id: NodeId) -> Option<Found> {
    let outline = outline_of(doc, id)?;
    let own = doc.node(outline)?;
    let sp = outline_path(own)?;
    let piece = Piece { outline: line_in(own, sp), inner: vec![] };
    // A point drawn or taken away since makes other seams: what was given goes to those it is meant for.
    let given = given_of(own).map(|g| keep::carried(&g, &piece.outline));
    let mut found = Found { outline, piece, lines: vec![], others: vec![], given, other_side: data(own, FOLDED).is_some(), cutting: None };
    for n in members(doc, outline) {
        // Hidden and locked ones belong to it, too: they must not stay behind.
        if n.id == outline {
            continue;
        }
        match &n.kind {
            NodeKind::Path { .. } if is_cutting_line(n) => found.cutting = Some(n.id),
            NodeKind::Path { .. } if is_mark(n) => found.others.extend(place_of_mark(sp, n).map(|p| (n.id, to_cm(p)))),
            NodeKind::Path { path, guide: false, .. } => {
                // A path belongs to the piece when any of it lies on it.
                let on = |sp: &SubPath, other: &SubPath| {
                    use craft_geom::kurbo::ParamCurve;
                    (0..other.segment_count()).any(|i| [0.1, 0.5, 0.9].iter().any(|t| has(sp, other.segment(i).eval(*t))))
                };
                if !path.subpaths.iter().any(|other| on(sp, other)) {
                    continue;
                }
                for (i, other) in path.subpaths.iter().enumerate() {
                    found.piece.inner.push(line_in(n, other));
                    found.lines.push((n.id, i));
                }
            }
            NodeKind::Path { .. } => {}
            _ => {
                if let Some(c) = n.geometric_bounds().map(|b| b.center()).filter(|c| has(sp, *c)) {
                    found.others.push((n.id, to_cm(c)));
                }
            }
        }
    }
    Some(found)
}

/// Every path of the document that can be edited and is the outline of a piece.
pub fn outlines(doc: &Document, isolation: Option<NodeId>) -> Vec<NodeId> {
    let mut paths = vec![];
    doc.walk(|n| {
        if outline_path(n).is_some() {
            paths.push(n.id);
        }
    });
    let editable = doc.editable();
    let root = crate::ordinary_isolation(doc, isolation);
    paths.retain(|id| editable(*id) && crate::in_isolation(doc, root, *id) && outline_of(doc, *id) == Some(*id));
    paths
}
