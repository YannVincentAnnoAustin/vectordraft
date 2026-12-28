//! A scissor pleat: two pleats whose lines cross. The part before both lines and the part behind them lie
//! over each other above the crossing, and the part between them, below it, goes on hidden behind both.

use kurbo::{Affine, Point};

use super::fold::{Fold, Frame, chained, ring, upto};
use super::marks::arrow;
use super::raw::go;
use super::{Hand, Laid, Layer, Mark, PleatError};
use crate::cut::{check_inside, divide_at, place};
use crate::seam::Stretch;
use crate::shape::{Line, Node, Piece, SAME, backwards};
use crate::split::meet;
use crate::spread::{Opening, SpreadError, SpreadLine, open};

/// A piece with a scissor pleat.
#[derive(Clone, Debug, PartialEq)]
pub struct Crossed {
    pub outline: Line,
    /// The lines drawn inside, divided at the pleat's lines. Part 0 comes first along the outline at the
    /// start of the lines, part 1 is the one below the crossing, part 2 the other one.
    pub inner: Vec<SpreadLine>,
    /// How each of the three parts moved.
    pub moves: [Affine; 3],
    /// For each segment of the outline, the one of the old outline that it is or comes to lie on.
    pub from: Vec<usize>,
    /// Both halves of the pleat, the one of the first part first. Its second layer is the part below the
    /// crossing with all that goes on from it behind the others.
    pub pleats: [Laid; 2],
    /// Where the lines cross.
    pub crossing: Point,
    /// All the cloth between the two outer parts at the start of the lines (cm, along the lines' ends).
    pub width: f64,
}

/// Lay a scissor pleat into `piece` along two lines from edge to edge that cross. `depth` is the cloth in
/// either half at the start and at the end of its line (cm; 0 to 200); at the start it must be more than
/// the lines are apart there. All cloth together is twice that, less how far they are apart.
pub fn cross(piece: &Piece, lines: [(Point, Point); 2], depth: [f64; 2], reach: f64) -> Result<Crossed, PleatError> {
    if !depth.iter().all(|d| (0.0..=super::DEEPEST).contains(d)) {
        return Err(PleatError::Depth);
    }
    let mut outline = piece.outline.clone();
    if !outline.closed || outline.segments() < 2 {
        return Err(crate::cut::CutError::NoOutline.into());
    }
    let mut on = |p: Point| {
        let i = place(&mut outline, p, reach).ok_or(SpreadError::EndInside)?;
        Ok::<_, PleatError>(outline.nodes.get(i).map_or(p, |n| n.p))
    };
    let mut ends = [[Point::ZERO; 2]; 2];
    for (end, (s, e)) in ends.iter_mut().zip(lines) {
        *end = [on(s)?, on(e)?];
    }
    for [s, e] in ends {
        check_inside(&outline, s, e)?;
    }
    let n = outline.nodes.len();
    let at = |p: Point| outline.nodes.iter().position(|n| n.p.distance(p) < SAME).ok_or(PleatError::NotCrossing);
    let step = |a: usize, b: usize| (b + n - a) % n;
    // The line that starts first along the outline is number 0: from there on come the start of the
    // other one, then the end of this and the end of the other.
    let order = |[s, e]: [Point; 2], [t, f]: [Point; 2]| {
        let (s, e, t, f) = (at(s)?, at(e)?, at(t)?, at(f)?);
        let (t, e, f) = (step(s, t), step(s, e), step(s, f));
        Ok::<_, PleatError>((0 < t && t < e && e < f).then_some(s))
    };
    let (from, [one, two]) = match (order(ends[0], ends[1])?, order(ends[1], ends[0])?) {
        (Some(from), _) => (from, ends),
        (_, Some(from)) => (from, [ends[1], ends[0]]),
        _ => return Err(PleatError::NotCrossing),
    };
    outline.start_at(from);
    let at = |p: Point| outline.nodes.iter().position(|n| n.p.distance(p) < SAME).ok_or(PleatError::NotCrossing);
    let marks = [at(two[0])?, at(one[1])?, at(two[1])?];
    let crossing = Fold::through(one[0], one[1]).meets(two[0], two[1]);

    // The part below the crossing stays. The first part is bounded by line two, the last by line one.
    let away = |[s, e]: [Point; 2], other: Point| {
        let o = Opening { start: s, end: e, at_start: depth[0], at_end: depth[1] };
        let left = Hand::of(s, e, other) == Hand::Left;
        open(&o, if left { -1.0 } else { 1.0 })
    };
    let (first, last) = (away(two, one[0])?, away(one, two[0])?);
    let moves = [first, Affine::IDENTITY, last];
    let frames = [Frame { a: two.map(|p| first * p), b: two }, Frame { a: one, b: one.map(|p| last * p) }];
    let made = Made { outline: &outline, one, two, marks, frames, moves };
    let edge = made.edge(depth[1] > SAME)?;
    let pleats = [made.half(0, &edge, crossing), made.half(1, &edge, crossing)];
    let from = edge.homes.iter().map(|(s, home)| piece.outline.nearest(*home * kurbo::ParamCurve::eval(s, 0.5)).map_or(0, |a| a.seg)).collect();
    let width = (first * two[0]).distance(last * one[0]);
    Ok(Crossed { inner: made.inner(piece), outline: edge.outline, moves, from, pleats, crossing, width })
}

