//! Trousers for sport from measures: knickerbockers with a band below the knee, and stirrup pants.

use kurbo::{Point, Vec2};

use super::draft::{Body, Drawn, Rules, block};
use super::legs::Pair;
use super::run::{Run, pt, unit};
use super::{Leg, TrouserError, hem};
use crate::measure::seams;
use crate::shape::{Line, Piece};

/// The knee is so far below the crotch, as a part of the inner leg.
const KNEE: f64 = 0.4;

/// A pair of legs with the lines that are drawn on it, front and back. All of it lies on the page as the block does.
#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    pub legs: Pair,
    pub drawn: [Drawn; 2],
    /// More darts, at the hem.
    pub darts: [Vec<Line>; 2],
}

/// The leg of a block that was just drawn.
pub fn read(d: &Drawn) -> Result<Leg, TrouserError> {
    let at = seams(&d.outline).iter().position(|s| s.start.distance(d.tip) < 1e-6).ok_or(TrouserError::NoRoom)?;
    let inner = [Some(&d.seat), d.knee.as_ref()].into_iter().flatten().cloned().collect();
    Leg::read(&Piece { outline: d.outline.clone(), inner }, at).map_err(|_| TrouserError::NoRoom)
}

fn legs(drawn: &[Drawn; 2]) -> Result<Pair, TrouserError> {
    let [front, back] = drawn;
    Ok(Pair { front: read(front)?, back: read(back)? })
}

/// Knickerbockers (cm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knickers {
    pub waist: f64,
    pub hip: f64,
    pub side: f64,
    pub rise: f64,
    /// Round the leg where the band is sewn on, and how far below the knee that is.
    pub band: f64,
    pub below: f64,
    /// More width at the hem of each piece, and whether two darts take it up.
    pub full: f64,
    pub darts: bool,
    pub dart_long: f64,
}

/// Front and back of knickerbockers. Once the darts are closed, or the hem is gathered by what it is wider, it is as long
/// as the band.
pub fn knickers(m: &Knickers) -> Result<Made, TrouserError> {
    let knee = m.rise + KNEE * (m.side - m.rise);
    // The front falls 1 cm lower at the crease, and the back is hollowed as much.
    let drops = [-1.0, 1.0];
    let aims = [-0.5, 0.5].map(|by| 0.5 * m.band + by + m.full);
    let (mut hems, mut found) = ([aims[0], 0.5], None);
    for _ in 0..20 {
        let body = Body { waist: m.waist, hip: m.hip, side: m.side, rise: m.rise, hem: 2.0 * hems[0], shorter: m.side - knee - m.below };
        let rules = Rules { hem: 0.0, knee: 0.0, square: 0.0, back_knee: 1.0, back_hem: hems[1], tilt: 3.5, ..Rules::STANDARD };
        let drawn = block(&body, &rules)?;
        let mut legs = legs(&drawn)?;
        hem::slanted(&mut legs.front, drops[0]);
        hem::slanted(&mut legs.back, drops[1]);
        let off = [aims[0] - legs.front.hem_width(), aims[1] - legs.back.hem_width()];
        let done = off.iter().all(|o| o.abs() < 1e-7);
        found = Some((legs, drawn));
        if done {
            break;
        }
        hems = [hems[0] + off[0], hems[1] + 0.5 * (off[1] - off[0])];
    }
    let (legs, mut drawn) = found.ok_or(TrouserError::NoRoom)?;
    let darts = [&legs.front, &legs.back].map(|l| if m.darts { hem_darts(l, 0.5 * m.full, m.dart_long) } else { vec![] });
    for ((d, l), drop) in drawn.iter_mut().zip([&legs.front, &legs.back]).zip(drops) {
        d.outline = l.write().outline;
        d.crease.nodes.iter_mut().skip(1).for_each(|n| *n = crate::split::moved(*n, n.p - Vec2::new(0.0, drop)));
    }
    Ok(Made { legs, drawn, darts })
}

/// Two darts at the hem of `leg`, on the page: `wide` along the hem and square to it, in the middle of either half.
fn hem_darts(leg: &Leg, wide: f64, long: f64) -> Vec<Line> {
    if wide < 0.1 {
        return vec![];
    }
    let whole = leg.hem.length();
    let one = |share: f64| {
        let [a, b] = [-0.5, 0.5].map(|s| leg.hem.along(share * whole + s * wide).map(|p| p.p));
        let (a, b) = (a?, b?);
        let across = unit(b - a);
        // The hem runs from the inner seam to the side: the leg is on its right.
        let tip = a.midpoint(b) + long * Vec2::new(-across.y, across.x);
        Some(Line::polyline([a, tip, b]).turned(leg.home()))
    };
    [0.25, 0.75].into_iter().filter_map(one).collect()
}

