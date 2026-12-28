//! Hoods: two halves with a seam over the head, or two sides with a strip between them.

use kurbo::{CubicBez, Point, Vec2};

use super::curve::{along, arc, ends, first, last, left, line, long, parallel, parted, ring, solve, straight, through, turned};
use super::laid::easy;
use super::neck::{Necks, necks};
use super::{CollarError, Field as F, Half, Kind, Made, Mark, Part, Settings, What};
use crate::facing::{part_with, run_through};
use crate::shape::{Line, Piece, bowed};

/// What the neck is drawn shorter on either side before it is bent (cm).
const LESS: f64 = 0.3;
/// How much lower the front edge begins above the face, and how much higher the strip is at its centre (cm).
const LOWER: f64 = 0.3;
/// The strip lies this far beside the hood's side (cm).
const APART: f64 = 5.0;
/// Lines are drawn on by this to reach the edges beside (cm).
const BEYOND: f64 = 10.0;

/// Half a hood. The place above the shoulder is at the origin, the face to the left.
struct Hood {
    /// From the front to the centre back.
    neck: Line,
    /// From there over the head to the front edge, and that down to the neck.
    centre: Line,
    front: Line,
}

impl Hood {
    fn new(neck: &Necks, set: &Settings) -> Result<Self, CollarError> {
        let of = |scale: f64| {
            let (e, d) = (Point::new(-scale * (neck.front - LESS), set.get(F::Drop)), Point::new(scale * (neck.back - LESS), -set.get(F::Raise)));
            let x = e.lerp(d, 1.0 / 3.0);
            let up = left((d - e).normalize());
            let back = through(x, x.midpoint(d) + set.get(F::BackBow) * up, d, (Vec2::new(1.0, 0.0), 0.5));
            line([through(e, e.midpoint(x) - set.get(F::Bow) * up, x, (back.p1 - x, 1.0 / 3.0)), back])
        };
        let whole = neck.front + neck.back;
        let seam = of(solve((0.5, 1.5), |s| long(&of(s)) - whole).ok_or(CollarError::NoLength)?);
        let (Some(e), Some(d)) = (first(&seam), last(&seam)) else { return Err(CollarError::NoRoom) };
        let (high, wide, off) = (set.get(F::HoodHeight), 0.25 * set.get(F::Girth), set.get(F::Corner) / 2f64.sqrt());
        let o = Point::new(wide, 0.5 * (d.y - high) - set.get(F::Up));
        let (p, f, q) = (Point::new(wide - off, off - high), Point::new(0.0, -high), Point::new(-wide, LOWER - high));
        if p.y > o.y - 0.5 || p.x < 0.5 || d.x > wide + 3.0 || e.x > -1.0 {
            return Err(CollarError::NoRoom);
        }
        let (rises, level) = (Vec2::new(0.0, -1.0), Vec2::new(-1.0, 0.0));
        // Through that place it runs between the ways an arc from either side would have there.
        let (below, above) = (o - p, p - f);
        let from_below = 2.0 * below.x.atan2(below.y);
        let from_above = 0.5 * std::f64::consts::PI - 2.0 * above.y.atan2(above.x);
        let turns = turned(rises, -(0.6 * from_below + 0.4 * from_above).to_degrees());
        let lower = o - 0.45 * (d.y - o.y) * rises;
        let to_front = f + wide / 3.0 * level;
        let centre = line([
            CubicBez::new(d, d.lerp(lower, 0.4), lower, o),
            arc(o, rises, p, turns),
            arc(p, turns, f, level),
            CubicBez::new(f, to_front, q.lerp(to_front, 0.5), q),
        ]);
        let inward = left((e - q).normalize());
        let front = line([bowed(&straight(q, e), 0.5, q.midpoint(e) + set.get(F::Hollow) * inward)]);
        Ok(Self { neck: seam, centre, front })
    }

    fn outline(&self) -> Line {
        ring(&[&self.neck, &self.centre, &self.front])
    }
}

pub(super) fn hood(front: Half<'_>, back: Half<'_>, set: &Settings) -> Result<Made, CollarError> {
    let neck = necks(front, back, set)?;
    let half = Hood::new(&neck, set)?;
    let shoulder = along(&half.neck, neck.front).ok_or(CollarError::NoRoom)?;
    let parts = if set.kind == Kind::HoodThree {
        three(&half, shoulder, set)?
    } else {
        let mut part = Part::new(What::Hood, half.outline(), crate::shape::backwards(&half.neck));
        part.joins = Some(half.centre.clone());
        part.notches = vec![(Mark::Shoulder, shoulder), (Mark::CentreBack, last(&half.neck).unwrap_or_default())];
        vec![part]
    };
    let [front, back] = neck.changed;
    Ok(Made { parts, front, back, necks: [neck.front, neck.back] })
}

