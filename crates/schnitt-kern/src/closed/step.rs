//! One dart closed, and the way back.

use kurbo::{Affine, ParamCurve, Point, Vec2};

use super::carve::{Region, carve, extended};
use super::star::{OpenDart, dart_at, find, join, leg_line, sense, slit, stretch, turn_stretch};
use super::{ClosedError, Shut};
use crate::cut::{Cut, InnerPart, divide_at, node, place, visit_towards};
use crate::measure::directions;
use crate::shape::{Line, Piece, backwards};
use crate::split::crossings;

/// How near a point of a changed outline must be to the tip to be the tip (cm).
const AT_TIP: f64 = 1e-4;
/// An end of the cut this near to a dart's leg runs into that dart (cm).
const AT_DART: f64 = 1e-2;
/// How much the edges of the temporary opening may have turned and still be its edges: about 13 degrees.
const ALIKE: f64 = 0.05;
/// Classes of places: on the part that stays, on the one that turned, and over an opening.
const STAYS: usize = 0;
const TURNED: usize = 1;
const OPEN: usize = 2;

/// How one dart was closed.
#[derive(Clone, Debug)]
pub(super) struct Step {
    tip: Point,
    /// The closed dart from its tip to the edge, and straight on.
    leg: Line,
    /// How the part that turned moved, and where it was and is.
    by: Affine,
    was: Region,
    turned: Region,
    stays: Region,
    /// Both edges of the temporary opening, from the tip on.
    gap: [Line; 2],
    opening: Region,
    /// The opening is a cut that was made for it, not another dart.
    made: bool,
    /// The part that turned follows the opening along the outline.
    follows: bool,
    /// On which side of the closed dart the part that turned lies.
    side: f64,
    /// The outline runs from x to y.
    sense: f64,
    /// The dart's legs were evened out.
    pub evened: bool,
}

fn heading(line: &Line) -> Vec2 {
    directions(line, 0).1.unwrap_or(Vec2::ZERO)
}

/// Where the cut that opens starts: in another dart, or on the edge.
enum Into {
    Dart(usize),
    Edge(Line),
}

/// Where to open for closing `dart`, which is point 0 of `outline`.
fn target(piece: &Piece, dart: &OpenDart, to: Option<Point>, others: &[OpenDart]) -> Result<Into, ClosedError> {
    let outline = &piece.outline;
    let darts: Vec<usize> = (1..outline.nodes.len()).filter(|i| dart_at(outline, *i).is_some_and(|d| d.tip.distance(dart.tip) < AT_TIP)).collect();
    let cut = |p: Point| Cut::plan(piece, p, dart.tip, 1e-2);
    if let Some(p) = to {
        let holds = |i: &usize| {
            let legs = [true, false].map(|before| leg_line(outline, *i, before));
            Region::between(&legs[0], &legs[1]).holds(p) || legs.iter().any(|l| l.nearest(p).is_some_and(|n| n.distance < AT_DART))
        };
        return match darts.into_iter().find(holds) {
            Some(i) => Ok(Into::Dart(i)),
            None => Ok(Into::Edge(cut(p)?.line().clone())),
        };
    }
    let closes = |i: &usize| others.iter().any(|o| find(outline, o).is_some_and(|(k, _)| k == *i));
    if let Some(i) = darts.into_iter().find(|i| !closes(i)) {
        return Ok(Into::Dart(i));
    }
    // Straight on beyond the tip, or as near to that as there is room.
    let axis = -(dart.ends[0].midpoint(dart.ends[1]) - dart.tip).normalize();
    for k in 0..=16 {
        let turn = 7.5 * f64::from((k + 1) / 2) * if k % 2 == 0 { 1.0 } else { -1.0 };
        let way = Affine::rotate(turn.to_radians()) * axis.to_point();
        let ray = Line::polyline([dart.tip, dart.tip + way.to_vec2() * 1_000.0]);
        let first = crossings(outline, &ray)
            .into_iter()
            .filter(|p| p.distance(dart.tip) > 0.5)
            .min_by(|a, b| a.distance(dart.tip).total_cmp(&b.distance(dart.tip)));
        let Some(p) = first.filter(|p| outline.nodes.iter().all(|n| n.p.distance(*p) > 0.3)) else { continue };
        if let Ok(cut) = cut(p) {
            return Ok(Into::Edge(cut.line().clone()));
        }
    }
    Err(ClosedError::NoPlace)
}