/// Stirrup pants (cm); calf and ankle are measured with their allowance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stirrups {
    pub waist: f64,
    pub hip: f64,
    pub side: f64,
    pub rise: f64,
    pub calf: f64,
    pub ankle: f64,
    /// Side and rise are shorter by this share, which the cloth stretches.
    pub shorter: f64,
    /// Length and width of the stirrup, and how high the instep and the heel are cut out.
    pub strap: f64,
    pub wide: f64,
    pub instep: f64,
    pub heel: f64,
}

/// Front and back of stirrup pants. The hem of each piece goes round its two stirrups and the cut between them.
pub fn stirrups(m: &Stirrups) -> Result<Made, TrouserError> {
    let (side, rise) = (m.side * (1.0 - m.shorter), m.rise * (1.0 - m.shorter));
    let inner = side - rise;
    let calf = 0.5 * KNEE * inner + KNEE * inner + rise;
    let body = Body { waist: m.waist, hip: m.hip, side, rise, hem: m.calf - 2.0, shorter: side - calf };
    let rules = Rules { hem: 0.0, square: 0.0, back_knee: 1.0, back_hem: 1.0, longer: -0.75, ..Rules::STANDARD };
    let mut drawn = block(&body, &rules)?;
    let mut legs = legs(&drawn)?;
    let foot = side - calf;
    for ((leg, more), high) in [&mut legs.front, &mut legs.back].into_iter().zip([-1.0, 1.0]).zip([m.instep, m.heel]) {
        let half = 0.25 * m.ankle + 0.5 * more - 0.5;
        ended(leg, foot, half, m, high)?;
    }
    for (d, l) in drawn.iter_mut().zip([&legs.front, &legs.back]) {
        d.outline = l.write().outline;
        let high = l.hem.line.nodes.get(3).map_or(Point::ZERO, |n| l.home() * n.p);
        d.crease.nodes.iter_mut().skip(1).for_each(|n| *n = crate::split::moved(*n, pt(n.p.x, high.y)));
    }
    Ok(Made { legs, drawn, darts: [vec![], vec![]] })
}

/// The leg led on from the calf, where it ends now, to the ankle `foot` lower and `half` from the crease, and on into the stirrup.
fn ended(leg: &mut Leg, foot: f64, half: f64, m: &Stirrups, high: f64) -> Result<(), TrouserError> {
    let y = leg.hem_height() + foot;
    if half < m.wide + 0.5 || high > foot || leg.hem_width() < 2.0 * half {
        return Err(TrouserError::NoRoom);
    }
    let low = y + m.strap;
    let down = Vec2::new(0.0, 1.0);
    let on = |seam: &Run, x: f64| {
        let ankle = pt(x, y);
        let way = unit(unit(ankle - seam.end()) + down);
        seam.clone().then(Run::bent(seam.end(), seam.into_end(), ankle, way, None)).then(Run::straight([ankle, pt(x, low)], None))
    };
    let (inseam, side) = (on(&leg.inseam, half), on(&leg.side.back(), -half).back());
    let x = half - m.wide;
    let top = pt(0.0, y - high);
    let arch = |from: Point, out: Vec2, to: Point, into: Vec2, [a, b]: [f64; 2]| Run::curve(from, from + a * out, to - b * into, to, None);
    let (up, left) = (Vec2::new(0.0, -1.0), Vec2::new(-1.0, 0.0));
    let reach = [0.55 * high, 0.6 * x];
    leg.hem = Run::straight([inseam.end(), pt(x, low), pt(x, y)], None)
        .then(arch(pt(x, y), up, top, left, reach))
        .then(arch(top, left, pt(-x, y), down, [reach[1], reach[0]]))
        .then(Run::straight([pt(-x, y), pt(-x, low), side.start()], None));
    leg.hem.line.nodes.iter_mut().skip(3).take(1).for_each(|n| n.smooth = true);
    (leg.inseam, leg.side) = (inseam, side);
    if crate::shape::crosses_itself(&leg.outline()) { Err(TrouserError::NoRoom) } else { Ok(()) }
}
