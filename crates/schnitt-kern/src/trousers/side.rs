//! The side seam moved from the front to the back or the other way, by more or less at the waist, the hip and the hem.

use kurbo::{Affine, Vec2};

use super::legs::Pair;
use super::opened::evened;
use super::run::{Run, solved};
use super::waist::{Dart, Waist};
use super::{Leg, TrouserError, even_hems, lengths, set_hem};

/// A dart stays at least this far from the new side seam (cm).
const CLEAR: f64 = 1.5;

/// How far the side seam moves to the back at each height; less than 0 is to the front (cm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moves {
    pub waist: f64,
    pub hip: f64,
    pub hem: f64,
}

impl Moves {
    /// The side seam of `leg` moved to the right, times `way`; its upper end goes by `top`.
    fn side(&self, leg: &Leg, way: f64, top: Vec2) -> Run {
        let (high, seat, low) = (leg.side.end().y, leg.seat(), leg.hem_height());
        leg.side.bent_by(|p| {
            let above = ((seat - p.y) / (seat - high).max(1.0)).clamp(0.0, 1.0).powi(2);
            let below = ((p.y - seat) / (low - seat).max(1.0)).clamp(0.0, 1.0);
            let level = Vec2::new(way * (self.hip + (self.hem - self.hip) * below), 0.0);
            (1.0 - above) * level + above * top
        })
    }
}

impl Pair {
    /// The side seam moved by `by`: what one piece loses the other one gets. The waist and the leg stay as wide, and
    /// the seams as long beside each other as they were.
    pub fn side_moved(mut self, by: Moves) -> Result<Self, TrouserError> {
        let bad = TrouserError::NoRoom;
        let before = [lengths(&self.front), lengths(&self.back)];
        let to_back = by.waist >= 0.0;
        let far = by.waist.abs();
        let more = if to_back { before[0][0] - before[1][0] } else { before[1][0] - before[0][0] };
        let (gives, gets) = if to_back { (&mut self.back, &mut self.front) } else { (&mut self.front, &mut self.back) };
        let way = if to_back { 1.0 } else { -1.0 };
        // One keeps its waistline as far as it goes.
        let mut waist = gives.parts_of_waist();
        shorten(&mut waist, far)?;
        let to = waist.seams.first().map(Run::start).ok_or(bad)? - gives.side.end();
        gives.side = by.side(gives, way, to);
        gives.waist = waist.edge(gives.dart_legs());
        let want = gives.side.length() + more;
        given(gets, far, want, |leg, top| by.side(leg, -way, top))?;
        self.sewn(before)
    }

    /// What lies in front between the side seam and a straight line, from `waist` cm beside it at the waist to the seam `low` cm
    /// below the crotch, goes to the back. Both together are as wide as before at every height.
    pub fn side_slanted(mut self, waist: f64, low: f64) -> Result<Self, TrouserError> {
        let bad = TrouserError::NoRoom;
        let before = [lengths(&self.front), lengths(&self.back)];
        let (front, back) = (&mut self.front, &mut self.back);
        let foot = front.crotch().y + low;
        let at = front.side.at_height(foot).ok_or(TrouserError::TooShort)?;
        let mut parts = front.parts_of_waist();
        shorten(&mut parts, waist)?;
        let top = parts.seams.first().map(Run::start).ok_or(bad)?;
        let (below, above) = front.side.split(&at);
        let line = Run::straight([at.p, top], front.side.last());
        let wide = |y: f64| {
            let y = y.clamp(top.y.max(above.end().y), at.p.y);
            let x = at.p.x + (at.p.y - y) / (at.p.y - top.y) * (top.x - at.p.x);
            above.at_height(y).map_or(0.0, |p| (x - p.p.x).max(0.0))
        };
        front.side = below.then(line);
        front.waist = parts.edge(front.dart_legs());
        let want = front.side.length() + before[1][0] - before[0][0];
        let foot = back.side.at_height(foot).ok_or(bad)?;
        given(back, waist, want, |leg, top| {
            let (below, above) = leg.side.split(&foot);
            let (low, high) = (foot.p.y, leg.side.end().y);
            let more = top + Vec2::new(wide(high), 0.0);
            below.then(above.bent_by(|p| {
                let up = ((low - p.y) / (low - high)).clamp(0.0, 1.0);
                Vec2::new(-wide(p.y), 0.0) + up * up * more
            }))
        })?;
        self.sewn(before)
    }

