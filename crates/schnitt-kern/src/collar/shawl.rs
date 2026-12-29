//! Collars cut in one with the front that go on behind the neck, where the back is sewn to them: a shawl
//! collar, one that hangs in folds, and one that stands.

use kurbo::{Affine, CubicBez, Point, Vec2};

use super::curve::{arc, joined, last, left, line, long, straight, turned};
use super::laid::{easy, front_facing, higher, through_way};
use super::neck::{Body, one_neck};
use super::{CollarError, Field as F, Half, Made, Mark, Part, Settings, Tick};
use crate::cut::{Amount, Cut, Side, dart_tips};
use crate::facing::comes_from_turned;
use crate::shape::{Line, Piece, backwards};

/// Lines meet the piece's edge this near (cm).
const ON: f64 = 1e-3;

/// The part behind the neck: its seam from the shoulder to the centre back, the way that arrives there,
/// and the way along the centre back to the outer edge.
pub(crate) struct Behind {
    pub seam: Line,
    pub arrives: Vec2,
    pub out: Vec2,
}

impl Behind {
    /// `neck` long, from `a` on along `up` and swung out by `swing` at its end.
    pub fn new(a: Point, up: Vec2, neck: f64, swing: f64) -> Result<Self, CollarError> {
        if swing > neck {
            return Err(CollarError::NoRoom);
        }
        let angle = 2.0 * (0.5 * swing / neck).asin().to_degrees();
        let to = |share: f64| turned(up, share * angle);
        let plain = line([arc(a, to(0.5), a + neck * to(1.0), to(1.5))]);
        let grow = neck / long(&plain);
        let seam = plain.turned(Affine::translate(a.to_vec2()) * Affine::scale(grow) * Affine::translate(-a.to_vec2()));
        Ok(Self { seam, arrives: to(1.5), out: left(to(1.5)) })
    }

    pub fn end(&self) -> Point {
        last(&self.seam).unwrap_or_default()
    }
}

/// The front with the collar whose outer edge runs from the front edge to the centre back.
pub(crate) fn attach(body: &mut Body, overlap: f64, outer: &Line, behind: &Behind) -> Result<(), CollarError> {
    let top = last(outer).ok_or(CollarError::NoRoom)?;
    let whole = joined(&[outer, &line([straight(top, behind.end())]), &backwards(&behind.seam)]);
    body.rebuild(overlap, &whole, outer.segments() + 1)
}

pub(crate) fn facing(body: &Body, z: Point, there: Point, set: &Settings, (behind, top): (&Behind, Point)) -> Result<Part, CollarError> {
    let mut part = front_facing(body, z, there, set, &backwards(&behind.seam))?;
    part.centre = Some(Line::polyline([behind.end(), top]));
    part.notches.push((Mark::CentreBack, behind.end()));
    Ok(part)
}

/// The outer edge of a shawl collar from `z` on the front edge over its widest place to the centre back. The fold
/// runs along `up` to `over` and ends at `fold`; `more` makes it larger.
pub(crate) fn edge(
    z: Point,
    (over, up): (Point, Vec2),
    (fold, behind): (Point, &Behind),
    [fall, down, width]: [f64; 3],
    corner: bool,
    more: f64,
) -> Line {
    let top = fold + (fall + more) * behind.out;
    let wide = over - down * up + (width + more) * left(up);
    let far = z.distance(wide);
    if corner {
        // Out from the edge in a full curve, a corner, and on to the centre back.
        let leaves = left(up) + 0.3 * up;
        line([CubicBez::new(z, z + 0.4 * far * leaves, wide - 0.4 * far * up, wide), easy(wide, top, behind.arrives)])
    } else {
        let along = through_way(z, wide, top);
        line([arc(z, Vec2::new(0.0, -1.0), wide, along), arc(wide, along, top, behind.arrives)])
    }
}