impl Step {
    /// Close the dart of `shut` in `piece`. `others` are the darts that are to be closed after it.
    pub fn plan(piece: &Piece, shut: &Shut, others: &[OpenDart], hold: Option<Point>) -> Result<(Self, Piece, Vec<InnerPart>), ClosedError> {
        let mut outline = piece.outline.clone();
        let (visit, dart) = find(&outline, &shut.dart).ok_or(ClosedError::NoDart)?;
        outline.start_at(visit);
        let into = target(&Piece { outline: outline.clone(), inner: vec![] }, &dart, shut.to, others)?;
        let legs = [true, false].map(|before| leg_line(&outline, 0, before));
        let mut borders = legs.to_vec();
        let made = matches!(into, Into::Edge(_));
        let (gap_at, sides) = match into {
            Into::Dart(i) => (i, [true, false].map(|before| leg_line(&outline, i, before))),
            Into::Edge(cut) => {
                let from = cut.nodes.first().map_or(dart.tip, |n| n.p);
                let s = place(&mut outline, from, 1e-3).ok_or(ClosedError::NoPlace)?;
                let s = visit_towards(&outline, s, heading(&cut));
                let edge = backwards(&cut);
                borders.push(extended(&edge));
                (slit(&mut outline, s, &cut), [edge.clone(), edge])
            }
        };
        let n = outline.nodes.len();
        let sense = sense(&outline);
        // The stretch after the dart up to the opening, and the one from the opening on.
        let areas = [stretch(&outline, 0, gap_at), stretch(&outline, gap_at, n)].map(Region::new);
        let first = match hold {
            Some(p) => areas[1].far(p) < areas[0].far(p),
            None => areas[0].line.signed_area().abs() < areas[1].line.signed_area().abs(),
        };
        let [a, b] = areas;
        let (was, stays) = if first { (a, b) } else { (b, a) };
        let by = Affine::rotate_about(dart.angle * sense * if first { -1.0 } else { 1.0 }, dart.tip);
        let (from, to) = if first { (0, gap_at) } else { (gap_at, n) };
        turn_stretch(&mut outline.nodes, from, to, by);
        let uneven = (dart.ends[0].distance(dart.tip) - dart.ends[1].distance(dart.tip)).abs();
        let old = join(&mut outline.nodes, 0).ok_or(ClosedError::NotAlike)?;
        let gap = [sides[0].turned(if first { by } else { Affine::IDENTITY }), sides[1].turned(if first { Affine::IDENTITY } else { by })];
        let turned = Region::new(was.line.turned(by));
        let out = backwards(&old);
        let mut step = Self {
            tip: dart.tip,
            leg: extended(&out),
            by,
            was,
            turned,
            stays,
            opening: Region::between(&gap[0], &gap[1]),
            gap,
            made,
            follows: !first,
            side: 1.0,
            sense,
            evened: uneven > 0.0 && uneven <= crate::cut::EVENED,
        };
        let middle = out.segment(0).map_or(dart.tip, |s| if s.p1 == s.p0 { s.p0.midpoint(s.p3) } else { s.eval(0.5) });
        let v = heading(&out);
        let beside = middle + Vec2::new(-v.y, v.x) * 0.02;
        step.side = if step.turned.far(beside) < step.stays.far(beside) { 1.0 } else { -1.0 };

        let wedge = Region::between(&legs[0], &legs[1]);
        let class = |p: Point| if wedge.holds(p) { OPEN } else { usize::from(step.was.far(p) < step.stays.far(p)) };
        let mut inner = vec![];
        for (i, line) in piece.inner.iter().enumerate() {
            let parts = carve(line, &borders, &class);
            let divided = parts.len() > 1;
            let moved = parts.into_iter().filter(|p| p.0 != OPEN);
            inner.extend(moved.map(|(c, l)| InnerPart {
                line: if c == TURNED { l.turned(by) } else { l },
                from: Some(i),
                divided,
                moved: c == TURNED,
            }));
        }
        inner.push(InnerPart { line: old, from: None, divided: false, moved: false });
        let piece = Piece { outline, inner: inner.iter().map(|i| i.line.clone()).collect() };
        Ok((step, piece, inner))
    }