struct Made<'a> {
    /// The piece's outline from the start of line one on.
    outline: &'a Line,
    one: [Point; 2],
    two: [Point; 2],
    /// The points where line two starts, line one ends and line two ends.
    marks: [usize; 3],
    /// The first half of the pleat at line two, and the second at line one.
    frames: [Frame; 2],
    moves: [Affine; 3],
}

struct Edge {
    outline: Line,
    /// Its segments, each with the motion that brings it to where it lies when laid.
    homes: Vec<(kurbo::CubicBez, Affine)>,
    /// The runs of the pleat's edge at the start of the lines: under the first part, all the way behind,
    /// and under the last part; those at their ends, from the last part to the first.
    top: [Line; 3],
    foot: Option<[Line; 4]>,
}

impl Made<'_> {
    fn run(&self, from: usize, to: usize) -> Line {
        let nodes = &self.outline.nodes;
        let n = nodes.len().max(1);
        let count = Stretch { from, to }.segments(self.outline).count();
        let mut nodes: Vec<Node> = (0..=count).filter_map(|k| nodes.get((from + k) % n).copied()).collect();
        nodes.first_mut().into_iter().for_each(|n| *n = n.without_in());
        nodes.last_mut().into_iter().for_each(|n| *n = n.without_out());
        Line { nodes, closed: false }
    }

    /// The motions that bring the cloth under the first and under the last part to where it lies.
    fn hidden(&self) -> [Affine; 2] {
        let mirror = |l: [Point; 2]| Fold::through(l[0], l[1]).mirror();
        [mirror(self.two) * self.moves[0].inverse(), mirror(self.one) * self.moves[2].inverse()]
    }

    fn edge(&self, with_foot: bool) -> Result<Edge, PleatError> {
        let n = self.outline.nodes.len();
        let [two, one_end, two_end] = self.marks;
        let folds = [self.frames[0].crease(0.5), self.frames[1].crease(0.5)];
        let [left, right] = self.hidden();
        // At the start of the lines the closed edge is the old one: the cloth behind runs along it from
        // one hidden fold to the other.
        let (before, reach) = upto(&backwards(&self.run(two_end, two)), folds[0]).ok_or(PleatError::TooDeep)?;
        let (behind, _) = upto(&self.run(0, one_end), folds[1]).ok_or(PleatError::TooDeep)?;
        let apart: f64 = crate::measure::length(&self.run(0, two));
        if reach <= apart + SAME {
            return Err(PleatError::NotCrossing);
        }
        // The first way runs back over the start of line one to its fold.
        let beyond = Line { nodes: before.nodes.iter().skip_while(|n| n.p.distance(self.one[0]) > SAME).copied().collect(), closed: false };
        let all = chained([&backwards(&beyond), &behind]);
        let top = [before.turned(left.inverse()), all, backwards(&behind).turned(right.inverse())];
        let foot = if with_foot {
            let (under_last, _) = upto(&backwards(&self.run(0, one_end)), folds[1]).ok_or(PleatError::TooDeep)?;
            let (under_first, _) = upto(&self.run(two_end, n), folds[0]).ok_or(PleatError::TooDeep)?;
            let (r, l) = (right.inverse(), left.inverse());
            Some([under_last.turned(r), backwards(&under_last), under_first.clone(), backwards(&under_first).turned(l)])
        } else {
            None
        };
        // First part, pleat, last part, and back along the ends of the lines.
        let mut parts: Vec<(Line, Affine)> = vec![(self.run(0, two).turned(self.moves[0]), self.moves[0].inverse())];
        parts.extend(top.iter().cloned().zip([left, Affine::IDENTITY, right]));
        parts.push((self.run(0, one_end).turned(self.moves[2]), self.moves[2].inverse()));
        if let Some([a, b, ..]) = &foot {
            parts.extend([(a.clone(), right), (b.clone(), Affine::IDENTITY)]);
        }
        parts.push((self.run(one_end, two_end), Affine::IDENTITY));
        if let Some([.., c, d]) = &foot {
            parts.extend([(c.clone(), Affine::IDENTITY), (d.clone(), left)]);
        }
        parts.push((self.run(two_end, n).turned(self.moves[0]), self.moves[0].inverse()));
        let mut nodes: Vec<Node> = parts.first().and_then(|(l, _)| l.nodes.first()).map(|n| Node::corner(n.p)).into_iter().collect();
        let mut homes = vec![];
        for (line, home) in &parts {
            for (i, s) in line.iter_segments().enumerate() {
                go(&mut nodes, s);
                homes.push((s, *home));
                if let (Some(new), Some(old)) = (nodes.last_mut(), line.nodes.get(i + 1)) {
                    (new.smooth, new.divides) = (old.smooth && i + 1 < line.segments(), old.divides);
                }
            }
        }
        if let (Some(last), Some(first)) = (nodes.pop(), nodes.first_mut()) {
            first.h_in = if last.h_in == last.p { first.p } else { last.h_in };
        }
        Ok(Edge { outline: Line { nodes, closed: true }, homes, top, foot })
    }

    /// One half of the pleat: the first lies under the first part, the second under the last one.
    fn half(&self, side: usize, edge: &Edge, crossing: Point) -> Laid {
        let frame = self.frames[side];
        // The fold to be seen, and the line on the part below that it is laid against.
        let (seen, against) = if side == 0 { (frame.a, frame.b) } else { (frame.b, frame.a) };
        let first = |l: &Line| l.nodes.first().map(|n| n.p).unwrap_or_default();
        let last = |l: &Line| l.nodes.last().map(|n| n.p).unwrap_or_default();
        let hidden_top = if side == 0 { first(&edge.top[1]) } else { last(&edge.top[1]) };
        let hidden_foot = match &edge.foot {
            Some(f) => first(&f[if side == 0 { 3 } else { 1 }]),
            None => frame.crease(0.5).meets(seen[1], against[1]),
        };
        let home = self.hidden()[side];
        let down = (super::marks::DOWN / seen[0].distance(seen[1])).min(super::marks::SHARE);
        let level = |l: [Point; 2]| l[0].lerp(l[1], down);
        let top = edge.top[if side == 0 { 0 } else { 2 }].clone();
        let seen_line = |back: bool| if back { Line::polyline([seen[1], seen[0]]) } else { Line::polyline(seen) };
        // The cloth right under the outer part. What lies behind both goes on flat from the part below.
        let under = if side == 0 {
            chained([&seen_line(true), &top, &Line::polyline([hidden_top, hidden_foot])])
        } else {
            chained([&Line::polyline([hidden_foot, hidden_top]), &top, &seen_line(false)])
        };
        let foot = edge.foot.as_ref().map(|f| &f[if side == 0 { 3 } else { 0 }]);
        let mut layers = vec![Layer { outline: ring(std::iter::once(&under).chain(foot)), laid: home }];
        if side == 0 {
            layers.push(Layer { outline: self.behind(edge), laid: Affine::IDENTITY });
        }
        let mut notches = vec![seen[0], hidden_top, against[0]];
        if edge.foot.is_some() {
            notches.extend([seen[1], hidden_foot, against[1]]);
        }
        Laid {
            marks: vec![
                (Mark::Fold, Line::polyline(seen)),
                (Mark::Hidden, Line::polyline([hidden_top, hidden_foot])),
                (Mark::Place, Line::polyline([against[0], crossing, against[1]])),
            ],
            notches,
            arrows: arrow(level(seen), level(against)).into_iter().collect(),
            layers,
            width: [seen[0].distance(against[0]), seen[1].distance(against[1])],
            loose: 0.0,
            stacked: true,
            off: 0.0,
        }
    }

    /// The part below the crossing with the cloth that goes on from it behind the two others.
    fn behind(&self, edge: &Edge) -> Line {
        let [_, one_end, two_end] = self.marks;
        let hem = self.run(one_end, two_end);
        let ends = |a: &Line, b: &Line| Line::polyline(a.nodes.last().into_iter().chain(b.nodes.first()).map(|n| n.p));
        let top = &edge.top[1];
        match &edge.foot {
            Some([_, b, c, _]) => ring([top, &ends(top, b), b, &hem, c, &ends(c, top)]),
            None => ring([top, &ends(top, &hem), &hem, &ends(&hem, top)]),
        }
    }

    fn inner(&self, piece: &Piece) -> Vec<SpreadLine> {
        let side = |l: [Point; 2], p: Point| Hand::of(l[0], l[1], p);
        // The first part lies over the last one where both are.
        let first = side(self.two, self.one[0]);
        let last = side(self.one, self.two[0]);
        let mut out = vec![];
        for (from, line) in piece.inner.iter().enumerate() {
            let cuts = [self.one, self.two].map(|l| kurbo::CubicBez::new(l[0], l[0], l[1], l[1]));
            let at: Vec<Point> = line.iter_segments().flat_map(|s| cuts.iter().flat_map(move |c| meet(s, *c))).collect();
            let pieces = divide_at(line, &at);
            let divided = pieces.len() > 1;
            for l in pieces {
                let looks: Vec<Point> = l.iter_segments().map(|s| kurbo::ParamCurve::eval(&s, 0.5)).collect();
                let most = |on: &dyn Fn(Point) -> bool| 2 * looks.iter().filter(|p| on(**p)).count() > looks.len();
                let part = if most(&|p| side(self.two, p) == first) {
                    0
                } else if most(&|p| side(self.one, p) == last) {
                    2
                } else {
                    1
                };
                out.push(SpreadLine { line: l.turned(self.moves[part]), from, divided, part });
            }
        }
        out
    }
}
