//! The two seams a division made: found again on the parts whenever these change, measured, and with
//! the corners that can be made round.

use std::cell::RefCell;

use craft_geom::kurbo::{Affine, BezPath, CubicBez, ParamCurve, ParamCurveArclen};
use craft_geom::{Point, Vec2};
use schnitt_kern::Line;
use schnitt_kern::measure::{Seam, place_on, seams};
use schnitt_kern::seam::turn;
use schnitt_kern::shape::Place;
use schnitt_kern::split::Half;
use serde_json::{Value, json};
use vectorcraft_doc::NodeId;

use super::super::bridge::{self, PT_PER_CM, to_cm, to_pt};
use super::{POINT_REACH, area_of, length_of};
use crate::{Overlay, ToolContext};

const FIRST: [u8; 3] = [0, 120, 215];
const SECOND: [u8; 3] = [230, 90, 20];
/// A corner turns at least so much and at most so much (radians): where the seam meets the hem it stays.
const LEAST: f64 = 0.015;
const MOST: f64 = 1.3;
/// The ends of a seam are looked for this far around where they were (cm).
const AROUND: f64 = 2.0;
/// This much of a seam beyond the new one counts as more than the new one (cm).
const BEYOND: f64 = 0.5;

/// The new seam on one of the parts.
#[derive(Clone, Debug)]
struct Side {
    outline: NodeId,
    /// Where it starts and ends, in the order of the outline (cm).
    ends: [Point; 2],
    length: f64,
    /// How long it was before a corner became round.
    was: Option<f64>,
    corners: Vec<Point>,
    /// How far the part went when it went on in another step (cm): it is there again when that is undone.
    went: Vec2,
    path: BezPath,
    /// The seams of the outline it runs over, the first one and how many, and whether these reach
    /// beyond its start and its end.
    row: (usize, usize),
    over: [bool; 2],
    all: Vec<Seam>,
    line: Line,
}

#[derive(Default)]
struct State {
    /// The document the parts are in, and as what they were looked at last.
    revision: (u64, u64),
    sides: Vec<Side>,
    /// Both parts are there.
    there: bool,
}

#[derive(Default)]
pub(super) struct Sewn {
    state: RefCell<State>,
    /// What a division under way will make: the piece it divides, and both halves where they lie before.
    expected: Option<(NodeId, [Half; 2])>,
    hover: Option<Point>,
}

/// The parts of `line` from place `a` on to place `b`, and the points on the way, those at the ends too.
fn between(line: &Line, a: &Place, b: &Place) -> (Vec<CubicBez>, Vec<usize>) {
    let n = line.segments().max(1);
    let part = |seg: usize, from: f64, to: f64| {
        let c = line.segment(seg)?;
        let straight = c.p1 == c.p0 && c.p2 == c.p3;
        let cut = |t: f64| c.p0.lerp(c.p3, t);
        Some(if straight { CubicBez::new(cut(from), cut(from), cut(to), cut(to)) } else { c.subsegment(from..to) })
    };
    let ahead = a.seg == b.seg && a.t <= b.t;
    let steps = if ahead { 0 } else { (b.seg + n - a.seg - 1) % n + 1 };
    let curves = (0..=steps).filter_map(|k| {
        let (from, to) = (if k == 0 { a.t } else { 0.0 }, if k == steps { b.t } else { 1.0 });
        part((a.seg + k) % n, from, to)
    });
    let at = |i: usize, p: Point| line.nodes.get(i % n).is_some_and(|q| q.p.distance(p) < 1e-3);
    let mut points: Vec<usize> = [a.seg, (a.seg + 1) % n].into_iter().filter(|i| at(*i, a.p)).collect();
    points.extend((1..=steps).map(|k| (a.seg + k) % n));
    points.extend([b.seg, (b.seg + 1) % n].into_iter().filter(|i| at(*i, b.p)));
    points.dedup();
    (curves.filter(|c| c.p0.distance(c.p3) > 1e-9).collect(), points)
}

