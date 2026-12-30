//! Pleats in a piece: it is opened along the pleat lines, and the cloth in between gets the edge it
//! needs so that, once the pleats are laid, the edge runs as it did before. That is what folding the
//! paper, cutting the edge through all layers and unfolding it gives.
//!
//! A pleat has two lines that come to lie on each other: its own line on the part before it and on the
//! part after it. Its depth is all the cloth between them, straight across: a pleat 6 cm deep reaches
//! 3 cm under the piece when it is laid to one side, and 1.5 cm to either side as a box pleat.

mod cross;
mod edge;
mod fold;
mod marks;
mod more;
mod raw;
mod skirt;
mod underlay;

use kurbo::{Affine, Point, Vec2};

pub use cross::{Crossed, cross};
pub use edge::{Folded, at_fold, edge_folds};
pub(crate) use fold::Fold;
pub use marks::{Laid, Layer, Mark};
pub use more::{rough, row, share_dart};
pub use skirt::{Panel, Skirt, SkirtMeasures, skirt};
pub use underlay::{SeamPleat, SeamPleatMeasures, seam_pleat};

use crate::cut::CutError;
use crate::meet::hits;
use crate::shape::{Line, Node, Piece, SAME, inside};
use crate::spread::{Opening, SpreadError, SpreadLine, spread};
use fold::{Frame, Trimmed, Under, trim};
use raw::{End, Raw, Wedge, go, wedges};

/// The deepest a pleat can be (cm).
const DEEPEST: f64 = 200.0;
/// How far a laid layer may stick out of the piece by rounding (cm).
const BESIDE: f64 = 1e-3;
/// Round the edge over gathers where it bends less than this (radians).
const FLAT: f64 = 0.8;

/// One side of a pleat line, seen along it from its start to its end, as on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hand {
    Left,
    Right,
}

impl Hand {
    /// The side of the line from `start` to `end` that `p` lies on.
    pub fn of(start: Point, end: Point, p: Point) -> Self {
        if (end - start).cross(p - start) < 0.0 { Self::Left } else { Self::Right }
    }

    pub fn other(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }

    /// Square to `along`, to this side, 1 long.
    pub(crate) fn square(self, along: Vec2) -> Vec2 {
        let v = Vec2::new(along.y, -along.x).normalize();
        if self == Self::Left { v } else { -v }
    }
}

/// How a pleat is laid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// All of it lies under the part on one side of the line; that part's edge is the fold to be seen.
    OneWay { under: Hand },
    /// An inverted pleat: two folds meet on the line, the cloth lies behind them.
    Inverted,
    /// A box pleat: the cloth lies on top, with a fold on either side of the line.
    Box,
    /// A tuck: the cloth is stitched off along the line and lies on top of one side.
    Tuck { over: Hand },
    /// No pleat: the width stays loose, to be gathered, and the edge runs on over it as one curve.
    Gather,
}

impl Kind {
    pub const ALL: [Self; 7] = [
        Self::OneWay { under: Hand::Left },
        Self::OneWay { under: Hand::Right },
        Self::Inverted,
        Self::Box,
        Self::Tuck { over: Hand::Left },
        Self::Tuck { over: Hand::Right },
        Self::Gather,
    ];
}

/// Where a pleat runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Course {
    /// From a place on the edge to another one, or to a place inside the piece where the pleat ends: the
    /// piece is opened as far as the edge beyond it then, but there is no fold below that place. A line
    /// that starts or ends at the tip of a dart takes the dart's cloth into the pleat.
    Line { start: Point, end: Point },
    /// The dart whose opening is at this place becomes a pleat that ends at its tip.
    Dart(Point),
}

/// How the laid pleat gets narrower or wider towards one end, by moving both of its lines there.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Taper {
    /// By how much the laid edge gets shorter there (cm; -10 to 10). Less than 0 makes it longer and the
    /// pleat less deep, as for a hem that flares.
    pub narrower: f64,
    /// How far from the edge that begins, along the line (cm; from 1 on).
    pub over: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pleat {
    pub course: Course,
    pub kind: Kind,
    /// All the cloth in the pleat at the start and at the end of its line, straight across (cm; 0 to
    /// 200). A line that ends inside the piece has the second one on the edge beyond. Not for a dart.
    pub depth: [f64; 2],
    /// At the start and at the end. An end at a dart, or one inside the piece, has none.
    pub taper: [Taper; 2],
    /// How far the laid pleat is stitched down from its start (cm); 0 not at all.
    pub stitched: f64,
}

