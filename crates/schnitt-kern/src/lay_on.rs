//! Laying one piece on another: a point on a point, then turned until a second place lies where it
//! should, or seam to seam. What overlaps can be told, and two pieces laid together can become one.
//!
//! On this the sleeves are built that are drawn from front, back and sleeve laid together: see [`sleeve`].

use kurbo::{Affine, ParamCurve, Point, Vec2};

use crate::cut::{EVENED, place};
use crate::overlap::{flat, meet, winding};
use crate::shape::{Line, Piece, SAME, backwards};

mod bat;
mod bust;
mod drawn;
mod gusset;
mod half;
mod hole;
mod joined;
mod kimono;
mod kind;
mod loose;
mod made;
mod parts;
mod pleated;
mod raglan;
pub(crate) mod run;
mod side;
mod small;
mod square;
mod whole;
mod yokes;

pub use hole::{Edges, Reshape, reshape};
pub use kind::{Key, Kind, Measure, Measures, Unit};
pub use made::{Joint, Made, Note, Part, Role, Sewn};
pub use side::{Body, Sleeve, SleeveHalf, WholeSleeve};

/// How far along the hem of a sleeve its middle is. A dart in it counts as closed.
pub(crate) fn hem_middle(hem: &Line) -> f64 {
    side::half_of(hem)
}

/// Into how many steps a segment is divided to look for places on it.
const STEPS: usize = 32;
/// How far beside an edge is looked at what lies there (cm).
const BESIDE: f64 = 0.01;

/// How far seams that are joined may lie beside each other (cm).
const ON_SEAM: f64 = 0.5;

/// Why pieces can't be laid together.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LayError {
    #[error("The piece has no closed outline")]
    NoOutline,
    #[error("This point is not on the edge of the piece")]
    OffEdge,
    #[error("The two points lie on each other")]
    SamePoint,
    #[error("The piece cannot be turned so that it gets there")]
    OutOfReach,
    #[error("The seams do not lie on each other")]
    Apart,
}

/// A point of the piece that moves, and the one it is laid on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor {
    pub from: Point,
    pub to: Point,
    /// How far it stays away from `to` in direction `way` (cm); less than 0 overlaps.
    pub gap: f64,
    pub way: Vec2,
}

impl Anchor {
    pub fn new(from: Point, to: Point) -> Self {
        Self { from, to, gap: 0.0, way: Vec2::ZERO }
    }

    /// Where the point lies in the end.
    pub fn rests(&self) -> Point {
        if self.way.hypot() < SAME { self.to } else { self.to + self.way.normalize() * self.gap }
    }
}

/// How far the piece turns around the point it was laid by.
#[derive(Clone, Debug, PartialEq)]
pub enum Turn {
    /// Degrees, from x to y.
    Degrees(f64),
    /// Until `point` of the piece lies on `on`, or in line with it when it is farther away or nearer.
    ToPoint { point: Point, on: Point },
    /// Until `point` of the piece lies on a line.
    ToLine { point: Point, on: Line },
    /// Until `point` of the piece lies on a circle.
    ToArc { point: Point, centre: Point, radius: f64 },
    /// Until `line` of the piece runs through a place.
    Through { line: Line, place: Point },
}

/// How a piece moves to where it was laid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Laid {
    pub by: Affine,
    /// The turn (radians, from x to y).
    pub turned: f64,
    /// How far the second place is from where it should be (cm): only [`Turn::ToPoint`] leaves any.
    pub off: f64,
    /// The piece was turned over.
    pub mirrored: bool,
}