pub(crate) fn shawl(front: Half<'_>, back: Half<'_>, set: &Settings) -> Result<Made, CollarError> {
    let mut body = Body::new(front, 0.0)?;
    body.deepen(set.get(F::Wider), 0.0)?;
    let (neck, new_back) = one_neck(back, set.get(F::Wider), set.get(F::LowerBack), 0.0)?;
    let front_neck = long(&body.neck());
    let (a, shoulder) = (body.shoulder_point(), body.along_shoulder()?);
    let there = body.on_shoulder(set.get(F::FacingShoulder))?;
    let (overlap, stand) = (set.get(F::Overlap), set.get(F::Stand));
    let z = Point::new(-overlap, set.get(F::Begin));
    if z.y > body.low_point().y - 1.0 {
        return Err(CollarError::NoRoom);
    }
    let over = a - stand * shoulder;
    let up = (over - z).normalize();
    let behind = Behind::new(a, up, neck, set.get(F::Spring))?;
    let fold = behind.end() + (stand + higher(stand)) * behind.out;
    let sizes = [set.get(F::Fall), set.get(F::Down), set.get(F::Width)];
    let outer = |more: f64| edge(z, (over, up), (fold, &behind), sizes, set.has(Tick::Corner), more);
    let roll = if stand > 0.0 { line([straight(z, over), arc(over, up, fold, behind.arrives)]) } else { line([straight(z, over)]) };
    let (plain, more) = (outer(0.0), if set.has(Tick::Upper) { set.get(F::Roll) } else { 0.0 });
    let mut larger = body.clone();
    attach(&mut body, overlap, &plain, &behind)?;
    let mut parts = vec![];
    if set.has(Tick::Facing) {
        let outer = outer(more);
        attach(&mut larger, overlap, &outer, &behind)?;
        let mut part = facing(&larger, z, there, set, (&behind, last(&outer).unwrap_or_default()))?;
        part.roll = Some(roll.clone());
        parts.push(part.turned(body.frame));
    }
    let mut new = body.changed(front, &behind.seam);
    new.roll = Some(roll.turned(body.frame));
    Ok(Made { parts, front: Some(new), back: new_back, necks: [front_neck, neck] })
}

pub(crate) fn standing(front: Half<'_>, back: Half<'_>, set: &Settings) -> Result<Made, CollarError> {
    let mut body = Body::new(front, 0.0)?;
    body.deepen(set.get(F::Wider), 0.0)?;
    let (neck, new_back) = one_neck(back, set.get(F::Wider), set.get(F::LowerBack), 0.0)?;
    let front_neck = long(&body.neck());
    let a = body.shoulder_point();
    let there = body.on_shoulder(set.get(F::FacingShoulder))?;
    let up = a.to_vec2().normalize();
    let behind = Behind::new(a, up, neck, set.get(F::Spring))?;
    let (overlap, top) = (set.get(F::Overlap), behind.end() + set.get(F::Height) * behind.out);
    let z = Point::new(-overlap, set.get(F::Begin));
    let beside = a + set.get(F::Top) * left(up);
    let along = through_way(z, beside, top);
    let outer = line([arc(z, Vec2::new(0.0, -1.0), beside, along), arc(beside, along, top, behind.arrives)]);
    attach(&mut body, overlap, &outer, &behind)?;
    let mut parts = vec![];
    if set.has(Tick::Facing) {
        parts.push(facing(&body, z, there, set, (&behind, top))?.turned(body.frame));
    }
    let by = open(&mut body, front, beside, set.get(F::Open), z)?;
    let new = body.changed(front, &behind.seam.turned(by));
    Ok(Made { parts, front: Some(new), back: new_back, necks: [front_neck, neck] })
}

/// Open the collar's edge at `at` by `cm` to the nearest dart, which closes by as much. The part with the
/// place `stays` on its edge stays; the turn of the other one is returned. The gap is filled with cloth.
/// The darts are those of the piece `of` without its collar, whose corner at the neck would look like one.
pub(crate) fn open(body: &mut Body, of: Half<'_>, at: Point, cm: f64, stays: Point) -> Result<Affine, CollarError> {
    if cm <= 0.0 {
        return Ok(Affine::IDENTITY);
    }
    let piece = Piece { outline: body.outline.clone(), inner: vec![] };
    let mut tips: Vec<Point> = dart_tips(&of.piece.outline).into_iter().map(|p| body.frame.inverse() * p).collect();
    tips.sort_by(|p, q| p.distance(at).total_cmp(&q.distance(at)));
    let cut = tips.into_iter().find_map(|tip| Cut::plan(&piece, at, tip, ON).ok()).ok_or(CollarError::NoDart)?;
    let near = |side: Side| {
        let edge = cut.region(side).segments().map(|s| kurbo::ParamCurveNearest::nearest(&s, stays, 1e-9).distance_sq);
        edge.fold(f64::INFINITY, f64::min)
    };
    let side = if near(Side::A) < near(Side::B) { Side::B } else { Side::A };
    let angle = cut.angle_for(Amount::Cm(cm), side).map_err(|_| CollarError::NoDart)?;
    if cut.dart(side).is_none_or(|d| d.angle < angle) {
        return Err(CollarError::NoDart);
    }
    let made = cut.turn(side, angle);
    let mut outline = made.outline;
    let n = outline.nodes.len();
    let (ends, tip) = ([cut.start(), made.by * cut.start()], cut.tip());
    let on = |k: usize, p: Point| outline.nodes.get(k % n).is_some_and(|q| q.p.distance(p) < 1e-6);
    let gap = (0..n).find(|k| on(*k, tip) && [ends, [ends[1], ends[0]]].iter().any(|[a, b]| on(k + n - 1, *a) && on(k + 1, *b)));
    outline.nodes.remove(gap.ok_or(CollarError::NoDart)?);
    let origin = comes_from_turned(&outline, &body.outline, made.by);
    body.replace(outline, origin)?;
    Ok(made.by)
}