    /// What place `p` lies on once the dart is closed.
    fn class(&self, p: Point) -> usize {
        if self.opening.holds(p) {
            return OPEN;
        }
        let (turned, stays) = (self.turned.far(p), self.stays.far(p));
        if (turned - stays).abs() > 1e-9 {
            return if turned < stays { TURNED } else { STAYS };
        }
        let side = |s: kurbo::CubicBez| (s.p3 - s.p0).cross(p - s.p0) * self.side > 0.0;
        let near = self.leg.nearest(p).and_then(|at| self.leg.segment(at.seg));
        if near.is_some_and(side) { TURNED } else { STAYS }
    }

    /// Where place `p` of the piece is once the dart is closed.
    pub fn close(&self, p: Point) -> Point {
        if self.was.far(p) < self.stays.far(p) { self.by * p } else { p }
    }

    /// Where place `p` was before the dart was closed. None over the temporary opening.
    pub fn open(&self, p: Point) -> Option<Point> {
        match self.class(p) {
            OPEN => None,
            TURNED => Some(self.by.inverse() * p),
            _ => Some(p),
        }
    }

    /// The parts of `line`, drawn while the dart was closed, on the piece with the dart open; and
    /// whether some of it ran over the temporary opening and is left out.
    pub fn open_line(&self, line: &Line) -> (Vec<Line>, bool) {
        let [a, b] = &self.gap;
        let parts = carve(line, &[self.leg.clone(), a.clone(), b.clone()], &|p| self.class(p));
        let lost = parts.iter().any(|p| p.0 == OPEN);
        let back = self.by.inverse();
        let parts = parts.into_iter().filter(|p| p.0 != OPEN);
        (parts.map(|(c, l)| if c == TURNED { l.turned(back) } else { l }).collect(), lost)
    }

    /// `outline`, changed while the dart was closed, with the dart open again. The temporary opening closes
    /// completely: a wedge that was taken off at the edge meanwhile, which made the opening wider, goes into
    /// the dart. The parts moved differently then, and lines go back by the step that is returned, too.
    pub fn open_outline(&self, outline: &Line) -> Result<(Line, Option<Self>), ClosedError> {
        let mut line = if sense(outline) == self.sense { outline.clone() } else { backwards(outline) };
        let visits: Vec<usize> = (0..line.nodes.len()).filter(|i| node(&line, *i).p.distance(self.tip) < AT_TIP).collect();
        if visits.is_empty() {
            return Ok((self.open_part(line)?, None));
        }
        // The visit between the edges of the opening.
        let ways = self.gap.each_ref().map(heading);
        let like = |i: &usize| match directions(&line, *i) {
            (Some(arrive), Some(leave)) => leave.dot(ways[1]) - arrive.dot(ways[0]),
            _ => -2.0,
        };
        let gap =
            visits.iter().copied().max_by(|a, b| like(a).total_cmp(&like(b))).filter(|i| like(i) > 2.0 - ALIKE).ok_or(ClosedError::OpeningChanged)?;
        for i in visits {
            if let Some(k) = line.nodes.get_mut(i) {
                *k = crate::split::moved(*k, self.tip);
            }
        }
        line.start_at(gap);
        let changed = if self.made { self.widened(&line)? } else { None };
        let step = changed.as_ref().unwrap_or(self);
        let line = step.reopened(line)?;
        Ok(match changed {
            None => (line.0, None),
            Some(step) => (line.0, Some(step.around(line.1, line.2))),
        })
    }

