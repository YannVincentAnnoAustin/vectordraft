//! Shoulders raised and widened for shoulder pads, with the darts in them closed meanwhile.

use kurbo::{Affine, Point};

use super::super::{Change, Outcome, Unit, Work};
use super::shared::{Res, replaced_segments};
use super::shoulder::{Shoulder, ends, shoulder};
use crate::measure::length;
use crate::shape::{Line, crosses_itself};
use crate::split::{crossings, moved};

pub fn raise(w: &Work<'_>) -> Res<Outcome> {
    let mut out = Outcome::default();
    let labels = [
        ["Shoulder of the first piece before", "Shoulder of the first piece after"],
        ["Shoulder of the second piece before", "Shoulder of the second piece after"],
    ];
    for (i, ([was, now], key)) in labels.into_iter().zip(["front", "back"]).enumerate() {
        if w.all(i).is_empty() {
            continue;
        }
        let mut s = shoulder(w, i)?;
        let from = 0.01 * w.get("from");
        let begins = if from > 0.0 { begins(&mut s, from).ok_or(super::super::NO_ROOM)? } else { 0 };
        let count = s.line.segments();
        // The shoulder is as it was up to there; along the outline it may run the other way.
        let ahead = s.outline.nodes.first().map(|n| n.p) == s.line.nodes.first().map(|n| n.p);
        let stays = |k: usize| from > 0.0 && if ahead { k < begins } else { k > count - begins };
        let turning = |k: usize| from > 0.0 && k == if ahead { begins } else { count - begins };
        let (neck, arm) = ends(&s.line)?;
        let neck = s.line.nodes.get(begins).map_or(neck, |n| n.p);
        let v = arm - neck;
        // On a circle about the neck end, away from the piece.
        let half = 0.5 * w.get(key) / v.hypot();
        if half >= 1.0 {
            return Err(super::super::NO_ROOM.into());
        }
        let angle = 2.0 * half.asin();
        let below = super::shared::middle(&s.outline) - neck;
        let turn = Affine::rotate_about(if v.cross(below) > 0.0 { -angle } else { angle }, neck);
        let far = (v.hypot() + w.get("wide")) / v.hypot();
        let to = Affine::translate(neck.to_vec2()) * Affine::scale(far) * Affine::translate(-neck.to_vec2());
        let on = |p: Point| s.line.nodes.iter().any(|n| n.p.distance(p) < 1e-9);
        let tips: Vec<Point> = s.closing.iter().flat_map(|c| c.darts().map(|d| c.closed.to_closed(d.tip))).collect();
        let edge = Line::polyline([neck, turn * (to * arm)]);
        // The shoulder's own points, which come first in the closed outline.
        let mut outline = s.outline.clone();
        for (k, n) in outline.nodes.iter_mut().enumerate().filter(|(k, n)| *k <= count && on(n.p) && !stays(*k)) {
            let mut place = turn * (to * n.p);
            // Where a dart begins its legs only get longer or shorter.
            if let Some(t) = tips.iter().find(|_| k > 0 && k < count) {
                place = crossings(&Line::polyline([*t, *t + (n.p - *t) * 2.0]), &edge).first().copied().unwrap_or(place);
            }
            if turning(k) {
                // Only the handle towards the armhole turns.
                let h = if ahead { &mut n.h_out } else { &mut n.h_in };
                *h = turn * (to * *h);
                continue;
            }
            let mut new = moved(*n, place);
            // A straight run stays one.
            let along = |h: Point| if h == n.p { place } else { turn * (to * h) };
            // Handles on the shoulder turn with it; those of the neck and the armhole keep their direction.
            if k > 0 {
                new.h_in = along(n.h_in);
            }
            if k < count {
                new.h_out = along(n.h_out);
            }
            *n = new;
        }
        let after = Line { nodes: outline.nodes.get(..=count).unwrap_or(&[]).to_vec(), closed: false };
        out.say(was, length(&s.line), Unit::Cm);
        out.say(now, length(&after), Unit::Cm);
        let open = match &s.closing {
            Some(c) => c.open(&outline)?.0,
            None => outline,
        };
        let open = tidy(open, &s.base.piece.outline);
        if crosses_itself(&open) {
            return Err(super::super::NO_ROOM.into());
        }
        out.changes.push(Change {
            piece: s.base.index,
            segments: replaced_segments(&open, &s.base.given.piece.outline),
            inner: Some(s.base.inner(&open)),
            outline: Some(open),
            ..Change::default()
        });
    }
    out.notes.push("The armhole is longer now: fit the sleeve cap to it");
    Ok(out)
}

/// A point on the shoulder at that share of its length from the neck, on the line and on the outline.
fn begins(s: &mut Shoulder<'_>, share: f64) -> Option<usize> {
    let p = crate::lay_on::run::at(&s.line, share * length(&s.line))?;
    let on = s.line.nearest(p)?;
    let count = s.line.segments();
    let there = s.line.insert(on.seg, on.t)?;
    let ahead = s.outline.nodes.first()?.p == s.line.nodes.first()?.p;
    if s.line.segments() > count {
        let (seg, t) = if ahead { (on.seg, on.t) } else { (count.checked_sub(on.seg + 1)?, 1.0 - on.t) };
        s.outline.insert(seg, t)?;
    }
    Some(there)
}

/// `outline` without the points on a straight run that `old` doesn't have either, or that a longer leg left over.
fn tidy(mut outline: Line, old: &Line) -> Line {
    let mut i = 0;
    while i < outline.nodes.len() && outline.nodes.len() > 3 {
        let n = outline.nodes.len();
        let (a, b) = (outline.segment((i + n - 1) % n), outline.segment(i));
        let flat = a.zip(b).is_some_and(|(a, b)| {
            let (v, w) = (a.p3 - a.p0, b.p3 - b.p0);
            let straight = crate::shape::bend(&a) < 1e-6 && crate::shape::bend(&b) < 1e-6;
            straight && v.dot(w) > 0.0 && v.cross(w).abs() < 1e-6 * v.hypot() * w.hypot()
        });
        // A point that was there on a straight run before stays.
        let own = (0..old.nodes.len())
            .any(|k| old.nodes.get(k).zip(outline.nodes.get(i)).is_some_and(|(o, n)| o.p.distance(n.p) < 1e-6) && !crate::measure::is_corner(old, k));
        if flat && !own {
            outline.nodes.remove(i);
        } else {
            i += 1;
        }
    }
    outline
}
