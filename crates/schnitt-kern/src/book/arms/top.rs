//! A cap that is opened and gathered only at its top.

use kurbo::{Point, Vec2};

use super::set_in::{Arm, eased};
use super::walk::along;
use crate::book::NO_ROOM;
use crate::lay_on::run::{arrives, at, chain, cut, end, hit, leaves, start};
use crate::shape::backwards;
use crate::spread::Opening;

/// Cuts beside each other at the top of the cap, down along the sleeve.
pub struct Top {
    pub cuts: Vec<Opening>,
    /// The cap from the front notch to the first cut, between the outer ones, and on to the back notch.
    pub rest: [f64; 3],
    /// Where the top was, as a part of the way from the back notch to the front one.
    shoulder: f64,
}

impl Top {
    /// `n` cuts that lie `apart`, the middle one at the top, opened by so much together at the cap and at the hem.
    pub fn of(arm: &Arm, n: usize, apart: f64, [cap, hem]: [f64; 2]) -> Result<Self, String> {
        const BESIDE: &str = "The cuts reach beyond the notches on the cap: take fewer of them, or bring them closer together";
        let edge = &arm.now.cap;
        let down = (arm.middle - arm.top).normalize();
        let across = Vec2::new(-down.y, down.x);
        let across = if across.dot(arm.to_back()) < 0.0 { -across } else { across };
        let (a, b) = (along(edge, arm.notches[0]).ok_or(NO_ROOM)?, along(edge, arm.notches[1]).ok_or(NO_ROOM)?);
        let mut places = vec![];
        let mut cuts = vec![];
        for k in 0..n {
            let p = arm.top + across * ((k as f64 - 0.5 * (n - 1) as f64) * apart);
            let (from, to) = (hit(edge, p - down, down).ok_or(BESIDE)?, hit(&arm.now.hem, p, down).ok_or(NO_ROOM)?);
            if from < a + 0.5 || from > b - 0.5 {
                return Err(BESIDE.into());
            }
            places.push(from);
            let (start, end) = (at(edge, from).ok_or(NO_ROOM)?, at(&arm.now.hem, to).ok_or(NO_ROOM)?);
            cuts.push(Opening { start, end, at_start: cap / n as f64, at_end: hem / n as f64 });
        }
        let (Some(first), Some(last)) = (places.first(), places.last()) else { return Err(NO_ROOM.into()) };
        let top = along(edge, arm.top).ok_or(NO_ROOM)?;
        Ok(Self { cuts, rest: [first - a, last - first, b - last], shoulder: (b - top) / (b - a) })
    }

    /// The opened cap drawn anew over a top that lies `raise` above it, from the outer cuts or, where it is too flat
    /// there for a round top, from farther down. The top is in the middle of the cuts, or above `centre`.
    pub fn drawn(&self, arm: &mut Arm, raise: f64, centre: Option<Point>) -> Result<(), String> {
        let edge = arm.now.cap.clone();
        let place = |i: usize| arm.notches.get(i).and_then(|p| along(&edge, *p)).ok_or(NO_ROOM);
        let (a, b) = (place(0)?, place(1)?);
        let (from, to) = (a + self.rest[0], b - self.rest[2]);
        let (up, across) = (arm.up(), arm.to_back());
        let on = |cm: f64| at(&edge, cm).ok_or(NO_ROOM);
        let half = centre.map_or_else(|| on(0.5 * (from + to)), Ok)?;
        let height = |p: Point| (p - half).dot(up);
        let high = (0..=60).filter_map(|k| at(&edge, from + (to - from) * f64::from(k) / 60.0)).map(height).fold(0.0, f64::max);
        let top = half + up * (high + raise);
        // From `first` out, and as far down as `last`: a line that rises more steeply than the way to the top.
        let round = |first: f64, last: f64| {
            let found = (0..=24).map(|k| first + (last - first) * f64::from(k) / 24.0).find(|cm| {
                let Some((p, way)) = at(&edge, *cm).zip(at(&edge, cm + 0.05)).map(|(p, q)| (p, q - p)) else { return false };
                let (rise, run) = (way.dot(up).abs(), way.dot(across).abs());
                let (high, far) = (height(top) - height(p), (top - p).dot(across).abs());
                // The two directions meet well before the top.
                high > 0.0 && run * high < 0.6 * rise * far
            });
            found.unwrap_or(last)
        };
        let [low_f, _] = cut(&edge, round(from, a)).ok_or(NO_ROOM)?;
        let [_, low_b] = cut(&edge, round(to, b)).ok_or(NO_ROOM)?;
        let first = eased(end(&low_f), arrives(&low_f), top, across);
        let last = backwards(&eased(start(&low_b), -leaves(&low_b), top, -across));
        arm.now.cap = chain(&[&low_f, &first, &last, &low_b]);
        arm.top = top;
        Ok(())
    }

    /// Where the gathers begin and end on the new cap, and where the shoulder seam meets it.
    pub fn on(&self, arm: &Arm) -> Option<[f64; 3]> {
        let (a, b) = (along(&arm.now.cap, arm.notches[0])?, along(&arm.now.cap, arm.notches[1])?);
        let (from, to) = (a + self.rest[0], b - self.rest[2]);
        (from < to).then_some([from, to, b - self.shoulder * (b - a)])
    }
}