/// The motion that lays a piece by `anchor` and turns it by `turn`. Of several ways to turn it, the
/// smallest turn is taken.
pub fn lay(anchor: &Anchor, turn: &Turn) -> Result<Laid, LayError> {
    let (from, to) = (anchor.from, anchor.rests());
    let made = |angle: f64, off: f64| {
        let by = Affine::translate(to - from) * Affine::rotate_about(angle, from);
        Laid { by, turned: angle, off, mirrored: false }
    };
    // The turns that bring a place of the piece onto one that is as far away.
    let between = |p: Point, q: Point| {
        let (a, b) = (p - from, q - to);
        a.cross(b).atan2(a.dot(b))
    };
    let nearest = |all: Vec<f64>| all.into_iter().min_by(|a, b| a.abs().total_cmp(&b.abs())).map(|a| made(a, 0.0)).ok_or(LayError::OutOfReach);
    let laid = match turn {
        Turn::Degrees(d) => Ok(made(d.to_radians(), 0.0)),
        Turn::ToPoint { point, on } => {
            let (a, b) = (point.distance(from), on.distance(to));
            if a < SAME || b < SAME { Err(LayError::SamePoint) } else { Ok(made(between(*point, *on), a - b)) }
        }
        Turn::ToLine { point, on } => nearest(at_distance(on, to, point.distance(from)).into_iter().map(|q| between(*point, q)).collect()),
        Turn::ToArc { point, centre, radius } => {
            let places = circles(to, point.distance(from), *centre, *radius).ok_or(LayError::OutOfReach)?;
            nearest(places.into_iter().map(|q| between(*point, q)).collect())
        }
        Turn::Through { line, place } => nearest(at_distance(line, from, place.distance(to)).into_iter().map(|p| between(p, *place)).collect()),
    }?;
    if laid.by.is_finite() { Ok(laid) } else { Err(LayError::OutOfReach) }
}

/// The places of `line` that are `radius` away from `centre`.
pub(crate) fn at_distance(line: &Line, centre: Point, radius: f64) -> Vec<Point> {
    let mut out: Vec<Point> = vec![];
    for s in line.iter_segments() {
        let far = |t: f64| s.eval(t).distance(centre) - radius;
        let at = |k: usize| k as f64 / STEPS as f64;
        for k in 0..STEPS {
            let (mut a, mut b) = (at(k), at(k + 1));
            let (da, db) = (far(a), far(b));
            if da.abs() < 1e-9 {
                out.push(s.eval(a));
            } else if da * db < 0.0 {
                for _ in 0..60 {
                    let m = 0.5 * (a + b);
                    if far(m) * da > 0.0 { a = m } else { b = m }
                }
                out.push(s.eval(0.5 * (a + b)));
            }
        }
        if far(1.0).abs() < 1e-9 {
            out.push(s.p3);
        }
    }
    out
}

/// Where the circles around `a` and `b` meet: first the place to the right of the way from `a` to `b`
/// as the page is seen.
pub(crate) fn circles(a: Point, ra: f64, b: Point, rb: f64) -> Option<[Point; 2]> {
    let v = b - a;
    let d = v.hypot();
    if d < SAME {
        return None;
    }
    let along = (d * d + ra * ra - rb * rb) / (2.0 * d);
    let rest = ra * ra - along * along;
    if rest.is_nan() || rest < -1e-9 {
        return None;
    }
    let (u, side) = (v / d, Vec2::new(-v.y, v.x) / d * rest.max(0.0).sqrt());
    Some([a + u * along + side, a + u * along - side])
}

/// A seam of a piece: from one of its ends to the other, the shorter way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ends {
    pub start: Point,
    pub end: Point,
}

