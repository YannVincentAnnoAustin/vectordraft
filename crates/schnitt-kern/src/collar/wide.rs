//! Collars with a lapel: the lapel collar of [`crate::lapel`], one that stands behind, and broad ones
//! that are drawn with the back laid on, whose roll line may be a curve.

use std::f64::consts::FRAC_PI_2;

use kurbo::{Affine, Point, Vec2};

use super::curve::{along, ends, first, joined, last, line, long, ring, rounded, straight, turned};
use super::laid::{Lay, behind, front_facing, lay, neckline, roll_way};
use super::neck::{Body, one_neck};
use super::{Changed, CollarError, Field as F, Half, Kind, Made, Mark, Part, Settings, Tick, What};
use crate::lapel::{Collar, Measures, Shape, lapel};
use crate::measure::seams;
use crate::shape::{Line, Node, Piece, SAME, backwards};

/// How much of the neckline has to lie below the gorge (cm).
const LEAST: f64 = 2.0;
/// How far the collar has to reach over the roll line (cm).
const OVER: f64 = 0.5;
/// A front whose centre runs down the page by more than this for each cm counts as upright.
const UPRIGHT: f64 = 0.9;

/// The lapel collar as [`lapel`] makes it, and the one that stands behind. A front that lies far from upright is
/// turned upright for it, since [`lapel`] looks for the edge's upper end on the page.
pub(super) fn classic(front: Half<'_>, back: Half<'_>, set: &Settings) -> Result<Made, CollarError> {
    let down = Body::new(front, 0.0).map(|b| b.frame * Point::new(0.0, 1.0) - b.frame * Point::ZERO);
    let Ok(down) = down.map_err(|_| ()).and_then(|d| if d.y > UPRIGHT { Err(()) } else { Ok(d) }) else {
        return upright(front, back, set);
    };
    let turn = Affine::rotate(FRAC_PI_2 - down.atan2());
    let laid = Piece { outline: front.piece.outline.turned(turn), inner: front.piece.inner.iter().map(|l| l.turned(turn)).collect() };
    let mut made = upright(Half { piece: &laid, neck: front.neck }, back, set)?;
    let on = turn.inverse();
    if let Some(f) = &mut made.front {
        f.piece = Piece { outline: f.piece.outline.turned(on), inner: front.piece.inner.clone() };
        (f.sewn, f.roll) = (f.sewn.turned(on), f.roll.take().map(|l| l.turned(on)));
    }
    for p in &mut made.parts {
        let turned = |l: &mut Option<Line>| *l = l.take().map(|l| l.turned(on));
        (p.outline, p.sewn) = (p.outline.turned(on), p.sewn.turned(on));
        [&mut p.roll, &mut p.joins, &mut p.centre].into_iter().for_each(turned);
        p.notches.iter_mut().for_each(|(_, at)| *at = on * *at);
        p.grain = on * p.grain.to_point() - on * Point::ZERO;
    }
    Ok(made)
}