    fn sewn(mut self, before: [[f64; 2]; 2]) -> Result<Self, TrouserError> {
        let bad = TrouserError::NoRoom;
        for leg in [&mut self.front, &mut self.back] {
            let (side, inseam) = (leg.side.clone(), leg.inseam.clone());
            set_hem(leg, side, inseam);
        }
        even_hems(&self.front, &mut self.back, before)?;
        for leg in [&mut self.front, &mut self.back] {
            leg.fit_lines();
            if crate::shape::crosses_itself(&leg.outline()) {
                return Err(bad);
            }
        }
        Ok(self)
    }
}

/// The waistline of `leg` goes on over its end by `far`, a little higher or lower, so that the side seam gets as long as
/// `want`. `side` draws that seam for how far its upper end goes.
fn given(leg: &mut Leg, far: f64, want: f64, side: impl Fn(&Leg, Vec2) -> Run) -> Result<(), TrouserError> {
    let bad = TrouserError::NoRoom;
    if far < 1e-9 {
        leg.side = side(leg, Vec2::ZERO);
        return Ok(());
    }
    leg.cut_darts();
    let (end, out) = (leg.side.end(), -leg.waist.out());
    let made = |a: f64| side(leg, far * (Affine::rotate(a) * out.to_point()).to_vec2());
    let turn = solved(-0.5, 0.5, |a| made(a).length() - want).unwrap_or(0.0);
    let side = made(turn);
    let long = leg.waist.length() + far;
    let mut on = Run::straight([side.end(), end], leg.waist.first()).then(leg.waist.clone());
    evened(&mut on, end);
    leg.waist = on.back().with_length(long).ok_or(bad)?.back();
    leg.side = side;
    let top = leg.waist.start();
    if let Some(n) = leg.side.line.nodes.last_mut() {
        *n = crate::split::moved(*n, top);
    }
    Ok(())
}

/// Take `by` cm off `waist` at the side. Darts that are in the way slide on towards the centre.
fn shorten(waist: &mut Waist, by: f64) -> Result<(), TrouserError> {
    let bad = TrouserError::NoRoom;
    let missing = by + CLEAR - waist.seams.first().map_or(0.0, Run::length);
    if missing > 0.0 && by > 0.0 {
        for i in (0..waist.darts.len()).rev() {
            slide(waist, i, missing).ok_or(bad)?;
        }
    }
    let first = waist.seams.first_mut().ok_or(bad)?;
    if first.length() < by + 0.5 {
        return Err(bad);
    }
    *first = first.split_along(by).1;
    Ok(())
}

/// The dart `i` moved by `by` along the waist to the centre. The edge closes up behind it, so the waist stays as long.
fn slide(waist: &mut Waist, i: usize, by: f64) -> Option<()> {
    let dart = *waist.darts.get(i)?;
    let behind = waist.seams.get(i + 1).filter(|r| r.length() > by + CLEAR)?;
    let (passed, rest) = behind.split_along(by);
    let on = passed.end() - dart.b;
    let passed = passed.moved(dart.a - dart.b);
    *waist.darts.get_mut(i)? = Dart { a: passed.end(), tip: dart.tip + on, b: rest.start() };
    let before = waist.seams.get_mut(i)?;
    *before = before.clone().then(passed);
    *waist.seams.get_mut(i + 1)? = rest;
    Some(())
}