fn look(cx: &ToolContext, outline: NodeId, ends: [Point; 2], was: Option<f64>) -> Option<Side> {
    let found = bridge::piece_of(cx.doc, outline).filter(|f| f.outline == outline)?;
    let line = found.piece.outline;
    // An end that is a corner still is one, else it lies where the outline comes nearest.
    let place = |p: Point| line.nearest(p).filter(|n| n.distance < AROUND);
    let (a, b) = (place(ends[0])?, place(ends[1])?);
    let (curves, points) = between(&line, &a, &b);
    let length = curves.iter().map(|c| c.arclen(1e-7)).sum();
    let round = |i: &usize| (LEAST..MOST).contains(&turn(&line, *i));
    let corners = points.iter().filter(|i| round(i)).filter_map(|i| line.nodes.get(*i)).map(|n| n.p).collect();
    let mut path = BezPath::new();
    for (i, c) in curves.iter().enumerate() {
        if i == 0 {
            path.move_to(c.p0);
        }
        path.curve_to(c.p1, c.p2, c.p3);
    }
    let all = seams(&line);
    let own = Line { nodes: curves.iter().flat_map(|c| [c.p0, c.p3]).map(schnitt_kern::Node::corner).collect(), closed: false };
    let (row, over) = rows(&line, &all, &curves, &own)?;
    Some(Side { outline, ends, length, was, corners, went: Vec2::ZERO, path: Affine::scale(PT_PER_CM) * path, row, over, all, line })
}

/// The seams that `curves` run over, and whether they reach beyond the start and the end of these.
fn rows(line: &Line, all: &[Seam], curves: &[CubicBez], ends: &Line) -> Option<((usize, usize), [bool; 2])> {
    let n = all.len();
    let on = |p: Point| {
        let near = |c: &CubicBez| {
            use craft_geom::kurbo::ParamCurveNearest;
            c.nearest(p, 1e-6).distance_sq < 1e-6
        };
        curves.iter().any(near)
    };
    // A tenth of a seam decides nothing, a third does.
    let runs = |s: &Seam| (1..10).filter(|k| on(place_on(line, s, 0.1 * f64::from(*k) * s.length))).count() > 2;
    let taken: Vec<bool> = all.iter().map(runs).collect();
    let is = |i: usize| taken.get(i % n.max(1)).copied().unwrap_or(false);
    let first = (0..n).find(|i| is(*i) && !is(i + n - 1))?;
    let count = (0..n).take_while(|k| is(first + k)).count();
    let far = |i: usize, start: bool| {
        let end = if start { ends.nodes.first() } else { ends.nodes.last() }.map(|n| n.p);
        all.get(i % n).zip(end).is_some_and(|(s, p)| (if start { s.start } else { s.end }).distance(p) > BEYOND)
    };
    Some(((first, count), [far(first, true), far(first + count - 1, false)]))
}

impl Side {
    /// Where the seams are clicked to take them one after the other: from the end that stays to the one
    /// that moves, which is the one at the edge of the piece and not at the tip of a dart.
    fn clicks(&self, other: &Self) -> Vec<[f64; 2]> {
        let n = self.all.len().max(1);
        let (mut first, mut count) = self.row;
        // Where the other part's seam goes on over its leg of a dart, this one does, too.
        if other.over[1] && !self.over[0] && count + 2 < n {
            (first, count) = ((first + n - 1) % n, count + 1);
        }
        if other.over[0] && !self.over[1] && count + 2 < n {
            count += 1;
        }
        let sharp =
            |i: usize| self.all.get(i % n).and_then(|s| self.line.nodes.iter().position(|k| k.p == s.start)).map_or(0.0, |i| turn(&self.line, i));
        let start_moves = sharp(first) > sharp(first + count) + 0.1;
        let at = |k: usize| {
            let s = self.all.get((first + k) % n)?;
            let share = if count > 1 {
                0.5
            } else if start_moves {
                0.25
            } else {
                0.75
            };
            Some(to_pt(place_on(&self.line, s, share * s.length))).map(|p| [p.x, p.y])
        };
        let mut all: Vec<[f64; 2]> = (0..count).filter_map(at).collect();
        if start_moves {
            all.reverse();
        }
        all
    }
}

impl Sewn {
    /// The piece `outline` is about to be divided into `halves`.
    pub fn expect(&mut self, outline: NodeId, mut halves: [Half; 2]) {
        // The larger one stays.
        if area_of(&halves[0]) < area_of(&halves[1]) {
            halves.reverse();
        }
        self.expected = Some((outline, halves));
    }

    /// The division made part `new`.
    pub fn made(&mut self, cx: &ToolContext, new: NodeId) {
        use craft_geom::kurbo::Shape;
        let Some((outline, halves)) = self.expected.take() else { return };
        let corner = |l: &Line| l.to_path().bounding_box().origin();
        let sides = [outline, new].into_iter().zip(&halves).filter_map(|(id, half)| {
            let line = &half.piece.outline;
            let there = bridge::piece_of(cx.doc, id)?.piece.outline;
            let by = corner(&there) - corner(line);
            let n = line.nodes.len().max(1);
            let at = |i: usize| line.nodes.get(i % n).map(|k| k.p + by);
            look(cx, id, [at(half.seam.from)?, at(half.seam.to)?], None).map(|s| Side { length: length_of(half), ..s })
        });
        let sides: Vec<Side> = sides.collect();
        let there = sides.len() == 2;
        *self.state.get_mut() = State { revision: cx.revision, sides, there };
        self.hover = None;
    }

