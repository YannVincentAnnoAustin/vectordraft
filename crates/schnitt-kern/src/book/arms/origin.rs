//! Where the edge of a piece made from the sleeve comes from, so that its allowance stays, and how it hangs.

use kurbo::{Affine, ParamCurve, Point, Vec2};

use super::found::{BodyAt, HalfAt, SleeveAt};
use super::walk::lying;
use crate::book::Part;
use crate::book::clicks::within;
use crate::lay_on::Joint;
use crate::lay_on::run::{at, between, end, far_along, long, start};
use crate::measure::directions;
use crate::shape::{Line, SAME, backwards};

/// Tell `part` which segments of the sleeve its edge comes from, and its grain: read from the corner between
/// hem and seam, which every sleeve keeps. `sewn` are its seams.
pub fn from_arm(part: &mut Part, arm: &SleeveAt, sewn: &[(Joint, &Line)], half: usize, both: bool) {
    let halves: Vec<usize> = if both { vec![0, 1] } else { vec![half] };
    // The seam under the arm, up from the hem: that end is farther from the notches.
    let off = |p: Point| part.notches.iter().map(|n| n.distance(p)).sum::<f64>();
    let up = |l: &Line| if off(start(l)) < off(end(l)) { backwards(l) } else { l.clone() };
    let unders: Vec<Line> = sewn.iter().filter(|s| s.0 == Joint::UnderArm).map(|s| up(s.1)).collect();
    let on = |i: usize, by: &Affine| {
        arm.halves.get(i).map_or(0, |h| lying(&part.outline, &h.piece.outline, &[&|p: Point| by.inverse() * p]).iter().flatten().count())
    };
    let found: Vec<(usize, Affine, &Line)> = halves
        .iter()
        .filter_map(|i| {
            let h = arm.halves.get(*i)?;
            let all = unders.iter().filter_map(|l| Some((*i, corner_motion(&part.outline, start(l), h)?, l)));
            all.max_by_key(|(i, by, _)| on(*i, by))
        })
        .collect();
    let Some((first, by, _)) = found.first().copied() else {
        *part = part.clone().upright();
        return;
    };
    let h = &arm.halves[first];
    let hem = arm.halves[1 - first].hem;
    let low = arm.middle.or(h.hem_top).unwrap_or_else(|| h.hem.midpoint(hem));
    let grain: Vec2 = by * (Point::ZERO + (low - end(&h.cap))) - by * Point::ZERO;
    part.grain = Some((within(&part.outline), grain.normalize()));
    // One piece can be named only: the halves of a divided sleeve are two.
    let mut from = vec![None; part.outline.segments()];
    for (i, by, under) in found.iter().filter(|(i, ..)| arm.pieces[*i] == arm.pieces[first]) {
        let h = &arm.halves[*i];
        let near = lying(&part.outline, &h.piece.outline, &[&|p: Point| by.inverse() * p]);
        let bent = changed(&part.outline, h, h.hem_top.unwrap_or(arm.halves[1 - *i].hem), under, sewn);
        for (k, one) in from.iter_mut().enumerate() {
            *one = one.or(near.get(k).copied().flatten()).or(bent.get(k).copied().flatten());
        }
    }
    part.from = Some((arm.pieces[first], from));
}

/// The edge from `a` to `b` by the shorter way round.
fn shorter(edge: &Line, a: Point, b: Point) -> Option<Line> {
    let near = |p: Point| (0..edge.nodes.len()).find(|i| edge.nodes[*i].p.distance(p) < 10.0 * SAME);
    let (a, b) = (near(a)?, near(b)?);
    let (ahead, behind) = (between(edge, a, b), backwards(&between(edge, b, a)));
    Some(if long(&ahead) < long(&behind) { ahead } else { behind })
}

/// How the centre of front or back moved when a dart was turned.
fn centre_motion(new: &Line, b: &BodyAt) -> Affine {
    let v = b.centre[1] - b.centre[0];
    let ends = (0..new.segments()).filter_map(|i| new.segment(i)).flat_map(|s| [(s.p0, s.p3), (s.p3, s.p0)]);
    let same = ends.filter(|(p, q)| (p.distance(*q) - v.hypot()).abs() < 1e-3);
    let by = same.map(|(p, q)| Affine::translate(p - b.centre[0]) * Affine::rotate_about(v.cross(q - p).atan2(v.dot(q - p)), b.centre[0]));
    let far = |by: &Affine| (*by * b.centre[0]).distance(b.centre[0]) + (*by * b.centre[1]).distance(b.centre[1]);
    by.min_by(|p, q| far(p).total_cmp(&far(q))).filter(|by| far(by) < 0.5 * v.hypot()).unwrap_or(Affine::IDENTITY)
}