impl Pleat {
    pub fn new(start: Point, end: Point, kind: Kind, depth: [f64; 2]) -> Self {
        Self { course: Course::Line { start, end }, kind, depth, taper: [Taper::default(); 2], stitched: 0.0 }
    }

    pub fn of_dart(at: Point, kind: Kind) -> Self {
        Self { course: Course::Dart(at), kind, depth: [0.0; 2], taper: [Taper::default(); 2], stitched: 0.0 }
    }
}

/// Why there are no pleats.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PleatError {
    #[error("There is no pleat to lay")]
    NoPleat,
    #[error("The pleat must start on the edge of the piece")]
    StartOffEdge,
    #[error("The depth of a pleat must be between 0 and 200 cm")]
    Depth,
    #[error("The piece is not wide enough beside the line for a pleat this deep")]
    TooDeep,
    #[error("There is no dart here")]
    NoDart,
    #[error("There is no room for the pleat to get narrower or wider here")]
    NoRoom,
    #[error("The pleats must be deeper at the top than the two lines are apart there")]
    Shallow,
    #[error("The two lines of a scissor pleat must cross inside the piece")]
    NotCrossing,
    #[error("The edge must be a straight seam")]
    NotStraight,
    #[error("Each fold must be narrower than the ones before it leave room for")]
    FoldsStickOut,
    #[error("The seams of this skirt would show on top of the pleats")]
    SeamShows,
    #[error("The cloth is not wide enough for these pleats")]
    ClothTooNarrow,
    #[error(transparent)]
    Spread(#[from] SpreadError),
}

impl From<CutError> for PleatError {
    fn from(e: CutError) -> Self {
        Self::Spread(e.into())
    }
}

/// A piece with pleats.
#[derive(Clone, Debug, PartialEq)]
pub struct Pleated {
    pub outline: Line,
    /// The lines drawn inside, divided at the pleats.
    pub inner: Vec<SpreadLine>,
    /// The parts between the pleats as they were, and how each one moved.
    pub parts: Vec<(Line, Affine)>,
    /// For each segment of the outline, the one of the old outline that it is or comes to lie on.
    pub from: Vec<usize>,
    /// One for each pleat asked for.
    pub pleats: Vec<Laid>,
}

impl Pleated {
    pub fn into_piece(self) -> Piece {
        Piece { outline: self.outline, inner: self.inner.into_iter().map(|i| i.line).collect() }
    }
}

/// A pleat on its way into the piece. Side A comes first along the outline where the pleat starts.
struct Gap {
    /// Its lines on both sides, from start to end.
    main: Frame,
    /// Brings side A back to where it was.
    home: Affine,
    /// The ends at the start and at the end of the line, among [`Raw::ends`].
    ends: [Option<usize>; 2],
    trimmed: [Option<Trimmed>; 2],
    under: Under,
    /// Where the folds end on either side, when that is inside the piece.
    until: Option<[Point; 2]>,
    /// It took in a dart, so the piece isn't flat around it.
    dart: bool,
}