fn upright(front: Half<'_>, back: Half<'_>, set: &Settings) -> Result<Made, CollarError> {
    let all = seams(&front.piece.outline);
    let neck = all.get(front.neck).filter(|_| all.len() > 2).ok_or(CollarError::NoOutline)?;
    let edge = if neck.start.y > neck.end.y { front.neck + all.len() - 1 } else { front.neck + 1 } % all.len();
    let wider = set.get(F::Wider);
    let (behind, new_back) = one_neck(back, wider, 0.5 * wider, 0.0)?;
    let stands = set.kind == Kind::LapelStand;
    let stand = set.get(F::Stand);
    let fall = if stands { set.get(F::Height) - stand - 0.5 } else { set.get(F::Fall) };
    if fall < 0.1 {
        return Err(CollarError::NoRoom);
    }
    let m = Measures {
        shape: if set.has(Tick::Peaked) { Shape::Peaked } else { Shape::Notched },
        overlap: set.get(F::Overlap),
        wider,
        stand,
        collar: fall,
        spring: set.get(F::Spring) - if stands { fall } else { 0.0 },
        width: set.get(F::Width),
        gorge: set.get(F::Gorge),
        notch: set.get(F::Notch),
        front: set.get(F::Front),
        round: set.get(F::Round),
        roll: if set.has(Tick::Upper) { set.get(F::Roll) } else { 0.0 },
        facing: if set.has(Tick::Facing) { set.get(F::FacingWidth) } else { 0.0 },
        shoulder: set.get(F::FacingShoulder),
        buttons: 0,
        ..Measures::default()
    };
    let made = lapel(front.piece, edge, set.get(F::Begin), behind, &m)?;
    let sewn = front_seam(&made.outline, made.ends, made.neck).ok_or(CollarError::NoRoom)?;
    let of = |what: What, c: &Collar| -> Result<Part, CollarError> {
        let (seam, top) = collar_seam(c, made.ends).ok_or(CollarError::NoRoom)?;
        let back = first(&seam).unwrap_or_default();
        let mut part = Part::new(what, c.outline.clone(), seam).centred(back, top);
        let from = first(&c.roll).ok_or(CollarError::NoRoom)?;
        part.roll = Some(if stands { line([straight(from, top)]) } else { c.roll.clone() });
        part.notches.push((Mark::Shoulder, c.at_shoulder));
        Ok(part)
    };
    let mut parts = if set.has(Tick::Upper) {
        vec![of(What::UnderCollar, &made.under)?, of(What::UpperCollar, &made.upper)?]
    } else {
        vec![of(What::Collar, &made.under)?]
    };
    if let Some(f) = made.facing {
        let mut part = Part::new(What::FrontFacing, f.piece.outline, sewn.clone());
        part.grain = made.down;
        parts.push(part);
    }
    let necks = [made.neck, behind];
    let piece = Piece { outline: made.outline, inner: front.piece.inner.clone() };
    let from = (0..piece.inner.len()).collect();
    let front = Changed { piece, from, segments: made.segments, sewn, roll: Some(made.roll) };
    Ok(Made { parts, front: Some(front), back: new_back, necks })
}

/// The seam of `c` from its centre back to its front end `ends`, and the other end of its centre back.
fn collar_seam(c: &Collar, ends: Point) -> Option<(Line, Point)> {
    let nodes = &c.outline.nodes;
    let to = nodes.iter().position(|n| n.p.distance(ends) < SAME)?;
    // The outline begins where the seam starts to bend; its second point is the centre back.
    let behind = nodes.len() - to;
    let run: Vec<Node> = (0..=behind + 1).filter_map(|k| nodes.get((to + k) % nodes.len()).copied()).collect();
    let run = Line { nodes: run, closed: false };
    Some((backwards(&line(run.iter_segments())), nodes.get(2)?.p))
}

/// The seam of a front with a lapel from the lapel at `ends` to the shoulder, `long` long.
fn front_seam(outline: &Line, ends: Point, long: f64) -> Option<Line> {
    let n = outline.nodes.len();
    let at = outline.nodes.iter().position(|k| k.p.distance(ends) < SAME)?;
    let run = |step: usize| {
        let p = |k: usize| outline.nodes.get((at + k * step) % n).map(|k| k.p);
        Some(Line::polyline([p(0)?, p(1)?, p(2)?])).filter(|l| (self::long(l) - long).abs() < 1e-3)
    };
    run(1).or_else(|| run(n - 1))
}

/// The places of a broad lapel, folded over on the front.
struct Fold {
    /// Where the seam between collar and lapel begins on the collar, crosses the roll line and ends, and
    /// the way along it.
    gorge: Point,
    crosses: Point,
    ends: Point,
    on: Vec2,
    /// Unfolds the lapel at the roll line.
    open: Affine,
}

impl Fold {
    fn new(set: &Settings, z: Point, gorge: Point, up: Vec2) -> Result<Self, CollarError> {
        let right = turned(up, 90.0);
        let level = z + (gorge - z).dot(up) * up;
        let tip = level - set.get(F::Down) * up + set.get(F::Width) * right;
        let on = (tip - gorge).normalize();
        let ends = tip - set.get(F::Notch) * on;
        let over = |p: Point| (p - z).dot(right);
        if over(ends) < OVER || (tip - z).dot(up) < 1.0 {
            return Err(CollarError::NoRoom);
        }
        let crosses = gorge + over(gorge) / (over(gorge) - over(ends)) * (ends - gorge);
        Ok(Self { gorge, crosses, ends, on, open: Affine::reflect(z, up) })
    }

