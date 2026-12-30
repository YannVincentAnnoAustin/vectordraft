//! A yoke at the back of trousers, as on jeans: the dart is closed in it.

use kurbo::{Affine, Point, Vec2};

use super::run::{Run, unit};
use super::{Leg, TrouserError};
use crate::shape::Line;

/// A yoke and what it is sewn to.
#[derive(Clone, Debug, PartialEq)]
pub struct Yoke {
    /// In the frame of the leg, its centre where it was.
    pub outline: Run,
    /// The lengths of its lower edge and of the upper edge of the leg, which are sewn together.
    pub seam: [f64; 2],
    /// The upper edge.
    pub waist: f64,
    /// By how much the leg was taken in at the side and at the centre.
    pub taken: [f64; 2],
}

/// Where a yoke is cut (cm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut {
    pub side: f64,
    pub centre: f64,
    /// Its lower edge rises so far in the middle.
    pub bow: f64,
    /// What is left of the dart goes off at the centre by this share, and the rest at the side.
    pub at_centre: f64,
}

/// A curve from `a` to `b` that rises by `bow` in the middle.
fn arched(a: Point, b: Point, bow: f64) -> Run {
    let top = a.midpoint(b) - Vec2::new(0.0, 2.0 * bow);
    if bow < 1e-9 { Run::straight([a, b], None) } else { Run::curve(a, a.lerp(top, 2.0 / 3.0), b.lerp(top, 2.0 / 3.0), b, None) }
}

/// Cut a yoke off `leg`. What is left of the dart below it is taken in at the seams.
pub fn yoke(leg: &mut Leg, how: Cut) -> Result<Yoke, TrouserError> {
    let Cut { side, centre, bow, at_centre } = how;
    let waist = leg.parts_of_waist();
    let (long, seat) = (leg.side.length(), leg.seat());
    let (below, beside) = leg.side.split_along(long - side);
    let (middle, rest) = leg.centre.split_along(centre);
    let (s, c) = (below.end(), rest.start());
    if s.y > seat || c.y > seat {
        return Err(TrouserError::YokeTooLow);
    }
    let arch = arched(c, s, bow);
    // Where the lower edge comes from on every part, and how each turns when the darts close from the centre on.
    let mut by = Affine::IDENTITY;
    let mut upper = waist.seams.last().cloned().unwrap_or_default();
    let mut lower = vec![c];
    for (d, seam) in waist.darts.iter().zip(&waist.seams).rev() {
        let (u, v) = (unit(d.b - d.tip), s - c);
        let along = if bow < 1e-9 {
            (c - d.tip).cross(v) / u.cross(v)
        } else {
            let ray = kurbo::Line::new(d.tip, d.tip + 100.0 * u);
            arch.line.iter_segments().flat_map(|e| crate::meet::hits(&e, ray)).map(|h| 100.0 * h.on_line).next().unwrap_or(0.0)
        };
        if !(0.3..d.b.distance(d.tip)).contains(&along) {
            return Err(TrouserError::DartAbove);
        }
        lower.push(by * (d.tip + along * u));
        let turn = (d.a - d.tip).cross(d.b - d.tip).atan2((d.a - d.tip).dot(d.b - d.tip));
        by *= Affine::rotate_about(turn, d.tip);
        upper = seam.turned(by).then(upper);
    }
    lower.push(by * s);
    let (first, last) = (lower.get(1).copied().unwrap_or(s), lower.iter().rev().nth(1).copied().unwrap_or(c));
    let edge = if bow < 1e-9 {
        Run::bent(c, first - c, by * s, by * s - last, None)
    } else {
        Run::bent(c, arch.out(), by * s, (by * arch.into_end().to_point()) - by * Point::ORIGIN, None)
    };
    let sewn = edge.length();

    let keep = [below.length(), rest.length()];
    let from = leg.clone();
    let (mut taken, mut last) = (s.distance(c) - sewn, 0.0);
    for _ in 0..60 {
        *leg = from.clone();
        (leg.side, leg.centre) = (below.clone(), rest.clone());
        leg.tops_moved(taken * (1.0 - at_centre), -taken * at_centre);
        leg.side = leg.side.with_length(keep[0]).ok_or(TrouserError::NoRoom)?;
        if at_centre > 0.0 {
            leg.centre = leg.centre.back().with_length(keep[1]).ok_or(TrouserError::NoRoom)?.back();
        }
        leg.waist = arched(leg.side.end(), leg.centre.start(), bow);
        last = leg.waist.length() - sewn;
        if last.abs() < 1e-10 {
            break;
        }
        taken += last;
    }
    if last.abs() > 1e-6 || taken < -0.5 {
        return Err(TrouserError::NoRoom);
    }
    let taken = [taken * (1.0 - at_centre), taken * at_centre];
    leg.fit_lines();
    let mut outline = upper.clone().then(middle).then(edge).then(beside.turned(by));
    let nodes = &mut outline.line.nodes;
    if let (Some(l), Some(f)) = (nodes.pop(), nodes.first_mut()) {
        f.h_in = f.p + (l.h_in - l.p);
    }
    outline.line.closed = true;
    Ok(Yoke { outline, seam: [sewn, leg.waist.length()], waist: upper.length(), taken })
}

impl Yoke {
    /// The yoke beside its leg on the page, a little above it.
    pub fn on_page(&self, leg: &Leg) -> (Line, Vec<Option<usize>>) {
        let to = leg.home() * Affine::translate(Vec2::new(0.0, -4.0));
        (self.outline.line.turned(to), self.outline.from.clone())
    }
}