/// Lay `pleats` into `piece`. Their lines start and end on its outline or no farther than `reach` from it.
/// The part that `hold` lies on stays where it is; without one, the largest.
pub fn lay(piece: &Piece, pleats: &[Pleat], hold: Option<Point>, reach: f64) -> Result<Pleated, PleatError> {
    if pleats.is_empty() {
        return Err(PleatError::NoPleat);
    }
    if !piece.outline.closed || piece.outline.segments() < 2 {
        return Err(CutError::NoOutline.into());
    }
    if pleats.iter().any(|p| !p.depth.iter().all(|d| (0.0..=DEEPEST).contains(d))) {
        return Err(PleatError::Depth);
    }
    let darts = wedges(&piece.outline);
    let lines = pleats.iter().map(|p| resolved(&piece.outline, p, &darts, reach)).collect::<Result<Vec<_>, _>>()?;
    let openings: Vec<Opening> = lines.iter().filter_map(|l| l.opening).collect();
    let (outline, inner, parts, from) = if openings.is_empty() {
        let inner = piece.inner.iter().enumerate().map(|(from, line)| SpreadLine { line: line.clone(), from, divided: false, part: 0 });
        (piece.outline.clone(), inner.collect(), vec![(piece.outline.clone(), Affine::IDENTITY)], (0..piece.outline.segments()).collect())
    } else {
        let s = spread(piece, &openings, hold, true, reach)?;
        (s.outline, s.inner, s.parts, s.from)
    };
    let mut raw = Raw { line: outline, from, ends: vec![] };
    let mut gaps: Vec<Gap> = pleats.iter().zip(&lines).map(|(p, l)| put(&mut raw, &parts, p, l)).collect::<Result<_, _>>()?;
    for (gap, (pleat, line)) in gaps.iter().zip(pleats.iter().zip(&lines)) {
        tapered(&mut raw, gap, pleat, line)?;
    }
    let region = piece.outline.to_path();
    let mut deep: Vec<[f64; 2]> = vec![[0.0; 2]; raw.ends.len()];
    for (gap, _) in gaps.iter_mut().zip(pleats).filter(|(_, p)| p.kind != Kind::Gather) {
        for (k, end) in gap.ends.iter().enumerate() {
            // No cloth to cut the edge of, or no folds at that end.
            let Some((i, e)) = end.and_then(|i| Some((i, raw.ends.get(i)?))).filter(|(_, e)| e.first != e.last) else { continue };
            if k == 1 && gap.until.is_some() {
                continue;
            }
            let under = match gap.under {
                Under::First if k == 1 => Under::Last,
                Under::Last if k == 1 => Under::First,
                same => same,
            };
            let made = trim(&e.frame, [&raw.way(i, true), &raw.way(i, false)], under).ok_or(PleatError::TooDeep)?;
            deep.iter_mut().skip(i).take(1).for_each(|d| *d = made.reach);
            gap.trimmed.iter_mut().skip(k).take(1).for_each(|t| *t = Some(made.clone()));
        }
    }
    let fits = |p: &Point| inside(&region, *p) || piece.outline.nearest(*p).is_some_and(|n| n.distance < BESIDE);
    let laid = |(pleat, gap): (&Pleat, &Gap)| {
        if pleat.kind == Kind::Gather {
            return Ok(marks::gathered(gap, &raw));
        }
        let laid = marks::laid(pleat, gap, &raw, stacked(&raw, gap, &deep));
        if gap.dart || [false, true].iter().any(|t| marks::hidden(gap, *t).iter().all(fits)) { Ok(laid) } else { Err(PleatError::TooDeep) }
    };
    let pleats: Vec<Laid> = pleats.iter().zip(&gaps).map(laid).collect::<Result<_, _>>()?;
    let (outline, from) = closed(&raw, &gaps, piece);
    Ok(Pleated { outline, inner, parts, from, pleats })
}

/// A pleat line with its ends on the outline.
struct Drawn {
    /// Not for a dart that is a pleat as it is.
    opening: Option<Opening>,
    /// The darts at its start and its end.
    darts: [Option<Wedge>; 2],
    until: Option<Point>,
}