    /// The lapel's outline unfolded, from where it begins at `z` along its edges and on into `neck`.
    /// Also how many of its segments are its edges.
    fn lapel(&self, set: &Settings, z: Point, neck: &Line, more: f64) -> Result<(Line, usize), CollarError> {
        let tip = self.open * (self.ends + (set.get(F::Notch) + more) * self.on);
        let ends = self.open * self.ends;
        let edges = rounded(Line::polyline([z, tip, ends]), tip, set.get(F::Round))?;
        let count = edges.segments();
        let start = first(neck).ok_or(CollarError::NoRoom)?;
        let mut whole = joined(&[&edges, &line([straight(ends, start)]), neck]);
        whole.nodes.iter_mut().filter(|n| n.p.distance(ends) < SAME).for_each(|n| n.divides = true);
        Ok((whole, count))
    }
}

pub(super) fn wide(front: Half<'_>, back: Half<'_>, set: &Settings) -> Result<Made, CollarError> {
    let (mut body, mut backs) = (Body::new(front, 0.0)?, Body::new(back, 0.0)?);
    body.deepen(set.get(F::Wider), 0.0)?;
    backs.deepen(set.get(F::Wider), set.get(F::LowerBack))?;
    let (a, shoulder) = (body.shoulder_point(), body.along_shoulder()?);
    let there = body.on_shoulder(set.get(F::FacingShoulder))?;
    let overlap = set.get(F::Overlap);
    let z = Point::new(-overlap, set.get(F::Begin));
    if z.y > body.low_point().y - 1.0 {
        return Err(CollarError::NoRoom);
    }
    let (neck, level) = neckline(z, a, shoulder, set.get(F::Hollow));
    let far = long(&neck) - set.get(F::Gorge);
    if far > level {
        return Err(CollarError::HighGorge);
    }
    if far < LEAST {
        return Err(CollarError::NoRoom);
    }
    let laid = lay(&neck, shoulder, &backs, &Lay::of(set))?;
    let up = roll_way(ends(&neck).ok_or(CollarError::NoRoom)?.0, laid.angle);
    let [seam, seam_back] = &laid.sewn;
    let fold = Fold::new(set, z, along(seam, far).ok_or(CollarError::NoRoom)?, up)?;

    // The collar's seam: from the centre back over the shoulder to the gorge, and along the lapel.
    let sewn = joined(&[&backwards(seam_back), &backwards(&behind(seam, far)?), &line([straight(fold.gorge, fold.ends)])]);
    let roll = match &laid.roll {
        Some([r, r_back]) => Some(joined(&[&behind(r, fold.crosses.distance(z))?, r_back])),
        None => None,
    };
    let mut parts = vec![];
    for (what, more) in set.layers() {
        let tip = fold.ends + (set.get(F::Front) + more) * turned(fold.on, -set.get(F::Angle));
        let outer = laid.outer(tip, set.get(F::Fall), more);
        let outline = rounded(ring(&[&sewn, &line([straight(fold.ends, tip)]), &outer]), tip, set.get(F::Round))?;
        let (back, top) = first(&sewn).zip(last(&outer)).ok_or(CollarError::NoRoom)?;
        let mut part = Part::new(what, outline, sewn.clone()).centred(back, top);
        part.roll.clone_from(&roll);
        part.notches.push((Mark::Shoulder, last(seam).ok_or(CollarError::NoRoom)?));
        parts.push(part.turned(body.frame));
    }

    let rest = behind(&neck, far)?;
    let mut larger = body.clone();
    let (whole, edges) = fold.lapel(set, z, &rest, 0.0)?;
    body.rebuild(overlap, &whole, edges)?;
    let taken = joined(&[&line([straight(fold.open * fold.ends, first(&rest).unwrap_or_default())]), &rest]);
    if set.has(Tick::Facing) {
        let more = if set.has(Tick::Upper) { set.get(F::Roll) } else { 0.0 };
        let (whole, edges) = fold.lapel(set, z, &rest, more)?;
        larger.rebuild(overlap, &whole, edges)?;
        let mut part = front_facing(&larger, z, there, set, &taken)?;
        part.roll = Some(Line::polyline([z, fold.crosses]));
        parts.push(part.turned(body.frame));
    }
    let necks = [long(&taken), long(&backs.neck())];
    let mut new = body.changed(front, &taken);
    new.roll = Some(Line::polyline([z, fold.crosses]).turned(body.frame));
    let new_back = backs.is_changed().then(|| backs.changed(back, &backs.neck()));
    Ok(Made { parts, front: Some(new), back: new_back, necks })
}