/// The hood's side, cut off beside its centre seam, and half of the strip that goes in there.
fn three(half: &Hood, shoulder: Point, set: &Settings) -> Result<Vec<Part>, CollarError> {
    let whole = Piece { outline: half.outline(), inner: vec![] };
    let beside = parallel(&half.centre, set.get(F::Strip)).ok_or(CollarError::NoRoom)?;
    let (Some((a, b)), Some(start), Some(end)) = (ends(&beside), first(&beside), last(&beside)) else { return Err(CollarError::NoRoom) };
    let reaches = line([straight(start - BEYOND * a, start)].into_iter().chain(beside.iter_segments()).chain([straight(end, end + BEYOND * b)]));
    let middle = along(&beside, 0.5 * long(&beside)).ok_or(CollarError::NoRoom)?;
    let cut = run_through(&whole.outline, &reaches, middle).ok_or(CollarError::NoRoom)?;

    // Its lower two fifths swing out to the back, so that the strip gets narrower at the neck.
    let [_, upper] = parted(&cut, 0.4 * long(&cut)).ok_or(CollarError::NoRoom)?;
    let (low, bend) = first(&cut).zip(first(&upper)).ok_or(CollarError::NoRoom)?;
    let far = {
        let on = half.neck.nearest(low).ok_or(CollarError::NoRoom)?;
        (0..on.seg).map(|i| crate::measure::segment_length(&half.neck, i)).sum::<f64>() + half.neck.into_segment(&on) + set.get(F::StripIn)
    };
    let neck = long(&half.neck);
    if far > neck - 0.5 {
        return Err(CollarError::NoRoom);
    }
    let foot = along(&half.neck, far).ok_or(CollarError::NoRoom)?;
    let seam = line([easy(foot, bend, ends(&upper).ok_or(CollarError::NoRoom)?.0)].into_iter().chain(upper.iter_segments()));
    let made = part_with(&whole, &seam, half.front.nodes.last().map(|n| n.p).unwrap_or_default())?;
    let [sewn, _] = parted(&half.neck, far).ok_or(CollarError::NoRoom)?;
    let mut side = Part::new(What::HoodSide, made.piece.outline, crate::shape::backwards(&sewn));
    if along(&half.neck, far).is_some_and(|p| p.x > shoulder.x) {
        side.notches.push((Mark::Shoulder, shoulder));
    }

    // The strip is as long as that seam, and takes what is missing of the neck and of the front edge.
    let top = last(&seam).ok_or(CollarError::NoRoom)?;
    let (tall, narrow) = (long(&seam), neck - far);
    let upper = half.front.nearest(top).map_or(0.0, |on| half.front.into_segment(&on));
    let shift = Vec2::new(first(&half.centre).map_or(0.0, |p| p.x.max(0.25 * set.get(F::Girth))) + APART, top.y);
    let mut strip = strip(tall, upper, narrow)?.turned(kurbo::Affine::translate(shift));
    let seam = crate::shape::backwards(&seam);
    for (part, seam) in [(&mut side, seam), (&mut strip.0, strip.1)] {
        for k in 1..=3 {
            part.notches.push((Mark::Match, along(&seam, 0.2 * f64::from(k) * tall).ok_or(CollarError::NoRoom)?));
        }
        part.joins = Some(seam);
    }
    Ok(vec![side, strip.0])
}

/// The half strip with its seam to the hood's side.
struct Strip(Part, Line);

impl Strip {
    fn turned(self, by: kurbo::Affine) -> Self {
        Self(self.0.turned(by), self.1.turned(by))
    }
}

/// Half of a strip `tall` long at its seam, `top` wide above and `low` at the neck.
fn strip(tall: f64, top: f64, low: f64) -> Result<Strip, CollarError> {
    let down = Vec2::new(0.0, 1.0);
    let neck = |w: f64, y: f64| line([easy(Point::new(top - w, y), Point::new(top, y - LOWER), Vec2::new(1.0, 0.0))]);
    let wide = solve((0.0, low + 0.1), |w| long(&neck(w, 0.0)) - low).ok_or(CollarError::NoRoom)?;
    let bend = Point::new(0.0, 0.6 * tall);
    let side = |y: f64| {
        let foot = Point::new(top - wide, y);
        let near = bend + (y - bend.y) / 3.0 * down;
        line([straight(Point::ZERO, bend), CubicBez::new(bend, near, foot.lerp(near, 0.5), foot)])
    };
    let y = solve((bend.y + 0.5, tall + 0.1), |y| long(&side(y)) - tall).ok_or(CollarError::NoRoom)?;
    let (seam, bottom, fold) = (side(y), neck(wide, y), Point::new(top, 0.0));
    let outline = ring(&[&seam, &bottom, &line([straight(Point::new(top, y - LOWER), fold)])]);
    let part = Part::new(What::HoodStrip, outline, crate::shape::backwards(&bottom)).centred(Point::new(top, y - LOWER), fold);
    Ok(Strip(part, seam))
}