/// Which segments of front or back its edge comes from, its side seam even where it was made wider, and how
/// its grain lies.
pub fn from_body(new: &Line, b: &BodyAt, sewn: &[(Joint, &Line)]) -> (Vec<Option<usize>>, Vec2) {
    let by = centre_motion(new, b);
    let grain = by * b.down.to_point() - by * Point::ZERO;
    let (stayed, turned) = (|p: Point| b.back(p), |p: Point| b.back(by.inverse() * p));
    (side_too(new, b, sewn, lying(new, &b.was, &[&stayed, &turned])), grain)
}

fn side_too(new: &Line, b: &BodyAt, sewn: &[(Joint, &Line)], mut from: Vec<Option<usize>>) -> Vec<Option<usize>> {
    let side = sewn.iter().find(|s| s.0 == Joint::Side).map(|s| s.1);
    let Some((side, old)) = side.zip(shorter(&b.piece.outline, b.underarm, b.hem)) else { return from };
    let under = end(side).distance(b.underarm) < start(side).distance(b.underarm);
    for (k, one) in from.iter_mut().enumerate().filter(|(_, one)| one.is_none()) {
        let Some(p) = new.segment(k).map(|s| s.eval(0.5)).filter(|p| side.nearest(*p).is_some_and(|n| n.distance < 0.01)) else { continue };
        // The upper end may be lower than it was: count from the hem.
        let up = if under { far_along(side, p) } else { long(side) - far_along(side, p) };
        let was = at(&old, (long(&old) - up).max(0.0));
        *one = was.and_then(|p| b.was.nearest(b.back(p))).map(|n| n.seg);
    }
    from
}

/// The seam under the arm and the hem where they are no longer what they were, by how far along they are.
/// The old hem goes on to `other`.
fn changed(new: &Line, h: &HalfAt, other: Point, under: &Line, sewn: &[(Joint, &Line)]) -> Vec<Option<usize>> {
    let old = &h.piece.outline;
    let (Some(seam), Some(hem)) = (shorter(old, h.hem, start(&h.cap)), shorter(old, h.hem, other)) else { return vec![] };
    let is_on = |l: &Line, p: Point| l.nearest(p).is_some_and(|n| n.distance < 0.01);
    let one = |k: usize| {
        let p = new.segment(k)?.eval(0.5);
        let cm = start(under).distance(p);
        let was = if is_on(under, p) {
            at(&seam, far_along(under, p) / long(under) * long(&seam))
        } else if sewn.iter().any(|(_, l)| is_on(l, p)) || cm > end(under).distance(p) {
            // The neckline isn't sewn to another part, either.
            None
        } else {
            at(&hem, cm.min(long(&hem)))
        };
        Some(old.nearest(was?)?.seg)
    };
    (0..new.segments()).map(one).collect()
}

/// The motion of a half whose corner at the hem lies at `corner` of the new edge.
fn corner_motion(new: &Line, corner: Point, h: &HalfAt) -> Option<Affine> {
    let ways = |l: &Line, p: Point| {
        let i = l.nodes.iter().position(|n| n.p.distance(p) < 10.0 * SAME)?;
        let (into, out) = directions(l, i);
        Some((-into?, out?))
    };
    let (a, b) = (ways(new, corner)?, ways(&h.piece.outline, h.hem)?);
    let turn = |(u, v): (Vec2, Vec2)| u.cross(v).atan2(u.dot(v));
    let (now, was) = (turn(a), turn(b));
    // The first edge of the new corner is the first one of the old corner, or the second one; the piece is
    // turned over when the corner then turns the other way.
    let made = |from: Vec2, to: Vec2, over: bool| {
        let over = if over { Affine::FLIP_Y } else { Affine::IDENTITY };
        let from = (over * from.to_point()).to_vec2();
        let angle = from.cross(to).atan2(from.dot(to));
        Affine::translate(corner.to_vec2()) * Affine::rotate(angle) * over * Affine::translate(-h.hem.to_vec2())
    };
    let on = |by: &Affine| lying(new, &h.piece.outline, &[&|p: Point| by.inverse() * p]).iter().flatten().count();
    let opposite = now * was < 0.0;
    [made(b.0, a.0, opposite), made(b.1, a.1, opposite), made(b.1, a.0, !opposite), made(b.0, a.1, !opposite)].into_iter().max_by_key(on)
}
