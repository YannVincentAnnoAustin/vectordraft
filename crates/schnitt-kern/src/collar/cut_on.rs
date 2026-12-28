//! Standing collars cut in one with front and back, and the short open jacket that has one.

use kurbo::{CubicBez, Point, Vec2};

use super::curve::{along, arc, ends, first, joined, last, left, line, long, parallel, rounded, straight};
use super::laid::{faced, front_facing, inner_edge};
use super::neck::Body;
use super::shawl::open;
use super::{Changed, CollarError, Field as F, Half, Kind, Made, Mark, Part, Settings, Tick, What};
use crate::cut::divide_at;
use crate::facing::{facing, part_with, run_through};
use crate::measure::{Seam, seam_line, seams};
use crate::shape::{Line, Piece, SAME, backwards};
use crate::split::crossings;

/// The corner between shoulder and collar is rounded over no more than this share of the collar's height.
const SHARE: f64 = 0.45;
/// How far the first handle goes to the corner of the edge's tangents where the second one ends there.
const EVEN: f64 = 0.72;
/// Lines this long reach over any piece (cm).
const BEYOND: f64 = 500.0;

pub(super) fn cut_on(front: Half<'_>, back: Half<'_>, set: &Settings) -> Result<Made, CollarError> {
    let shorter = set.get(F::Shorter);
    if shorter <= 0.0 {
        return drawn(front, back, set);
    }
    let (a, b) = (Short::new(front, shorter)?, Short::new(back, shorter)?);
    let mut made = drawn(a.half(), b.half(), set)?;
    made.front = made.front.map(|c| a.named(c));
    made.back = made.back.map(|c| b.named(c));
    Ok(made)
}

/// A piece with its hem taken off.
struct Short {
    piece: Piece,
    neck: usize,
    from: Vec<usize>,
    segments: Vec<Option<usize>>,
}

impl Short {
    fn new(half: Half<'_>, by: f64) -> Result<Self, CollarError> {
        let body = Body::new(half, 0.0)?;
        let low = body.low_point().y - by;
        if low < 1.0 {
            return Err(CollarError::NoRoom);
        }
        let level = Line::polyline([(-BEYOND, low), (BEYOND, low)]).turned(body.frame);
        let outline = &half.piece.outline;
        let old = *seams(outline).get(half.neck).ok_or(CollarError::NoOutline)?;
        let edge = run_through(outline, &level, body.frame * Point::new(0.5, low)).ok_or(CollarError::NoRoom)?;
        let made = part_with(half.piece, &edge, old.start)?;
        let same = |s: &Seam| s.start.distance(old.start) < SAME && s.end.distance(old.end) < SAME;
        let neck = seams(&made.piece.outline).iter().position(same).ok_or(CollarError::NoRoom)?;
        Ok(Self { piece: made.piece, neck, from: made.from, segments: made.segments })
    }

    fn half(&self) -> Half<'_> {
        Half { piece: &self.piece, neck: self.neck }
    }

    /// With the names of the piece as it was.
    fn named(&self, mut made: Changed) -> Changed {
        made.segments.iter_mut().for_each(|s| *s = s.and_then(|i| self.segments.get(i).copied().flatten()));
        made.from.clone_from(&self.from);
        made
    }
}

fn drawn(front: Half<'_>, back: Half<'_>, set: &Settings) -> Result<Made, CollarError> {
    let (mut body, mut behind) = (Body::new(front, 0.0)?, Body::new(back, 0.0)?);
    body.deepen(set.get(F::Wider), 0.0)?;
    behind.deepen(set.get(F::Wider), set.get(F::LowerBack))?;
    let necks = [long(&body.neck()), long(&behind.neck())];
    let (height, there) = (set.get(F::Height), body.on_shoulder(set.get(F::FacingShoulder))?);
    let (mut parts, reach) = (vec![], set.get(F::Round).min(SHARE * height));

    // Both shoulder seams go on up the collar, and round the corner there.
    let shoulders = [(body.shoulder_length()?, body.shoulder_end()?), (behind.shoulder_length()?, behind.shoulder_end()?)];
    let [(front_long, front_end), (back_long, back_end)] = shoulders;
    let edge = front_edge(&mut body, set, reach)?;
    let mut sewn = body.stretch(edge.top, front_end)?;
    let first = back_edge(&mut behind.clone(), set, height, reach)?;
    let missing = long(&sewn) - front_long + back_long - long(&first.0.stretch(first.1.top, back_end)?);
    let (made, back_top) = back_edge(&mut behind, set, height + missing, reach)?;
    let mut behind = made;
    let mut sewn_back = behind.stretch(back_top.top, back_end)?;

    if set.has(Tick::Facing) {
        let mut part =
            if set.kind == Kind::Bolero { around(&body, &edge, there, set, &sewn)? } else { front_facing(&body, edge.begins, there, set, &sewn)? };
        part.notches.clear();
        parts.push(part.turned(body.frame));
        let whole = Piece { outline: behind.outline.clone(), inner: vec![] };
        let made = facing(&whole, seam_at(&whole.outline, back_top.top, back_top.at)?, set.get(F::BackFacing))?;
        let mut part = Part::new(What::BackFacing, made.piece.outline, sewn_back.clone());
        let centre = part.outline.nodes.iter().map(|n| n.p).filter(|p| p.x.abs() < SAME).fold(back_top.begins, |a, b| if b.y > a.y { b } else { a });
        part.centre = Some(Line::polyline([back_top.begins, centre]));
        part.fold = true;
        part.notches.push((Mark::CentreBack, back_top.begins));
        parts.push(part.turned(behind.frame));
    }
    let cm = set.get(F::Open);
    if cm > 0.0 {
        // Each takes it from its own dart; one without stays as it is.
        let ways = [open(&mut body, front, edge.at, cm, edge.stays), open(&mut behind, back, back_top.at, cm, back_top.stays)];
        if ways.iter().all(Result::is_err) {
            return Err(CollarError::NoDart);
        }
        let [a, b] = ways.map(Result::unwrap_or_default);
        (sewn, sewn_back) = (sewn.turned(a), sewn_back.turned(b));
    }
    let new = [body.changed(front, &sewn), behind.changed(back, &sewn_back)];
    let [front, back] = new.map(Some);
    Ok(Made { parts, front, back, necks })
}

