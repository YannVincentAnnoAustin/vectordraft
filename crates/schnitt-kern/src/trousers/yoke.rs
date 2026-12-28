//! A yoke at the back of trousers, as on jeans: the dart is closed in it.

use kurbo::{Affine, Vec2};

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
    /// By how much the leg was taken in at the side.
    pub taken: f64,
}

/// Cut a yoke off `leg`, `side` cm high at the side and `centre` cm at the centre. What is left of the dart
/// below it is taken in at the side seam.
pub fn yoke(leg: &mut Leg, side: f64, centre: f64) -> Result<Yoke, TrouserError> {
    let waist = leg.parts_of_waist();
    let (long, seat) = (leg.side.length(), leg.seat());
    let (below, beside) = leg.side.split_along(long - side);
    let (middle, rest) = leg.centre.split_along(centre);
    let (s, c) = (below.end(), rest.start());
    if s.y > seat || c.y > seat {
        return Err(TrouserError::YokeTooLow);
    }
    // Where the lower edge comes from on every part, and how each turns when the darts close from the centre on.
    let mut by = Affine::IDENTITY;
    let mut upper = waist.seams.last().cloned().unwrap_or_default();
    let mut lower = vec![c];
    for (d, seam) in waist.darts.iter().zip(&waist.seams).rev() {
        let (u, v) = (unit(d.b - d.tip), s - c);
        let along = (c - d.tip).cross(v) / u.cross(v);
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
    let edge = Run::bent(c, first - c, by * s, by * s - last, None);
    let sewn = edge.length();

    let keep = below.length();
    let from = leg.clone();
    let (mut taken, mut last) = (s.distance(c) - sewn, 0.0);
    for _ in 0..60 {
        *leg = from.clone();
        (leg.side, leg.centre) = (below.clone(), rest.clone());
        leg.tops_moved(taken, 0.0);
        leg.side = leg.side.with_length(keep).ok_or(TrouserError::NoRoom)?;
        last = leg.side.end().distance(c) - sewn;
        if last.abs() < 1e-10 {
            break;
        }
        taken += last;
    }
    if last.abs() > 1e-6 || taken < -0.5 {
        return Err(TrouserError::NoRoom);
    }
    leg.waist = Run::straight([leg.side.end(), c], None);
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