    fn refresh(&self, cx: &ToolContext) {
        let mut state = self.state.borrow_mut();
        if state.sides.is_empty() || state.revision == cx.revision {
            return;
        }
        let same = state.revision.0 == cx.revision.0;
        let again = |s: &Side| {
            let at = |by: Vec2| look(cx, s.outline, s.ends.map(|p| p + by), s.was);
            at(Vec2::ZERO).map(|now| Side { went: s.went, ..now }).or_else(|| at(-s.went).map(|now| Side { went: -s.went, ..now }))
        };
        let now: Vec<Side> = state.sides.iter().filter(|_| same).filter_map(again).collect();
        state.there = now.len() == 2;
        if state.there {
            state.sides = now;
        }
        if same {
            state.revision = cx.revision;
        }
    }

    pub fn is_some(&self) -> bool {
        self.state.borrow().there
    }

    /// The seams are about to change: what they measure now is shown beside what they measure then.
    pub fn remember(&mut self, cx: &ToolContext) {
        self.refresh(cx);
        for s in &mut self.state.get_mut().sides {
            s.was = s.was.or(Some(s.length));
        }
    }

    /// The parts with these outlines went on in another step, `by` (cm) away.
    pub fn parts_moved(&mut self, outlines: &[NodeId], by: Vec2) {
        for s in self.state.get_mut().sides.iter_mut().filter(|s| outlines.contains(&s.outline)) {
            s.ends = s.ends.map(|p| p + by);
            s.went = by;
        }
    }

    /// The history moved.
    pub fn moved(&mut self) {
        let state = self.state.get_mut();
        state.sides.iter_mut().for_each(|s| s.was = None);
        // It is looked at again.
        state.revision.1 = u64::MAX;
        self.expected = None;
    }

    pub fn corner_at(&self, cx: &ToolContext, p: Point) -> Option<(NodeId, Point)> {
        self.refresh(cx);
        let state = self.state.borrow();
        let at = to_cm(p);
        let all = state.sides.iter().filter(|_| state.there).flat_map(|s| s.corners.iter().map(|c| (s.outline, *c)));
        let near = all.filter(|(_, c)| c.distance(at) * PT_PER_CM <= cx.tol(POINT_REACH));
        near.min_by(|a, b| a.1.distance(at).total_cmp(&b.1.distance(at)))
    }

    pub fn hover(&mut self, cx: &ToolContext, p: Point) {
        self.hover = self.corner_at(cx, p).map(|(_, c)| c);
    }

    pub fn on_corner(&self) -> bool {
        self.hover.is_some()
    }

    /// The part number `i` with the corners of its new seam.
    pub fn corners(&self, cx: &ToolContext, i: usize) -> Option<(NodeId, Vec<Point>)> {
        self.refresh(cx);
        let state = self.state.borrow();
        state.sides.get(i).filter(|_| state.there).map(|s| (s.outline, s.corners.clone()))
    }

    pub fn overlays(&self, cx: &ToolContext) -> Vec<Overlay> {
        self.refresh(cx);
        let state = self.state.borrow();
        let mut out = vec![];
        for (s, (color, share)) in state.sides.iter().filter(|_| state.there).zip([(FIRST, 0.35), (SECOND, 0.65)]) {
            out.push(Overlay::Path { path: s.path.clone(), color, width: 2.5, dashed: false });
            for c in &s.corners {
                let on = self.hover == Some(*c);
                out.push(Overlay::Anchor { p: to_pt(*c), color, filled: on, size: if on { 10.0 } else { 7.0 } });
            }
            // The label stands beside the seam's longest stretch.
            let longest = s.path.segments().max_by(|a, b| a.arclen(1e-2).total_cmp(&b.arclen(1e-2)));
            if let Some(p) = longest.map(|c| c.eval(share)) {
                out.push(Overlay::Measure { p, text: format!("{:.2} cm", s.length) });
            }
        }
        out
    }

    pub fn describe(&self) -> Value {
        let state = self.state.borrow();
        let [a, b] = state.sides.as_slice() else { return json!([]) };
        if !state.there {
            return json!([]);
        }
        let one = |s: &Side, other: &Side| json!({ "id": s.outline.0, "length": s.length, "was": s.was, "corners": s.corners.len(), "clicks": s.clicks(other) });
        json!([one(a, b), one(b, a)])
    }
}
