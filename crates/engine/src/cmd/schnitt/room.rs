//! Room on the page: new and grown parts lie on no other part, and the artboard grows with them.

use craft_geom::kurbo::{ParamCurve, Shape};
use craft_geom::{Affine, Point, Rect, Vec2};
use schnitt_kern::Line;
use schnitt_kern::allowance::allowance;
use schnitt_kern::allowance::keep::{self, Given};
use schnitt_kern::meet::inside;
use serde_json::{Value, json};
use vectorcraft_doc::{Document, NodeId, Scaling};
use vectorcraft_tools::schnitt::bridge::{self, PT_PER_CM, to_pt};

use crate::Result;

/// The space that stays between two parts at least, allowances included (cm).
pub(super) const CLEAR: f64 = 0.5;
/// How far a part stays off the edge of an artboard that grows for it (cm).
const MARGIN: f64 = 2.0;
/// How far a place is looked for (cm), and in which steps.
const FARTHEST: usize = 400;
const STEP: f64 = 1.0;

/// What a part takes up: its edge as straight pieces, and the box around it (cm).
#[derive(Clone, Debug)]
struct Taken {
    line: Vec<Point>,
    bounds: Rect,
}

/// The outermost line of a part: its cutting line, or without allowances its outline.
pub(super) fn skin(outline: &Line, given: Option<&[Given]>) -> Line {
    let cut = given.and_then(|g| allowance(outline, &keep::plan(g)).ok()).map(|a| a.cut_line);
    cut.unwrap_or_else(|| outline.clone())
}

impl Taken {
    fn of(line: &Line) -> Self {
        let straight = |s: &craft_geom::kurbo::CubicBez| s.p1 == s.p0 && s.p2 == s.p3;
        let steps = |s: &craft_geom::kurbo::CubicBez| if straight(s) { 1 } else { 16 };
        let line: Vec<Point> = line.iter_segments().flat_map(|s| (0..steps(&s)).map(move |k| s.eval(f64::from(k) / f64::from(steps(&s))))).collect();
        let bounds = line.iter().fold(None, |b: Option<Rect>, p| Some(b.map_or(Rect::from_points(*p, *p), |b| b.union_pt(*p)))).unwrap_or_default();
        Self { line, bounds }
    }

    fn edges(&self, by: Vec2) -> impl Iterator<Item = (Point, Point)> + '_ {
        let n = self.line.len().max(1);
        self.line.iter().enumerate().filter_map(move |(i, a)| Some((*a + by, *self.line.get((i + 1) % n)? + by)))
    }

    /// Does this, moved by `by`, come nearer to `other` than `clear`, or lie on it?
    fn meets(&self, by: Vec2, other: &Self, clear: f64) -> bool {
        let own = self.bounds + by;
        let near = |r: Rect, q: Rect| r.x0 < q.x1 + clear && q.x0 < r.x1 + clear && r.y0 < q.y1 + clear && q.y0 < r.y1 + clear;
        if !near(own, other.bounds) {
            return false;
        }
        let here: Vec<(Point, Point)> = other.edges(Vec2::ZERO).filter(|(a, b)| near(Rect::from_points(*a, *b), own)).collect();
        let touching = self.edges(by).any(|(a, b)| {
            let edge = Rect::from_points(a, b);
            here.iter().any(|(c, d)| near(Rect::from_points(*c, *d), edge) && apart((a, b), (*c, *d)) < clear.max(1e-9))
        });
        let path = |line: &[Point]| Line::polygon(line.iter().copied()).to_path();
        touching
            || self.line.first().is_some_and(|p| inside(&path(&other.line), *p + by))
            || other.line.first().is_some_and(|p| inside(&path(&self.line), *p - by))
    }
}