fn resolved(outline: &Line, pleat: &Pleat, darts: &[Wedge], reach: f64) -> Result<Drawn, PleatError> {
    let (start, end) = match pleat.course {
        Course::Dart(at) => {
            let near = darts.iter().min_by(|a, b| a.away(at).total_cmp(&b.away(at))).filter(|d| d.away(at) <= reach.max(SAME));
            return Ok(Drawn { opening: None, darts: [Some(*near.ok_or(PleatError::NoDart)?), None], until: None });
        }
        Course::Line { start, end } => (start, end),
    };
    if !(start.is_finite() && end.is_finite()) || start.distance(end) < 10.0 * SAME {
        return Err(CutError::TooShort.into());
    }
    let on = |p: Point| outline.nearest(p).filter(|n| n.distance <= reach.max(SAME)).map(|n| n.p);
    let start = on(start).ok_or(PleatError::StartOffEdge)?;
    let (end, until) = match on(end) {
        Some(end) => (end, None),
        None => (beyond(outline, start, end).ok_or(SpreadError::from(CutError::Outside))?, Some(end)),
    };
    // Of the darts at an end of the line, the one that points along it.
    let dart = |at: Point, to: Point| {
        let here = darts.iter().filter(|d| d.tip.distance(at) < 1e-4);
        here.filter(|d| d.points_to(to) > 0.0).max_by(|a, b| a.points_to(to).total_cmp(&b.points_to(to))).copied()
    };
    let opening = Opening { start, end, at_start: pleat.depth[0], at_end: pleat.depth[1] };
    Ok(Drawn { opening: Some(opening), darts: [dart(start, end), dart(end, start)], until })
}

/// Where the line from `start` over `p` leaves the outline behind `p`.
fn beyond(outline: &Line, start: Point, p: Point) -> Option<Point> {
    if !inside(&outline.to_path(), p) {
        return None;
    }
    let ray = kurbo::Line::new(p, p + (p - start).normalize() * 2_000.0);
    let ends = outline.iter_segments().flat_map(|s| hits(&s, ray)).map(|h| h.on_line).filter(|t| *t > 0.0);
    ends.min_by(f64::total_cmp).map(|t| ray.p0 + (ray.p1 - ray.p0) * t)
}

/// Find the lines and ends of a pleat in the opened outline.
fn put(raw: &mut Raw, parts: &[(Line, Affine)], pleat: &Pleat, line: &Drawn) -> Result<Gap, PleatError> {
    let clockwise = raw.line.signed_area() >= 0.0;
    // Side A comes first along the outline where the pleat starts.
    let a = if clockwise { Hand::Right } else { Hand::Left };
    let under = match pleat.kind {
        Kind::OneWay { under: hand } | Kind::Tuck { over: hand } => {
            if hand == a {
                Under::First
            } else {
                Under::Last
            }
        }
        _ => Under::Both,
    };
    let gap = |main, home, dart| Gap { main, home, ends: [None; 2], trimmed: [None, None], under, until: None, dart };
    let Some(o) = line.opening else {
        // The dart lies on one of the parts, wherever that is now.
        let dart = line.darts[0].ok_or(PleatError::NoDart)?;
        let on = |l: &Line| [dart.tip, dart.legs[0], dart.legs[1]].iter().all(|p| l.nearest(*p).is_some_and(|n| n.distance < 1e-4));
        let part = parts.iter().position(|(l, _)| on(l)).unwrap_or(0);
        let by = parts.get(part).map_or(Affine::IDENTITY, |(_, by)| *by);
        let frame = turned(&dart.frame(), by, by);
        let mut gap = gap(frame, by.inverse(), true);
        let tip = raw.at(frame.a[1]).ok_or(PleatError::NoDart)?;
        let ends = raw.from(tip, frame.a[0], true).zip(raw.from(tip, frame.b[0], false)).ok_or(PleatError::NoDart)?;
        gap.ends[0] = Some(raw.ends.len());
        raw.ends.push(End { first: ends.0, last: ends.1, frame, parts: [part, part], partner: None });
        return Ok(gap);
    };
    let (s, e) = (o.start, o.end);
    let beside = |hand: Hand| {
        let square = hand.square(e - s);
        let looks = [1e-3, 1e-4, 1e-2].iter().flat_map(|by| [0.5, 0.31, 0.77].map(|t| s.lerp(e, t) + square * *by));
        let part = looks.into_iter().find_map(|p| parts.iter().position(|(l, _)| inside(&l.to_path(), p)));
        part.and_then(|i| Some((i, parts.get(i)?.1))).ok_or(SpreadError::EndInside)
    };
    let ((part_a, by_a), (part_b, by_b)) = (beside(a)?, beside(a.other())?);
    let main = turned(&Frame { a: [s, e], b: [s, e] }, by_a, by_b);
    let mut gap = gap(main, by_a.inverse(), line.darts.iter().any(Option::is_some));
    if let Some(p) = line.until {
        gap.until = Some([by_a * p, by_b * p]);
    }
    for (k, dart) in line.darts.iter().enumerate() {
        // Along the outline, side B comes first at the far end.
        let (first, last, sides) = if k == 0 { (by_a, by_b, [part_a, part_b]) } else { (by_b, by_a, [part_b, part_a]) };
        let at = [s, e][k];
        let wide = (first * at).distance(last * at) > SAME;
        let i = if wide { raw.pair(first * at, last * at) } else { raw.at(first * at) }.ok_or(SpreadError::EndInside)?;
        let ((first, last), frame) = match dart {
            Some(d) => {
                let tip = i;
                let frame = turned(&d.frame(), first, last);
                let ends = raw.from(tip, frame.a[0], true).zip(raw.from(tip, frame.b[0], false)).ok_or(PleatError::NoDart)?;
                (ends, frame)
            }
            None => {
                let own = turned(&Frame { a: [at, [e, s][k]], b: [at, [e, s][k]] }, first, last);
                ((i, if wide { (i + 1) % raw.line.nodes.len() } else { i }), own)
            }
        };
        gap.ends[k] = Some(raw.ends.len());
        raw.ends.push(End { first, last, frame, parts: sides, partner: None });
    }
    for (one, other) in [(gap.ends[0], gap.ends[1]), (gap.ends[1], gap.ends[0])] {
        one.and_then(|i| raw.ends.get_mut(i)).into_iter().for_each(|e| e.partner = other);
    }
    Ok(gap)
}

