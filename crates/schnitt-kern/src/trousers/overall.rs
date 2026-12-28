//! An overall: a bodice set on trousers, with or without more length at the waist.

use kurbo::{Affine, Point, Vec2};

use super::legs::Pair;
use super::run::{Run, pt, unit};
use super::{Leg, TrouserError};
use crate::over::Seams;
use crate::shape::{Line, Piece, backwards};

/// Half a bodice: its waist from the side to the centre, and the edge from the side seam round to the waist at
/// the centre.
#[derive(Clone, Debug)]
pub struct Bodice {
    /// The side seam up from the waist.
    side: Run,
    /// From the upper end of the side seam round the armhole, the shoulder and the neck.
    rest: Run,
    /// Down the centre to the waist.
    centre: Run,
    /// The legs of the darts at the waist.
    darts: Vec<Line>,
}

impl Bodice {
    /// The bodice whose waist is, or has, seam number `seam`. Its centre is the longer one of the seams beside it.
    pub fn read(piece: &Piece, seam: usize) -> Result<Self, TrouserError> {
        let bad = TrouserError::NoWaist;
        let line = &piece.outline;
        let all = Seams::of(line);
        let count = all.all.len();
        if !line.closed || count < 4 || seam >= count || all.is_leg(seam) {
            return Err(bad);
        }
        let (mut first, mut last) = (seam, seam);
        let mut darts = vec![];
        for _ in 0..count {
            let mut step = |at: &mut usize, on: bool| {
                if let Some((d, next)) = all.beyond(*at, on) {
                    let ends = [all.all.get(d.corner).map(|s| s.start), all.all.get((d.corner + 1) % count).map(|s| s.end)];
                    if let [Some(a), Some(b)] = ends {
                        darts.push(Line::polyline([a, d.tip, b]));
                    }
                    *at = next;
                }
            };
            step(&mut first, false);
            step(&mut last, true);
        }
        let (before, after) = ((first + count - 1) % count, (last + 1) % count);
        let long = |i: usize| all.all.get(i).map_or(0.0, |s| s.length);
        let stretch = |a: usize, b: usize| {
            let (Some(a), Some(b)) = (all.all.get(a), all.all.get(b)) else { return Run::default() };
            Run::of(crate::measure::seam_line(line, &crate::measure::Seam { from: a.from, to: b.to, ..*a }), None)
        };
        let around = |a: usize, b: usize| if (a + 1) % count == b { None } else { Some(stretch((a + 1) % count, (b + count - 1) % count)) };
        let trim = |mut r: Run| {
            if let Some(n) = r.line.nodes.first_mut() {
                *n = n.without_in();
            }
            if let Some(n) = r.line.nodes.last_mut() {
                *n = n.without_out();
            }
            r
        };
        // Along the outline: waist, `after`, the rest, `before`.
        let rest = around(after, before).ok_or(bad)?;
        let (side, rest, centre) = if long(before) >= long(after) {
            (stretch(after, after), rest, stretch(before, before))
        } else {
            let turned = |r: Run| Run { line: backwards(&r.line), ..r };
            (turned(stretch(before, before)), turned(rest), turned(stretch(after, after)))
        };
        Ok(Self { side: trim(side), rest: trim(rest), centre: trim(centre), darts })
    }

    fn turned(&self, by: Affine) -> Self {
        let turned = |r: &Run| r.turned(by);
        Self {
            side: turned(&self.side),
            rest: turned(&self.rest),
            centre: turned(&self.centre),
            darts: self.darts.iter().map(|l| l.turned(by)).collect(),
        }
    }
}

/// How the bodice is set on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Set {
    /// More length at the waist in front and behind.
    pub longer: [f64; 2],
    /// The side is taken in at the waist by so much.
    pub taken: f64,
}

/// A part of an overall, in the frame of its leg.
#[derive(Clone, Debug, PartialEq)]
pub struct Whole {
    pub outline: Run,
    /// The darts at the waist, and the line where the waist is.
    pub darts: Vec<Line>,
    pub waist: Line,
    /// From the armhole to the hem.
    pub side: f64,
    /// The centre from the neck to the crotch.
    pub centre: f64,
}

