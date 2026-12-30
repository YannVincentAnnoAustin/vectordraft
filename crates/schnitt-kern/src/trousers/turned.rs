//! Seams turned about the knee: the dart in front goes into all the long seams, and the leg flares on a circle.

use kurbo::{Affine, Point};

use super::legs::Pair;
use super::run::{Run, solved};
use super::waist::Dart;
use super::{Leg, TrouserError};

/// The seams above the knee turned about it: the upper end of the side by `side` to the centre, that of the centre by
/// `inner` to the side, and by `crotch` more about the point of the crotch (cm).
fn turned_in(leg: &mut Leg, side: f64, inner: f64, crotch: f64) -> Result<(), TrouserError> {
    let bad = TrouserError::NoRoom;
    let knee = leg.knee().ok_or(TrouserError::NoKnee)?;
    let (at_side, at_inner) = (leg.side.at_height(knee).ok_or(bad)?, leg.inseam.at_height(knee).ok_or(bad)?);
    let about = |p: Point, top: Point, by: f64| Affine::rotate_about(by / p.distance(top).max(1.0), p);
    let (low, high) = leg.side.split(&at_side);
    let by = about(at_side.p, high.end(), side);
    leg.side = low.then(high.turned(by));
    let (upper, lower) = leg.inseam.split(&at_inner);
    let by = about(at_inner.p, leg.centre.start(), -inner);
    leg.inseam = upper.turned(by).then(lower);
    let centre = leg.centre.turned(by);
    leg.centre = centre.turned(about(centre.end(), centre.start(), -crotch));
    Ok(())
}

impl Pair {
    /// The front's dart taken into the side, the inner seam and the centre from the knee up, a quarter of it each; what is
    /// left goes off the back. All seams stay as long, and so does the waist of both together.
    pub fn dart_into_seams(mut self) -> Result<Self, TrouserError> {
        let bad = TrouserError::NoRoom;
        let dart: f64 = self.front.darts().iter().map(Dart::wide).sum();
        if dart <= 0.0 {
            return Err(TrouserError::NoDart);
        }
        let part = 0.25 * dart;
        let front = |s: f64| -> Result<Leg, TrouserError> {
            let mut leg = self.front.clone();
            leg.cut_darts();
            turned_in(&mut leg, s * part, s * part, s * part)?;
            leg.smooth_waist();
            Ok(leg)
        };
        let want = self.front.waist_width() + part;
        front(1.0)?;
        let share = solved(0.4, 1.8, |s| front(s).map_or(f64::NAN, |l| l.waist.length() - want)).ok_or(bad)?;
        let made = front(share)?;
        let waist = self.back.parts_of_waist();
        let back = |s: f64| -> Result<Leg, TrouserError> {
            let mut leg = self.back.clone();
            turned_in(&mut leg, 0.5 * s * part, 0.5 * s * part, 0.0)?;
            let mut now = waist.clone();
            if let Some(r) = now.seams.first_mut() {
                *r = r.fitted(leg.side.end(), r.end());
            }
            if let Some(r) = now.seams.last_mut() {
                *r = r.fitted(r.start(), leg.centre.start());
            }
            leg.waist = now.edge(leg.dart_legs());
            Ok(leg)
        };
        let want = waist.length() - part;
        back(1.0)?;
        let share = solved(0.4, 1.8, |s| back(s).map_or(f64::NAN, |mut l| l.parts_of_waist().length() - want)).ok_or(bad)?;
        self.back = back(share)?;
        self.front = made;
        for leg in [&mut self.front, &mut self.back] {
            leg.fit_lines();
            if crate::shape::crosses_itself(&leg.outline()) {
                return Err(bad);
            }
        }
        Ok(self)
    }
}

/// The corner of the hem at `corner` turned about `knee` by `out` cm along the circle; less than 0 is to the left.
pub(super) fn on_circle(knee: Point, corner: Point, out: f64) -> Point {
    // To the right it turns against the clock, as y runs down.
    Affine::rotate_about(-out / knee.distance(corner).max(1.0), knee) * corner
}

/// The lower end of `seam` drawn nearer to `knee` or farther from it, until the seam that `made` draws is `long`.
pub(super) fn as_long(knee: Point, corner: Point, long: f64, made: impl Fn(Point) -> Option<Run>) -> Option<Point> {
    let at = |s: f64| knee + s * (corner - knee);
    let s = solved(0.8, 1.2, |s| made(at(s)).map_or(f64::NAN, |r| r.length() - long))?;
    Some(at(s))
}
