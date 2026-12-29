//! Collars drawn on the front with the back laid on at the shoulder: their outer edge gets the length
//! it needs by itself, however broad they are and however far from the neck.
//!
//! The front's neck turns off the piece about its front end, by the stand once to the roll line and once
//! more to the seam, so the seam is as long as the neck. The back is laid on so that the seam goes on
//! smoothly and has the length of its neck, and so that its shoulder meets the front's where the collar
//! ends.

use kurbo::{Affine, CubicBez, Point, Vec2};

use super::curve::{arc, ends, first, joined, last, left, line, long, parted, ring, round, rounded, solve, straight, turned, way};
use super::neck::Body;
use super::{CollarError, Field as F, Half, Kind, Made, Mark, Part, Settings, Tick, What};
use crate::facing::part_with;
use crate::placket::facing_edge;
use crate::shape::{Line, Piece, backwards};

/// What the stand is higher at the centre back than at the shoulder (cm); on a very low one as much as
/// that is high at most.
const HIGHER: f64 = 0.5;
/// How far the back can be moved along the seam to give it its length (cm).
const SHIFT: (f64, f64) = (-4.0, 10.0);
const STEP: f64 = 0.5;
/// How nearly the seam has to get its length (cm).
const CLOSE: f64 = 1e-6;
/// How far the front edge of a sailor's collar bows (cm).
const BOW: f64 = 0.7;

/// What the stand is higher at the centre back.
pub(crate) fn higher(stand: f64) -> f64 {
    HIGHER * stand.min(1.0)
}

/// A neckline from `z` on the front edge to the neck's end `a`: straight first, then in a curve that runs
/// `hollow` beside the straight line there. Also how far it is straight.
pub(crate) fn neckline(z: Point, a: Point, shoulder: Vec2, hollow: f64) -> (Line, f64) {
    if hollow <= 0.0 {
        return (line([straight(z, a)]), z.distance(a));
    }
    let to = a + hollow * shoulder;
    let part = (0.8 - 0.08 * hollow).clamp(0.5, 0.8);
    let bend = z.lerp(to, part);
    (line([straight(z, bend), round(bend, z.lerp(to, 0.5 + 0.5 * part), a)]), z.distance(bend))
}

/// How a back is laid on.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Lay {
    pub stand: f64,
    pub front_stand: f64,
    /// From the roll line to the outer edge at the shoulder.
    pub wide: f64,
    /// How far the back's shoulder goes under the front's there.
    pub lap: f64,
    /// That is measured so far along the shoulder instead, where the collar reaches past it.
    pub at: Option<f64>,
}

impl Lay {
    pub fn of(set: &Settings) -> Self {
        Self {
            stand: set.get(F::Stand),
            front_stand: set.get(F::FrontStand),
            wide: set.get(F::Wide),
            lap: set.get(F::Lap) - set.get(F::Gap),
            at: (set.kind == Kind::Roof).then(|| set.get(F::Keep)),
        }
    }
}

/// The lines of a collar on the front. Both halves run from the front to the centre back.
pub(crate) struct Laid {
    /// The seam from its front end to the shoulder, and on to the centre back.
    pub sewn: [Line; 2],
    pub roll: Option<[Line; 2]>,
    /// By how much the neck was turned to the seam (radians).
    pub angle: f64,
    /// The collar's edge at the shoulder, and the way along the shoulder.
    edge: Point,
    shoulder: Vec2,
    /// Lays the back on.
    by: Affine,
    /// The centre back on the back itself: how high the roll line is above the neck.
    fold: f64,
}