/// The facing along the front edge, round its corner and along the hem to the side.
fn around(body: &Body, edge: &Edge, there: Point, set: &Settings, sewn: &Line) -> Result<Part, CollarError> {
    let width = set.get(F::FacingWidth);
    let hem = edge.hem.as_ref().ok_or(CollarError::NoFacing)?;
    let inner = inner_edge(body, there, first(hem).ok_or(CollarError::NoFacing)?.y, width)?;
    let hem = parallel(hem, width).ok_or(CollarError::NoFacing)?;
    let (end, (_, on)) = last(&hem).zip(ends(&hem)).ok_or(CollarError::NoFacing)?;
    let hem = joined(&[&hem, &line([straight(end, end + BEYOND * on)])]);
    let corner = *crossings(&inner, &hem).first().ok_or(CollarError::NoFacing)?;
    let (down, along) = (divide_at(&inner, &[corner]), divide_at(&hem, &[corner]));
    let (Some(down), Some(along)) = (down.iter().find(|l| l.nodes.iter().any(|n| n.p.distance(there) < 1e-3)), along.last()) else {
        return Err(CollarError::NoFacing);
    };
    let turned = if first(down).is_some_and(|p| p.distance(corner) < SAME) { backwards(down) } else { down.clone() };
    let whole = joined(&[&turned, along]);
    let ends = run_through(&body.outline, &whole, corner).ok_or(CollarError::NoFacing)?;
    let mut part = faced(body, &ends, edge.stays, sewn)?;
    part.outline = rounded(part.outline, corner, set.get(F::HemRound) - width)?;
    Ok(part)
}

/// The upper edge of a collar cut on.
struct Edge {
    /// Where it meets the shoulder seam.
    top: Point,
    /// A place on it where it can be opened.
    at: Point,
    /// Its other end: where it runs into the front edge, or at the centre back.
    begins: Point,
    /// A place on the edge below, which stays when the collar is opened.
    stays: Point,
    /// The hem from the front edge on, before its corner is rounded.
    hem: Option<Line>,
}

/// The front goes on up from its neck into the collar.
fn front_edge(body: &mut Body, set: &Settings, reach: f64) -> Result<Edge, CollarError> {
    let a = body.shoulder_point();
    let along = a.to_vec2().normalize();
    let top = a + set.get(F::Height) * left(along);
    let (at, overlap) = (top - set.get(F::Top) * along, set.get(F::Overlap));
    let begins = Point::new(-overlap, set.get(F::Begin));
    let low = Point::new(-overlap, body.low_point().y);
    if begins.y > low.y - 1.0 {
        return Err(CollarError::NoRoom);
    }
    let mut curve = arc(begins, Vec2::new(0.0, -1.0), at, along);
    if curve.p2.x < begins.x {
        // That would pass the front edge. This one comes from it, and is as even as can be.
        let from = at - (at.x - begins.x) / along.x * along;
        curve = CubicBez::new(begins, begins.lerp(from, EVEN), from, at);
    }
    let edge = line([curve, straight(at, top), straight(top, a)]);
    body.rebuild(overlap, &edge, 2)?;
    body.round(a, reach)?;
    let hem = seams(&body.outline).into_iter().find(|s| s.end.distance(low) < SAME).map(|s| backwards(&seam_line(&body.outline, &s)));
    body.round(low, set.get(F::HemRound))?;
    Ok(Edge { top, at, begins, stays: begins + 0.01 * (low - begins), hem })
}

/// The back does so, too, `height` high at the shoulder.
fn back_edge(body: &mut Body, set: &Settings, height: f64, reach: f64) -> Result<(Body, Edge), CollarError> {
    let mut body = body.clone();
    let a = body.shoulder_point();
    let way = a.to_vec2().normalize();
    let top = a + height * left(way);
    let begins = Point::new(0.0, -(set.get(F::Height) + set.get(F::Higher)));
    let upper = line([arc(begins, Vec2::new(1.0, 0.0), top, way)]);
    let at = along(&upper, 0.5 * long(&upper)).ok_or(CollarError::NoRoom)?;
    let edge = line(upper.iter_segments().chain([straight(top, a)]));
    let stays = Point::new(0.0, 0.5 * body.low_point().y);
    body.rebuild(0.0, &edge, 0)?;
    body.round(a, reach)?;
    Ok((body, Edge { top, at, begins, stays, hem: None }))
}

/// The number of the seam that ends at `top` and runs through `at`.
fn seam_at(outline: &Line, top: Point, at: Point) -> Result<usize, CollarError> {
    let on = |s: &Seam| {
        let run = crate::measure::seam_line(outline, s);
        let ends = s.start.distance(top) < SAME || s.end.distance(top) < SAME;
        ends && run.nearest(at).is_some_and(|n| n.distance < 1e-3)
    };
    seams(outline).iter().position(on).ok_or(CollarError::NoFacing)
}