/// Each line of `f` moved by its own motion.
fn turned(f: &Frame, a: Affine, b: Affine) -> Frame {
    Frame { a: f.a.map(|p| a * p), b: f.b.map(|p| b * p) }
}

/// Move the lines of a pleat at its ends, as its tapers say.
fn tapered(raw: &mut Raw, gap: &Gap, pleat: &Pleat, line: &Drawn) -> Result<(), PleatError> {
    for (k, taper) in pleat.taper.iter().enumerate() {
        let half = 0.5 * taper.narrower;
        if half == 0.0 || line.darts[k].is_some() || (k == 1 && line.until.is_some()) || line.opening.is_none() {
            continue;
        }
        let main = if k == 0 { gap.main } else { gap.main.swapped() };
        let to = 1 - k;
        let long = main.a[0].distance(main.a[1]);
        if !half.is_finite() || !(1.0..long).contains(&taper.over) {
            return Err(PleatError::NoRoom);
        }
        let i = gap.ends[k].ok_or(PleatError::NoRoom)?;
        let (first, last) = raw.ends.get(i).map(|e| (e.first, e.last)).ok_or(PleatError::NoRoom)?;
        if half > 0.0 {
            let at = raw.put_beside(first, half, true).ok_or(PleatError::NoRoom)?;
            raw.ends.get_mut(i).into_iter().for_each(|e| e.first = at);
            let last = raw.ends.get(i).map_or(last, |e| e.last);
            let at = raw.put_beside(last, half, false).ok_or(PleatError::NoRoom)?;
            raw.ends.get_mut(i).into_iter().for_each(|e| e.last = at);
        } else {
            let (p, q) = (raw.point(first), raw.point(last));
            if p.distance(q) <= -taper.narrower + SAME {
                return Err(PleatError::NoRoom);
            }
            let (arrive, leave) = (crate::measure::directions(&raw.line, first).0, crate::measure::directions(&raw.line, last).1);
            let (Some(arrive), Some(leave)) = (arrive, leave) else { return Err(PleatError::NoRoom) };
            let at = raw.put_after(first, p - arrive * half);
            raw.ends.get_mut(i).into_iter().for_each(|e| e.first = at);
            // The new points are the ends now, so that the edge runs on straight to them.
            raw.straighten(first);
            let before = raw.ends.get(i).map_or(at, |e| e.first);
            let at = raw.put_after(before, q + leave * half);
            raw.ends.get_mut(i).into_iter().for_each(|e| e.last = at);
            raw.straighten(at);
        }
        let (first, last) = raw.ends.get(i).map(|e| (raw.point(e.first), raw.point(e.last))).ok_or(PleatError::NoRoom)?;
        let inner = |line: [Point; 2]| line[k].lerp(line[to], taper.over / long);
        raw.ends.get_mut(i).into_iter().for_each(|e| e.frame = Frame { a: [first, inner(main.a)], b: [last, inner(main.b)] });
    }
    Ok(())
}