/// Lay `back` on at the front end of the shoulder for a collar along `neck`, which runs from the front to
/// the neck's end at the shoulder.
pub(crate) fn lay(neck: &Line, shoulder: Vec2, back: &Body, m: &Lay) -> Result<Laid, CollarError> {
    let ((z, a), (start, _)) = first(neck).zip(last(neck)).zip(ends(neck)).ok_or(CollarError::NoRoom)?;
    let radius = z.distance(a);
    if m.stand > radius || m.wide <= 0.0 {
        return Err(CollarError::NoRoom);
    }
    let step = 2.0 * (m.stand / (2.0 * radius)).asin();
    // With a stand at the front end, too, there is less left to turn.
    let angle = 2.0 * step - 2.0 * m.front_stand / radius;
    let up = m.front_stand * left(start);
    let front = |k: f64| neck.turned(Affine::translate(k * up) * Affine::rotate_about(-0.5 * k * angle, z));
    let (sewn, folded) = (front(2.0), front(1.0));
    let (k1, a1) = last(&sewn).zip(last(&folded)).ok_or(CollarError::NoRoom)?;
    let off = left(shoulder);

    // The collar's edge on the shoulder, and the place the back's shoulder runs through.
    let v = a1 - a;
    let under = m.wide * m.wide - shoulder.cross(v).powi(2);
    let edge = a + (shoulder.dot(v) + under.max(0.0).sqrt()) * shoulder;
    let meets = m.at.map_or(edge, |far| a + far * shoulder) - m.lap * off;

    let flip = Affine::new([1.0, 0.0, 0.0, -1.0, 0.0, 0.0]);
    let ab = back.shoulder_point();
    let along = way(flip, back.along_shoulder()?);
    // On the back, the seam at the shoulder and at the centre, and the roll line there.
    let fold = m.stand + higher(m.stand);
    let (k, end) = (ab - Vec2::new(0.0, 2.0 * m.stand), Point::new(0.0, -2.0 * fold));
    let square = (flip * ab - flip * k).dot(left(along));
    let placed = |shift: f64| {
        let p = k1 + shift * off;
        let to = meets - p;
        let far = square / to.hypot();
        let line = to.atan2() + if far.abs() < 1.0 { far.asin() } else { f64::NAN };
        Affine::translate(p.to_vec2()) * Affine::rotate(line - along.atan2()) * Affine::translate(-(flip * k).to_vec2()) * flip
    };
    let front_way = ends(&sewn).ok_or(CollarError::NoRoom)?.1;
    let behind = |by: Affine| arc(k1, front_way, by * end, way(by, Vec2::new(-1.0, 0.0)));
    let own = backwards(&back.neck());
    let (by, sewn_back) = if m.stand > 0.0 {
        let whole = long(&own);
        let off = |s: f64| {
            let by = placed(s);
            if by.is_finite() { long(&line([behind(by)])) - whole } else { f64::INFINITY }
        };
        // The seam gets longer again where the back lies far over the front: the least of that counts.
        let steps = (0..=((SHIFT.1 - SHIFT.0) / STEP) as usize).map(|k| SHIFT.1 - k as f64 * STEP);
        let near = steps.into_iter().find(|s| off(*s) <= 0.0).ok_or(CollarError::NoBack)?;
        let shift = solve((near, near + STEP), off).filter(|s| off(*s).abs() < CLOSE).ok_or(CollarError::NoBack)?;
        (placed(shift), line([behind(placed(shift))]))
    } else {
        (placed(0.0), own.turned(placed(0.0)))
    };
    if !by.is_finite() {
        return Err(CollarError::NoBack);
    }
    let folded_way = ends(&folded).ok_or(CollarError::NoRoom)?.1;
    let roll_back = line([arc(a1, folded_way, by * Point::new(0.0, -fold), way(by, Vec2::new(-1.0, 0.0)))]);
    let roll = (m.stand > 0.0).then_some([folded, roll_back]);
    Ok(Laid { sewn: [sewn, sewn_back], roll, angle, edge, shoulder, by, fold })
}

impl Laid {
    /// The whole seam from the centre back to the front end.
    pub fn seam(&self) -> Line {
        backwards(&joined(&[&self.sewn[0], &self.sewn[1]]))
    }

    pub fn whole_roll(&self) -> Option<Line> {
        self.roll.as_ref().map(|[a, b]| joined(&[a, b]))
    }

    /// The outer edge at the centre back, `fall` from the roll line.
    pub fn top(&self, fall: f64) -> Point {
        self.by * Point::new(0.0, fall - self.fold)
    }