/// How far two straight edges are apart; nothing where they cross.
fn apart((a, b): (Point, Point), (c, d): (Point, Point)) -> f64 {
    let side = |p: Point, q: Point, r: Point| (q - p).cross(r - p);
    if side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0 {
        return 0.0;
    }
    let to = |p: Point, a: Point, b: Point| {
        let v = b - a;
        let t = if v.hypot2() > 0.0 { ((p - a).dot(v) / v.hypot2()).clamp(0.0, 1.0) } else { 0.0 };
        p.distance(a.lerp(b, t))
    };
    to(a, c, d).min(to(b, c, d)).min(to(c, a, b)).min(to(d, a, b))
}

/// The parts on the page, and its artboards.
pub(super) struct Room {
    others: Vec<Taken>,
    boards: Vec<Rect>,
    /// The artboard new parts go onto, and whether it can grow.
    own: Option<(usize, bool)>,
}

impl Room {
    /// The room for new parts beside that part: a front may be drawn over its back, and what is new lies on neither.
    pub(super) fn beside(d: &Document, own: NodeId, skin: &Line) -> Self {
        Self::around(d, own, skin, true)
    }

    /// The room for the part with outline `own` itself, whose outermost line is `skin`. Parts that lie on it
    /// already, as a draft lies under it, are not in the way.
    pub(super) fn of(d: &Document, own: NodeId, skin: &Line) -> Self {
        Self::around(d, own, skin, false)
    }

    fn around(d: &Document, own: NodeId, skin: &Line, all: bool) -> Self {
        let here = Taken::of(skin);
        let mut ids = vec![];
        d.walk(|n| {
            let closed = n.path_data().is_some_and(|p| matches!(p.subpaths.as_slice(), [only] if only.closed));
            if closed && n.id != own {
                ids.push(n.id);
            }
        });
        let others = ids.into_iter().filter(|id| bridge::outline_of(d, *id) == Some(*id)).filter_map(|id| taken(d, id));
        let others = others.filter(|t| all || !here.meets(Vec2::ZERO, t, 0.0)).collect();
        let boards: Vec<Rect> = d.artboards.iter().map(|a| in_cm(a.rect)).collect();
        let on = |r: &Rect| r.intersect(here.bounds).area();
        let largest = boards.iter().enumerate().filter(|(_, r)| on(r) > 0.0).max_by(|a, b| on(a.1).total_cmp(&on(b.1))).map(|(i, _)| i);
        let own = largest.and_then(|i| d.artboards.get(i).map(|a| (i, !a.locked)));
        Self { others, boards, own }
    }

    /// The room on the artboard drawn on last, for parts that belong to no other one.
    pub(super) fn on_page(d: &Document, board: usize) -> Self {
        let mut ids = vec![];
        d.walk(|n| {
            if n.path_data().is_some_and(|p| matches!(p.subpaths.as_slice(), [only] if only.closed)) {
                ids.push(n.id);
            }
        });
        let others = ids.into_iter().filter(|id| bridge::outline_of(d, *id) == Some(*id)).filter_map(|id| taken(d, id)).collect();
        let own = d.artboards.get(board).map(|a| (board, !a.locked));
        Self { others, boards: d.artboards.iter().map(|a| in_cm(a.rect)).collect(), own }
    }

    /// Where a part may go from the artboard's upper left corner on: to the right, and down.
    pub(super) fn corner(&self, skin: &Line, gap: f64) -> Vec<(Vec2, Vec2)> {
        let board = self.own.and_then(|(i, _)| self.boards.get(i)).copied().unwrap_or_default();
        let own = skin.to_path().bounding_box();
        let start = board.origin() + Vec2::new(gap, gap) - own.origin();
        [(1.0, 0.0), (0.0, 1.0)].map(|(x, y)| (start, Vec2::new(x, y))).to_vec()
    }

    /// Another part that new ones stay clear of.
    pub(super) fn add(&mut self, skin: &Line) {
        self.others.push(Taken::of(skin));
    }