/// The motion that lays the seam `seam` of `piece` along `on` of the piece `fixed`: start to start, the
/// ends in line. The pieces lie on either side of the seam then, which turns the one that moves over if
/// need be. A `gap` keeps them apart, less than 0 overlaps them (cm).
pub fn lay_seam(fixed: &Piece, on: Ends, piece: &Piece, seam: Ends, gap: f64) -> Result<Laid, LayError> {
    let run = seam_of(&fixed.outline, on)?.0;
    let own = seam_of(&piece.outline, seam)?.0;
    // Both outlines the same way round: on neighbours the common seam runs in opposite directions.
    let way = |l: &Line, forwards: bool| (l.signed_area() > 0.0) == forwards;
    let (a, b) = (way(&fixed.outline, run), way(&piece.outline, own));
    let mirrored = a == b;
    let along = on.end - on.start;
    let chord = seam.end - seam.start;
    if along.hypot() < SAME || chord.hypot() < SAME {
        return Err(LayError::SamePoint);
    }
    // Out of the fixed piece, square to the seam.
    let square = Vec2::new(along.y, -along.x) / along.hypot() * if a { 1.0 } else { -1.0 };
    let over = if mirrored { Affine::reflect(seam.start, chord) } else { Affine::IDENTITY };
    let anchor = Anchor { from: seam.start, to: on.start, gap, way: square };
    let to = on.end + square * gap;
    let laid = lay(&anchor, &Turn::ToPoint { point: seam.end, on: to })?;
    Ok(Laid { by: laid.by * over, mirrored, ..laid })
}

/// The points of `outline` from one end of a seam to the other the shorter way, and whether that is in
/// the outline's own direction.
fn seam_of(outline: &Line, seam: Ends) -> Result<(bool, Line), LayError> {
    let mut line = outline.clone();
    if !line.closed || line.segments() < 2 {
        return Err(LayError::NoOutline);
    }
    let mut put = |p: Point| {
        let i = place(&mut line, p, crate::points::ON_LINE).ok_or(LayError::OffEdge)?;
        line.nodes.get(i).map(|n| n.p).ok_or(LayError::OffEdge)
    };
    let (a, b) = (put(seam.start)?, put(seam.end)?);
    let at = |p: Point| line.nodes.iter().position(|n| n.p.distance(p) < SAME).ok_or(LayError::OffEdge);
    let (i, k) = (at(a)?, at(b)?);
    if i == k {
        return Err(LayError::SamePoint);
    }
    let ahead = run::between(&line, i, k);
    let back = run::between(&line, k, i);
    Ok(if run::long(&ahead) <= run::long(&back) { (true, ahead) } else { (false, backwards(&back)) })
}

/// Where two outlines lie on each other.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Overlap {
    /// The stretches that bound what is covered twice, each as a row of points.
    pub edges: Vec<Vec<Point>>,
    pub area: f64,
}

/// What two closed lines cover together. Edges that only touch each other don't overlap.
pub fn overlap(a: &Line, b: &Line) -> Overlap {
    let straight = |l: &Line| if l.signed_area() < 0.0 { flat(&backwards(l)) } else { flat(l) };
    let (a, b) = (straight(a), straight(b));
    let mut out = Overlap::default();
    if a.len() < 3 || b.len() < 3 {
        return out;
    }
    let within = |r: &[Point], p: Point| winding(r, p) != 0;
    let edges = |r: &[Point]| r.iter().copied().zip(r.iter().copied().cycle().skip(1)).collect::<Vec<_>>();
    let (ea, eb) = (edges(&a), edges(&b));
    for (own, other, round, first) in [(&ea, &eb, &b, true), (&eb, &ea, &a, false)] {
        for (p, q) in own {
            let mut at: Vec<f64> = other.iter().filter_map(|e| meet((*p, *q), *e).map(|m| m.0)).chain([0.0, 1.0]).collect();
            at.sort_by(f64::total_cmp);
            for (s, t) in at.iter().zip(at.iter().skip(1)) {
                let (u, v) = (p.lerp(*q, *s), p.lerp(*q, *t));
                let along = v - u;
                if along.hypot() < 1e-7 {
                    continue;
                }
                let square = Vec2::new(-along.y, along.x) * (BESIDE / along.hypot());
                // Where both edges are the same, the first one counts.
                let middle = u.midpoint(v);
                if within(round, middle + square) && (first || within(round, middle - square)) {
                    match out.edges.last_mut().filter(|l| l.last().is_some_and(|e| e.distance(u) < 1e-7)) {
                        Some(l) => l.push(v),
                        None => out.edges.push(vec![u, v]),
                    }
                }
            }
        }
    }
    out.area = common(&ea, &eb);
    out
}