/// The motion that lays the waist of `b` over the one of `leg`, the centres on each other.
fn laid(b: &Bodice, leg: &Leg, longer: f64, front: bool) -> Affine {
    let (s, c) = (b.side.start(), b.centre.end());
    let (top, side) = (leg.centre.start(), leg.side.end());
    // From the page's side of the bodice to the leg's: the side on the left and the neck above.
    let x = unit(c - s);
    let mut up = Vec2::new(x.y, -x.x);
    if (b.centre.start() - c).dot(up) < 0.0 {
        up = -up;
    }
    let level = Affine::new([x.x, -up.x, x.y, -up.y, -c.to_vec2().dot(x), c.to_vec2().dot(up)]);
    let centre = level * b.centre.start() - level * c;
    let (turn, to) = if front {
        // In front the centre stands upright over its place at the seat line.
        let x = leg.centre.at_height(leg.seat()).map_or(top.x, |p| p.p.x);
        (Affine::rotate(-centre.x.atan2(-centre.y)), pt(x, top.y - longer))
    } else {
        let waist = unit(top - side);
        (Affine::rotate(waist.y.atan2(waist.x)), top + longer * Vec2::new(waist.y, -waist.x))
    };
    Affine::translate(to.to_vec2()) * turn * level
}

/// Where the new side seam passes the waist, and the bodice as it lies.
struct Placed {
    bodice: Bodice,
    waist: Point,
}

fn whole(leg: &Leg, p: &Placed, out: f64) -> Result<Whole, TrouserError> {
    let b = &p.bodice;
    let seat = leg.seat();
    let at = |r: &Run| r.at_height(seat).ok_or(TrouserError::NoRoom);
    let (below, _) = leg.side.split(&at(&leg.side)?);
    let (_, crotch) = leg.centre.split(&at(&leg.centre)?);
    let w = p.waist - Vec2::new(out, 0.0);
    let (s, u) = (below.end(), b.side.end());
    let way = unit(unit(w - s) + unit(u - w));
    let first = below.into_end();
    let side = below.then(Run::bent(s, first, w, way, leg.side.last())).then(Run::bent(w, way, u, unit(u - w), None));
    let from = b.centre.end();
    let centre = b.centre.clone().then(Run::bent(from, b.centre.into_end(), crotch.start(), crotch.out(), leg.centre.first())).then(crotch);
    let (long, high) = (side.length(), centre.length());
    let mut outline = b.rest.clone().then(centre).then(leg.inseam.clone()).then(leg.hem.clone()).then(side);
    let nodes = &mut outline.line.nodes;
    if let (Some(l), Some(f)) = (nodes.pop(), nodes.first_mut()) {
        f.h_in = f.p + (l.h_in - l.p);
    }
    outline.line.closed = true;
    let mut darts: Vec<Line> = leg.darts().iter().map(|d| Line::polyline([d.a, d.tip, d.b])).collect();
    darts.extend(b.darts.iter().cloned());
    if crate::shape::crosses_itself(&outline.line) {
        return Err(TrouserError::NoRoom);
    }
    Ok(Whole { outline, darts, waist: Line::polyline([w, from]), side: long, centre: high })
}

/// Set the halves of a bodice on the front and the back of trousers. The sides are drawn anew from the armhole to the
/// seat line, equally long in front and behind, but for what they differed by before.
pub fn overall(pair: &Pair, bodice: [&Bodice; 2], how: &Set) -> Result<[Whole; 2], TrouserError> {
    let place = |leg: &Leg, b: &Bodice, longer: f64, front: bool| {
        let bodice = b.turned(laid(b, leg, longer, front));
        let (s, t) = (leg.side.end(), bodice.side.start());
        let waist = pt(s.x.min(t.x) + how.taken, 0.5 * (s.y + t.y));
        Placed { bodice, waist }
    };
    let [f, b] = bodice;
    let front = whole(&pair.front, &place(&pair.front, f, how.longer[0], true), 0.0)?;
    let there = place(&pair.back, b, how.longer[1], false);
    let differ = pair.back.side.length() - pair.front.side.length() + b.side.length() - f.side.length();
    let target = front.side + differ;
    // The way over the waist gets longer the farther in it lies, and shorter towards the straight one.
    let mut back = whole(&pair.back, &there, 0.0)?;
    let missing = |w: &Whole| target - w.side;
    let (mut low, mut high) = (0.0, 0.0);
    let step = if missing(&back) > 0.0 { -0.25 } else { 0.25 };
    let first = missing(&back).signum();
    for _ in 0..16 {
        high += step;
        let next = whole(&pair.back, &there, high)?;
        if missing(&next).signum() != first {
            for _ in 0..50 {
                let m = 0.5 * (low + high);
                back = whole(&pair.back, &there, m)?;
                if missing(&back).signum() == first { low = m } else { high = m }
            }
            break;
        }
        low = high;
    }
    Ok([front, back])
}