    /// The outer edge from the front corner `tip` over the shoulder to the centre back.
    pub fn outer(&self, tip: Point, fall: f64, more: f64) -> Line {
        let (q, top) = (self.edge + more * self.shoulder, self.top(fall + more));
        let along = through_way(tip, q, top);
        line([easy(tip, q, along), arc(q, along, top, way(self.by, Vec2::new(-1.0, 0.0)))])
    }

    /// The same with a corner behind, `wide` off the centre back.
    fn plate(&self, tip: Point, fall: f64, wide: f64, more: f64) -> Line {
        let (q, top) = (self.edge + more * self.shoulder, self.top(fall + more));
        let corner = self.by * Point::new(wide + more, fall + more - self.fold);
        let along = through_way(tip, q, corner);
        let back = easy(corner, q, -along);
        line([easy(tip, q, along), CubicBez::new(back.p3, back.p2, back.p1, back.p0), straight(corner, top)])
    }
}

/// The way through `b` from `a` to `c`: nearer to that of the shorter side.
pub(crate) fn through_way(a: Point, b: Point, c: Point) -> Vec2 {
    let (u, v) = (b - a, c - b);
    (v.hypot() * u.normalize() + u.hypot() * v.normalize()).normalize()
}

/// The curve from `a` that comes to `b` along `v`, and leaves as it likes.
pub(crate) fn easy(a: Point, b: Point, v: Vec2) -> CubicBez {
    let near = b - a.distance(b) / 3.0 * v;
    CubicBez::new(a, a.lerp(near, 0.5), near, b)
}

/// Is the front opened in a deep neckline for it?
fn is_deep(kind: Kind) -> bool {
    matches!(kind, Kind::LongPoint | Kind::Sailor)
}

pub(crate) fn laid(front: Half<'_>, back: Half<'_>, set: &Settings) -> Result<Made, CollarError> {
    let (mut body, mut behind) = (Body::new(front, set.get(F::Past))?, Body::new(back, 0.0)?);
    let wider = |b: &Body| -> Result<f64, CollarError> {
        Ok(if set.kind == Kind::Roof { b.shoulder_length()? - set.get(F::Keep) } else { set.get(F::Wider) })
    };
    let (front_wider, back_wider) = (wider(&body)?, wider(&behind)?);
    if front_wider < 0.0 || back_wider < 0.0 {
        return Err(CollarError::ShortShoulder);
    }
    body.deepen(front_wider, set.get(F::LowerFront))?;
    behind.deepen(back_wider, set.get(F::LowerBack))?;
    let (a, shoulder) = (body.shoulder_point(), body.along_shoulder()?);
    let z = Point::new(0.0, set.get(F::Begin));
    let neck = if is_deep(set.kind) { neckline(z, a, shoulder, set.get(F::Hollow)).0 } else { body.neck() };
    let laid = lay(&neck, shoulder, &behind, &Lay::of(set))?;

    let mut parts = vec![];
    for (what, more) in set.layers() {
        parts.push(part(what, &laid, set, first(&neck).unwrap_or_default(), more)?.turned(body.frame));
    }
    if is_deep(set.kind) {
        let there = body.on_shoulder(set.get(F::FacingShoulder))?;
        let overlap = set.get(F::Overlap);
        let edge = z - Vec2::new(overlap, 0.0);
        let whole = if overlap > 0.0 { joined(&[&line([straight(edge, z)]), &neck]) } else { neck.clone() };
        body.rebuild(overlap, &whole, 0)?;
        if set.has(Tick::Facing) {
            parts.push(front_facing(&body, edge, there, set, &neck)?.turned(body.frame));
        }
    }
    let necks = [long(&neck), long(&behind.neck())];
    let (new_front, new_back) = (body.changed(front, &neck), behind.changed(back, &behind.neck()));
    Ok(Made { parts, front: body.is_changed().then_some(new_front), back: behind.is_changed().then_some(new_back), necks })
}