/// The area inside both of two outlines, given by their edges: strip by strip between the heights where an
/// edge ends or two of them cross, so that every strip is made of trapezoids.
fn common(a: &[(Point, Point)], b: &[(Point, Point)]) -> f64 {
    let mut heights: Vec<f64> = a.iter().chain(b).map(|e| e.0.y).collect();
    heights.extend(a.iter().flat_map(|e| b.iter().filter_map(|f| meet(*e, *f).map(|m| e.0.lerp(e.1, m.0).y))));
    heights.sort_by(f64::total_cmp);
    let mut area = 0.0;
    for (top, low) in heights.iter().zip(heights.iter().skip(1)) {
        let y = 0.5 * (top + low);
        if low - top < 1e-12 {
            continue;
        }
        // Where the outlines cross this height: the first one counts 1, the second one 2.
        let across = |edges: &[(Point, Point)], own: usize| {
            let on = edges.iter().filter(|(p, q)| (p.y < y) != (q.y < y));
            on.map(|(p, q)| (p.x + (q.x - p.x) * (y - p.y) / (q.y - p.y), own, if p.y < q.y { 1 } else { -1 })).collect::<Vec<_>>()
        };
        let mut all = across(a, 0);
        all.extend(across(b, 1));
        all.sort_by(|p, q| p.0.total_cmp(&q.0));
        let mut round = [0i32; 2];
        let mut from = None;
        for (x, own, way) in all {
            round.iter_mut().skip(own).take(1).for_each(|r| *r += way);
            let inside = round.iter().all(|r| *r != 0);
            match (from, inside) {
                (None, true) => from = Some(x),
                (Some(start), false) => {
                    area += (x - start) * (low - top);
                    from = None;
                }
                _ => {}
            }
        }
    }
    area
}

/// Two pieces that lie seam to seam made one: the common seam falls away, and everything drawn on both
/// stays. Ends of the seams that are no farther apart than [`EVENED`] meet halfway; between others the
/// edge has a step.
pub fn join(a: &Piece, on: Ends, b: &Piece, seam: Ends) -> Result<Piece, LayError> {
    let edge = |piece: &Piece, s: Ends| {
        let (forwards, _) = seam_of(&piece.outline, s)?;
        // The rest of the outline, from the seam's end to its start.
        let line = if forwards { piece.outline.clone() } else { backwards(&piece.outline) };
        let mut line = line;
        let mut at = |p: Point| {
            let i = place(&mut line, p, crate::points::ON_LINE).ok_or(LayError::OffEdge)?;
            line.nodes.get(i).map(|n| n.p).ok_or(LayError::OffEdge)
        };
        let (start, end) = (at(s.start)?, at(s.end)?);
        let find = |p: Point| line.nodes.iter().position(|n| n.p.distance(p) < SAME).ok_or(LayError::OffEdge);
        Ok::<_, LayError>(run::between(&line, find(end)?, find(start)?))
    };
    let first = edge(a, on)?;
    let second = backwards(&edge(b, seam)?);
    let (Some(f0), Some(f1)) = (run::ends(&first), run::ends(&second)) else { return Err(LayError::NoOutline) };
    // Along the first piece from the seam's end to its start, and along the second one back.
    let differ = (on.start.distance(on.end) - seam.start.distance(seam.end)).abs();
    if f0.1.distance(f1.0) > differ + ON_SEAM || f1.1.distance(f0.0) > differ + ON_SEAM {
        return Err(LayError::Apart);
    }
    // Ends that are farther apart than the evening goes keep an edge between them.
    let step = |a: Point, b: Point| (a.distance(b) > EVENED).then(|| run::straight(a, b));
    let steps = [step(f0.1, f1.0), step(f1.1, f0.0)];
    let mut all = vec![&first];
    all.extend(&steps[0]);
    all.push(&second);
    all.extend(&steps[1]);
    let outline = run::close(&all).without_doubles();
    Ok(Piece { outline, inner: a.inner.iter().chain(&b.inner).cloned().collect() })
}