    /// Is there an artboard for `r`: the one it belongs to, as it is or grown over no other one?
    fn has_ground(&self, r: Rect) -> bool {
        let Some((i, grows)) = self.own else { return true };
        let Some(board) = self.boards.get(i) else { return true };
        if board.contains_rect(r) {
            return true;
        }
        let grown = grown(*board, r);
        let free = |(k, other): (usize, &Rect)| k == i || grown.intersect(*other).area() <= 0.0 || board.intersect(*other).area() > 0.0;
        grows && self.boards.iter().enumerate().all(free)
    }

    /// How far to move `skin`: each of `ways` begins at a place and goes on in a direction; the first
    /// free place counts, the nearest one of all ways.
    pub(super) fn place(&self, skin: &Line, ways: &[(Vec2, Vec2)]) -> Vec2 {
        self.free(skin, ways).or_else(|| ways.first().map(|w| w.0)).unwrap_or_default()
    }

    /// Is there a free place for `skin` on one of `ways`?
    pub(super) fn fits(&self, skin: &Line, ways: &[(Vec2, Vec2)]) -> bool {
        self.free(skin, ways).is_some()
    }

    /// As [`Self::place`], or nothing when no place is free.
    fn free(&self, skin: &Line, ways: &[(Vec2, Vec2)]) -> Option<Vec2> {
        let own = Taken::of(skin);
        let free = |by: &Vec2| self.has_ground(own.bounds + *by) && !self.others.iter().any(|o| own.meets(*by, o, CLEAR));
        let steps = (0..FARTHEST).flat_map(|k| ways.iter().map(move |(start, on)| *start + *on * (STEP * k as f64)));
        steps.into_iter().find(free)
    }

    /// The next part after a row of new ones in the box `row`: to the right of it as long as the artboard
    /// is wide enough as it is, else below it, at the left edge of the artboard, as it does with `anew`. Says whether it goes on in the row.
    pub(super) fn after(&self, skin: &Line, row: Rect, gap: f64, anew: bool) -> Option<(Vec2, bool)> {
        let board = *self.boards.get(self.own?.0)?;
        let own = skin.to_path().bounding_box();
        let to = |x: f64, y: f64| Vec2::new(x - own.x0, y - own.y0);
        let right = || self.free(skin, &[(to(row.x1 + gap, row.y0), Vec2::new(1.0, 0.0))]);
        if let Some(by) = (!anew).then(right).flatten().filter(|by| own.x1 + by.x <= board.x1 - CLEAR) {
            return Some((by, true));
        }
        let left = (board.x0 + gap).min(row.x0);
        self.free(skin, &[(to(left, row.y1 + gap), Vec2::new(0.0, 1.0))]).map(|by| (by, false))
    }

    /// How far `skin` has to move sideways to lie over its artboard, where it stands out of it.
    fn back_on(&self, skin: &Line) -> Option<Vec2> {
        let board = self.boards.get(self.own?.0)?;
        let r = skin.to_path().bounding_box();
        let (left, right) = (board.x0 + CLEAR - r.x0, board.x1 - CLEAR - r.x1);
        let by = if left > 0.0 { left } else { right.min(0.0) };
        (by != 0.0).then_some(Vec2::new(by, 0.0))
    }

    /// Where a part may go beside the box `around`, `gap` away: right of it, below, left and above.
    pub(super) fn sides(skin: &Line, around: Rect, gap: f64) -> [(Vec2, Vec2); 4] {
        let own = skin.to_path().bounding_box();
        let to = |x: f64, y: f64| Vec2::new(x - own.x0, y - own.y0);
        [
            (to(around.x1 + gap, around.y0), Vec2::new(1.0, 0.0)),
            (to(around.x0, around.y1 + gap), Vec2::new(0.0, 1.0)),
            (to(around.x0 - gap - own.width(), around.y0), Vec2::new(-1.0, 0.0)),
            (to(around.x0, around.y0 - gap - own.height()), Vec2::new(0.0, -1.0)),
        ]
    }