/// One layer of the collar, `more` larger at its outer edges.
fn part(what: What, laid: &Laid, set: &Settings, z: Point, more: f64) -> Result<Part, CollarError> {
    let sewn = laid.seam();
    let (back, end) = first(&sewn).zip(last(&sewn)).ok_or(CollarError::NoRoom)?;
    let (fall, across, drop) = (set.get(F::Fall), set.get(F::Across), set.get(F::Drop));
    let plain = z + Vec2::new(across, drop);
    let top = laid.top(fall + more);
    let mut part = match set.kind {
        Kind::Trim => {
            let (tip, cut) = (plain + Vec2::new(more, more), set.get(F::Chamfer));
            let low = Point::new(z.x, tip.y);
            let front = Line::polyline([end, low - Vec2::new(0.0, cut), low + Vec2::new(cut, 0.0), tip]);
            let outline = ring(&[&sewn, &front, &laid.plate(tip, fall, set.get(F::BackWidth), more)]);
            // It opens behind: the fold is at the centre front.
            let mut part = Part::new(what, outline, sewn);
            part.centre = Some(Line::polyline([end, low - Vec2::new(0.0, cut)]));
            part.fold = true;
            part.notches.push((Mark::CentreBack, back));
            part
        }
        Kind::Sailor => {
            let tip = plain + Vec2::new(more, more);
            let middle = end.midpoint(tip) + BOW * left((tip - end).normalize());
            let front = line([crate::shape::bowed(&straight(end, tip), 0.5, middle)]);
            let outline = ring(&[&sewn, &front, &laid.plate(tip, fall, set.get(F::BackWidth), more)]);
            Part::new(what, outline, sewn).centred(back, top)
        }
        _ => {
            let tip = plain + more * (plain - end).normalize();
            let outline = ring(&[&sewn, &line([straight(end, tip)]), &laid.outer(tip, fall, more)]);
            Part::new(what, rounded(outline, tip, set.get(F::Round))?, sewn).centred(back, top)
        }
    };
    part.roll = laid.whole_roll();
    part.notches.push((Mark::Shoulder, last(&laid.sewn[0]).ok_or(CollarError::NoRoom)?));
    part.notches.push((Mark::CentreFront, end));
    Ok(part)
}

/// The facing of the front as `body` is now: along the front edge, which goes straight down from `begins`,
/// and up to the place `there` on the shoulder. `sewn` is the front's seam that takes the collar.
pub(crate) fn front_facing(body: &Body, begins: Point, there: Point, set: &Settings, sewn: &Line) -> Result<Part, CollarError> {
    let edge = inner_edge(body, there, body.low_point().y, set.get(F::FacingWidth))?;
    faced(body, &edge, begins.midpoint(body.low_point()), sewn)
}

/// The inner edge of a front's facing, from the place `there` on the shoulder down to the hem at `low`.
pub(crate) fn inner_edge(body: &Body, there: Point, low: f64, width: f64) -> Result<Line, CollarError> {
    let down = Vec2::new(0.0, 1.0);
    let edge = facing_edge(&body.outline, (Point::ZERO, down, low), Vec2::new(-1.0, 0.0), width, Some(there));
    edge.filter(|e| e.nodes.iter().any(|n| n.p.distance(there) < 1e-3)).ok_or(CollarError::NoFacing)
}

/// The part of the front beside `edge` that has the place `on` at its own edge.
pub(crate) fn faced(body: &Body, edge: &Line, on: Point, sewn: &Line) -> Result<Part, CollarError> {
    let whole = Piece { outline: body.outline.clone(), inner: vec![] };
    let made = part_with(&whole, edge, on)?;
    let mut part = Part::new(What::FrontFacing, made.piece.outline, sewn.clone());
    part.notches.push((Mark::Shoulder, last(sewn).ok_or(CollarError::NoFacing)?));
    Ok(part)
}

/// The way of the roll line between the neck, which leaves along `start`, and the seam it was turned to.
pub(crate) fn roll_way(start: Vec2, angle: f64) -> Vec2 {
    turned(start, -0.5 * angle.to_degrees())
}

/// The part of a line behind the place `cm` along it.
pub(crate) fn behind(of: &Line, cm: f64) -> Result<Line, CollarError> {
    parted(of, cm).map(|[_, b]| b).ok_or(CollarError::NoRoom)
}