/// Lay `b` on `a` seam to seam and make them one, as yokes of front and back are.
pub fn together(a: &Piece, on: Ends, b: &Piece, seam: Ends) -> Result<(Piece, Laid), LayError> {
    let laid = lay_seam(a, on, b, seam, 0.0)?;
    let moved = Piece { outline: b.outline.turned(laid.by), inner: b.inner.iter().map(|l| l.turned(laid.by)).collect() };
    let seam = Ends { start: laid.by * seam.start, end: laid.by * seam.end };
    Ok((join(a, on, &moved, seam)?, laid))
}

/// Why there is no such sleeve.
#[derive(Clone, Copy, Debug, PartialEq, thiserror::Error)]
pub enum SleeveError {
    #[error("The marked points do not lie on the edge of the piece in this order: neck, shoulder, notch, underarm, hem")]
    BodyMarks,
    #[error("The marked points do not lie on the edge of the sleeve in this order: top, hem, underarm, notch")]
    SleeveMarks,
    #[error("A dart is in the way: move it away from the shoulder, the armhole and the new seam first")]
    DartInTheWay,
    #[error("This sleeve is drawn from a sleeve: choose one, too")]
    NoSleeve,
    #[error("This sleeve is laid on a front and a back: choose them, too")]
    NoBody,
    #[error("This sleeve is drawn from one that is not divided along the upper arm")]
    Divided,
    #[error("The sleeve does not reach the armhole with these measures")]
    OutOfReach,
    #[error("The sleeve and the piece overlap at the gusset: make it longer, open the armhole or push the sleeve in at the shoulder")]
    Overlaps,
    #[error("The front and the back cannot be made equally long with these measures")]
    Unequal,
    #[error("There is no room for these measures on the piece")]
    NoRoom,
    #[error("The armhole cannot be opened by this much: the dart is too small")]
    SmallDart,
    #[error(transparent)]
    Lay(#[from] LayError),
}

/// Lay `sleeve` on `front` and `back` and draw the sleeve that `m` says. Which of them a form needs, its
/// [`Kind`] tells.
pub fn sleeve(front: &Body, back: &Body, sleeve: Option<&Sleeve>, m: &Measures) -> Result<Made, SleeveError> {
    let arm = || sleeve.ok_or(SleeveError::NoSleeve);
    match m.kind {
        Kind::Raglan
        | Kind::LooseRaglan
        | Kind::HalfRaglan
        | Kind::YokeSleeve
        | Kind::Princess
        | Kind::CrossSeam
        | Kind::PointedYoke
        | Kind::RoundYoke
        | Kind::RaglanToCentre
        | Kind::PleatRaglan
        | Kind::FloatingYoke => raglan::raglan(front, back, arm()?, m),
        Kind::Kite | Kind::Underarm | Kind::SidePanel | Kind::SeamToCorner | Kind::SquareKimono => kimono::kimono(front, back, arm()?, m),
        Kind::HalfKimono => half::half([front, back], arm()?, m),
        Kind::LooseYoke | Kind::LooseInside | Kind::LooseOutside | Kind::Square | Kind::LooseYokes => loose::loose(front, back, arm()?, m),
        Kind::Bat | Kind::WideBat | Kind::DeepBat | Kind::BatRaglan | Kind::SquareBat => bat::bat(front, back, arm()?, m),
        Kind::DrawnBat | Kind::BustBat | Kind::FoldBat => drawn::drawn(front, back, m),
        Kind::Tulip | Kind::Cuff => match arm()? {
            Sleeve::Whole(whole) => alone(whole, m),
            Sleeve::Halves(_) => Err(SleeveError::Divided),
        },
    }
}

/// Draw a sleeve that needs neither front nor back.
pub fn alone(sleeve: &WholeSleeve, m: &Measures) -> Result<Made, SleeveError> {
    if m.kind.needs_body() { Err(SleeveError::NoBody) } else { small::small(sleeve, m) }
}