/// Does the cloth of the pleat reach under the next pleat, or meet the cloth of that one?
fn stacked(raw: &Raw, gap: &Gap, deep: &[[f64; 2]]) -> bool {
    gap.ends.iter().flatten().any(|i| {
        [0usize, 1].into_iter().any(|side| {
            let Some((far, next)) = raw.way(*i, side == 0).next else { return false };
            let own = deep.get(*i).map_or(0.0, |d| d[side]);
            let other = deep.get(next).map_or(0.0, |d| d[1 - side]);
            own > far + SAME || (own > 0.0 && own + other > far + SAME)
        })
    })
}

/// The outline with the edges of the pleats in it, and which old segment each of its segments lies on.
fn closed(raw: &Raw, gaps: &[Gap], piece: &Piece) -> (Line, Vec<usize>) {
    let n = raw.line.nodes.len();
    let start = raw.ends.first().map_or(0, |e| e.last);
    let mut nodes = vec![Node::corner(raw.point(start))];
    let mut from = vec![];
    let mut i = start;
    for _ in 0..2 * n {
        let here = gaps.iter().find_map(|g| {
            let k = (0..2).find(|k| g.ends[*k].and_then(|e| raw.ends.get(e)).is_some_and(|e| e.first == i && e.last != i))?;
            Some((g, k, g.ends[k].and_then(|e| raw.ends.get(e))?))
        });
        if let Some((gap, k, end)) = here {
            for (r, run) in gap.trimmed[k].iter().flat_map(|t| &t.runs).enumerate() {
                let home = marks::home(gap, raw, k, r);
                for s in run.iter_segments() {
                    go(&mut nodes, s);
                    let old = piece.outline.nearest(home * kurbo::ParamCurve::eval(&s, 0.5));
                    from.push(old.map_or(0, |at| at.seg));
                }
            }
            if gap.trimmed[k].is_none() {
                for s in bridge(raw, end) {
                    go(&mut nodes, s);
                    from.push(raw.from.get((i + n - 1) % n).copied().unwrap_or(0));
                }
            }
            i = end.last;
        } else {
            let Some(s) = raw.line.segment(i) else { break };
            go(&mut nodes, s);
            from.push(raw.from.get(i).copied().unwrap_or(0));
            i = (i + 1) % n;
            let old = raw.line.nodes.get(i).copied();
            if let (Some(new), Some(old)) = (nodes.last_mut(), old) {
                new.divides = old.divides;
                new.smooth = old.smooth && !raw.ends.iter().any(|e| e.first == i || e.last == i);
            }
        }
        if i == start {
            break;
        }
    }
    if let (Some(last), Some(first)) = (nodes.pop(), nodes.first_mut()) {
        first.h_in = if last.h_in == last.p { first.p } else { last.h_in };
        first.divides = last.divides;
    }
    (Line { nodes, closed: true }, from)
}

/// The edge over gathered cloth: it goes on in its own direction on either side.
fn bridge(raw: &Raw, end: &End) -> Vec<kurbo::CubicBez> {
    let (p, q) = (raw.point(end.first), raw.point(end.last));
    let third = p.distance(q) / 3.0;
    let ways = (crate::measure::directions(&raw.line, end.first).0, crate::measure::directions(&raw.line, end.last).1);
    match ways {
        (Some(a), Some(b)) if a.cross(b).atan2(a.dot(b)).abs() < FLAT => vec![kurbo::CubicBez::new(p, p + a * third, q - b * third, q)],
        _ => vec![kurbo::CubicBez::new(p, p, q, q)],
    }
}