    /// Let the artboard grow until `skin` lies on it.
    pub(super) fn grow(&self, d: &mut Document, skin: &Line) {
        let r = skin.to_path().bounding_box();
        let Some((i, true)) = self.own.filter(|_| self.has_ground(r)) else { return };
        if let Some(board) = d.artboards.get_mut(i).filter(|a| !in_cm(a.rect).contains_rect(r)) {
            let r = grown(in_cm(board.rect), r);
            board.rect = board.rect.union(Rect::from_points(to_pt(r.origin()), to_pt(Point::new(r.x1, r.y1))));
        }
    }
}

/// `board` with room for `r`: only the sides `r` stands out of move, and those keep their margin.
fn grown(board: Rect, r: Rect) -> Rect {
    let low = |edge: f64, to: f64| if to < edge { to - MARGIN } else { edge };
    let high = |edge: f64, to: f64| if to > edge { to + MARGIN } else { edge };
    Rect::new(low(board.x0, r.x0), low(board.y0, r.y0), high(board.x1, r.x1), high(board.y1, r.y1))
}

fn in_cm(r: Rect) -> Rect {
    r.scale_from_origin(1.0 / PT_PER_CM)
}

fn taken(d: &Document, id: NodeId) -> Option<Taken> {
    let line = |id: NodeId| bridge::first_line(d.node(id)?);
    let cutting = bridge::piece_of(d, id)?.cutting.and_then(line);
    cutting.or_else(|| line(id)).map(|l| Taken::of(&l))
}

/// The part with outline `id` has grown from `before`: move it off the parts it lies on now, and let the
/// artboard grow with it. Says whether it moved. With `stays` it goes on in a step of its own, where nothing is in its way.
pub(super) fn settle(d: &mut Document, id: NodeId, before: &Line, stays: bool) -> Result<bool> {
    if stays {
        return Ok(false);
    }
    let line = |d: &Document, id: NodeId| bridge::first_line(d.node(id)?);
    let Some(found) = bridge::piece_of(d, id) else { return Ok(false) };
    let Some(now) = found.cutting.and_then(|c| line(d, c)).or_else(|| line(d, id)) else { return Ok(false) };
    let room = Room::of(d, id, before);
    let round = |start: Vec2| [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)].map(|(x, y)| (start, Vec2::new(x, y)));
    let mut ways = round(Vec2::ZERO).to_vec();
    // Between two artboards there is no room to the sides: the part goes back over its own one first.
    ways.extend(room.back_on(&now).into_iter().flat_map(round));
    let by = room.place(&now, &ways);
    if by != Vec2::ZERO {
        let pt = Affine::translate(by * PT_PER_CM);
        let mut all: Vec<NodeId> = match bridge::group_of(d, id) {
            Some(group) => vec![group],
            None => {
                let parts = found.lines.iter().map(|(id, _)| *id).chain(found.others.iter().map(|(id, _)| *id));
                parts.chain(found.cutting).chain([id]).collect()
            }
        };
        all.sort_unstable();
        all.dedup();
        for id in all {
            if let Some(n) = d.node_mut(id) {
                n.transform(pt, Scaling::default());
            }
        }
    }
    room.grow(d, &now.turned(Affine::translate(by)));
    Ok(by != Vec2::ZERO)
}

/// Tell in `out` the box around the parts with the outlines `ids`, for the view to go there: they are new,
/// or had to move out of the place where the user looks.
pub(super) fn show(d: &Document, ids: impl IntoIterator<Item = NodeId>, out: &mut Value) {
    let around = |id: NodeId| d.node(bridge::piece_of(d, id)?.cutting.unwrap_or(id))?.geometric_bounds();
    if let Some(b) = ids.into_iter().filter_map(around).reduce(|a, b| a.union(b)) {
        out["bounds"] = json!([b.x0, b.y0, b.x1, b.y1]);
    }
}