    /// This step as it is when the temporary opening at point 0 of `line` is wider or narrower now.
    fn widened(&self, line: &Line) -> Result<Option<Self>, ClosedError> {
        let now = dart_at(line, 0).ok_or(ClosedError::OpeningChanged)?;
        let old = heading(&self.gap[0]).cross(heading(&self.gap[1])).atan2(heading(&self.gap[0]).dot(heading(&self.gap[1]))).abs();
        let more = now.angle - old;
        if more.abs() < 1e-9 {
            return Ok(None);
        }
        let way = self.sense * if self.follows { 1.0 } else { -1.0 };
        let mut step = Self { by: Affine::rotate_about(way * more, self.tip) * self.by, ..self.clone() };
        // The closed dart moved along when its part did: the point at its end tells.
        let end = self.leg.nodes.iter().rev().nth(1).map_or(self.tip, |k| k.p);
        let moved = [1.0, -1.0].map(|s| Affine::rotate_about(s * more, self.tip));
        let there = |by: &&Affine| line.nodes.iter().any(|k| k.p.distance(**by * end) < 1e-6);
        if let Some(by) = moved.iter().find(there) {
            step.leg = self.leg.turned(*by);
        }
        let sides = [true, false].map(|before| leg_line(line, 0, before));
        step.opening = Region::between(&sides[0], &sides[1]);
        step.gap = sides;
        Ok(Some(step))
    }

    /// This step with the parts as they are: `from`, the outline led along the closed dart, whose tip is point
    /// 0 and point `tip`.
    fn around(mut self, from: Line, tip: usize) -> Self {
        let areas = [stretch(&from, 0, tip), stretch(&from, tip, from.nodes.len())].map(Region::new);
        let [a, b] = areas;
        (self.turned, self.stays) = if self.follows { (a, b) } else { (b, a) };
        self
    }

    /// `line`, whose point 0 is the tip at the temporary opening, with the dart open; before that, led along
    /// the closed dart; and which point the tip is there.
    fn reopened(&self, mut line: Line) -> Result<(Line, Line, usize), ClosedError> {
        // Up along the closed dart to where the outline crosses it now.
        let along = |p: &Point| {
            self.leg
                .nearest(*p)
                .map_or(0.0, |at| (0..at.seg).map(|i| crate::measure::segment_length(&self.leg, i)).sum::<f64>() + self.leg.into_segment(&at))
        };
        let mut ends = crossings(&line, &self.leg);
        ends.extend(line.nodes.iter().map(|k| k.p).filter(|p| self.leg.nearest(*p).is_some_and(|n| n.distance < 1e-5)));
        let end = ends.into_iter().filter(|p| along(p) > 1e-2).min_by(|a, b| along(a).total_cmp(&along(b))).ok_or(ClosedError::OpeningChanged)?;
        let s = place(&mut line, end, 1e-3).ok_or(ClosedError::OpeningChanged)?;
        let end = node(&line, s).p;
        let leg = divide_at(&self.leg, &[end]).into_iter().next().ok_or(ClosedError::OpeningChanged)?;
        let mut cut = backwards(&leg);
        if let Some(k) = cut.nodes.first_mut() {
            *k = crate::split::moved(*k, end);
        }
        let s = visit_towards(&line, s, heading(&cut));
        let tip = slit(&mut line, s, &cut);
        let led = line.clone();
        let (from, to) = if self.follows { (0, tip) } else { (tip, line.nodes.len()) };
        turn_stretch(&mut line.nodes, from, to, self.by.inverse());
        if self.made {
            join(&mut line.nodes, 0).ok_or(ClosedError::OpeningChanged)?;
        }
        Ok((line, led, tip))
    }

    /// An outline without the dart's tip: a part that was cut off while the dart was closed.
    fn open_part(&self, line: Line) -> Result<Line, ClosedError> {
        if Region::new(line.clone()).holds(self.tip) {
            return Err(ClosedError::OpeningChanged);
        }
        match carve(&line, std::slice::from_ref(&self.leg), &|p| self.class(p)).as_slice() {
            [(STAYS, _)] => Ok(line),
            [(TURNED, _)] => Ok(line.turned(self.by.inverse())),
            _ => Err(ClosedError::TipGone),
        }
    }
}
