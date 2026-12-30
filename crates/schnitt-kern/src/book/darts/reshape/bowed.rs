//! The seam between a back and its side piece led in a bow over the back. What the back loses goes to the side piece,
//! whose upper part turns until both sides of the seam are equally long.

use kurbo::{Affine, Point, Vec2};

use crate::book::darts::shared::{Base, Res, replaced_segments};
use crate::book::shape::torso::moved_on;
use crate::book::{Change, NO_ROOM, Outcome, Taken, Unit, Work};
use crate::closed::open_darts;
use crate::lay_on::run::{at, between, chain, close, curve, cut, end, far_along, hit, long, pulled_at_start, solve, start, straight};
use crate::measure::{Seam, directions, seam_line, seams};
use crate::shape::{Line, backwards, crosses_itself, inside};
use crate::split::crossings;

const LEAVES: &str = "The new seam leaves the back. Make the measures smaller";
const AT_WAIST: &str = "Click the seam of the back at the height of the waist";
/// The seam goes on over a corner flatter than this (its cosine).
const FLAT: f64 = 0.8;
/// The seam is at least this long above and below the waist (cm).
const LEAST: f64 = 5.0;
/// Seams that are sewn together differ by no more than this (cm).
const APART: f64 = 3.0;
/// The upper part of the side piece turns at most this far (radians).
const TURN: f64 = 0.25;

/// A piece with the seam from the armhole to the hem, and the rest of its outline from there on.
struct Half {
    seam: Line,
    rest: Line,
    /// From the seam into the piece, square to the seam as a whole.
    within: Vec2,
}

impl Half {
    /// The seam number `clicked`, with the one that goes on over a flat corner before or behind it.
    fn of(outline: &Line, clicked: usize, [before, behind]: [bool; 2]) -> Res<Self> {
        let all = seams(outline);
        let n = all.len();
        let seam = |i: usize| all.get(i % n.max(1)).copied().ok_or(NO_ROOM);
        let flat = |i: usize| matches!(directions(outline, i), (Some(a), Some(b)) if a.normalize().dot(b.normalize()) > FLAT);
        let s = seam(clicked)?;
        if n < 4 || before && !flat(s.from) || behind && !flat(s.to % outline.nodes.len()) {
            return Err(NO_ROOM.into());
        }
        let count = outline.nodes.len();
        let i = if before { seam(clicked + n - 1)?.from } else { s.from } % count;
        let k = if behind { seam(clicked + 1)?.to } else { s.to } % count;
        let (mut seam, mut rest) = (between(outline, i, k), between(outline, k, i));
        // The armhole is hollow, the hem is not.
        let there = |p: Point| {
            let all = seams(outline).into_iter().map(|s| between(outline, s.from % count, s.to % count));
            let next = all.into_iter().find(|s| (start(s).distance(p) < 1e-6 || end(s).distance(p) < 1e-6) && !on(&seam, s));
            next.map_or(0.0, |s| long(&s) / start(&s).distance(end(&s)).max(0.01))
        };
        let (a, b) = (there(start(&seam)), there(end(&seam)));
        if (a - b).abs() < 0.005 {
            return Err("One end of this seam must be at the armhole and the other one at the hem".into());
        }
        if a < b {
            (seam, rest) = (backwards(&seam), backwards(&rest));
        }
        let v = (end(&seam) - start(&seam)).normalize();
        let middle = at(&seam, 0.5 * long(&seam)).ok_or(NO_ROOM)?;
        let side = Vec2::new(-v.y, v.x);
        let within = if inside(&outline.to_path(), middle + side * 0.2) { side } else { -side };
        Ok(Self { seam, rest, within })
    }

    /// The rest divided where the hem ends.
    fn hem(&self, outline: &Line) -> Res<[Line; 2]> {
        let first = seams(outline).into_iter().flat_map(|s| [(s.start, s.end), (s.end, s.start)]);
        let from = start(&self.rest);
        let to = first.filter(|(a, _)| a.distance(from) < 1e-6).map(|(_, b)| far_along(&self.rest, b)).filter(|cm| *cm > 1e-3);
        cut(&self.rest, to.min_by(f64::total_cmp).ok_or(NO_ROOM)?).ok_or_else(|| NO_ROOM.into())
    }
}

/// Is `part` a part of `line`?
fn on(line: &Line, part: &Line) -> bool {
    at(part, 0.5 * long(part)).and_then(|p| line.nearest(p)).is_some_and(|n| n.distance < 1e-6)
}

/// From `a` through `p`, where it runs like the straight way, to `b` and on along `on`.
fn bow(a: Point, p: Point, b: Point, on: Vec2) -> Line {
    let (u, v) = ((b - a).normalize(), (p - a).normalize());
    chain(&[&curve(a, 2.0 * u.dot(v) * v - u, p, u), &curve(p, u, b, on)])
}

/// The motion that takes `a` to `b`, the direction `u` to `v` and the side `m` of `u` to the side `n` of `v`.
fn onto((a, u, m): (Point, Vec2, Vec2), (b, v, n): (Point, Vec2, Vec2)) -> Affine {
    let square = |u: Vec2, m: Vec2| (m - m.dot(u) * u).normalize();
    let (m, n) = (square(u, m), square(v, n));
    let frame = |o: Point, u: Vec2, m: Vec2| Affine::new([u.x, u.y, m.x, m.y, o.x, o.y]);
    frame(b, v, n) * frame(a, u, m).inverse()
}

pub(super) fn seam(w: &Work<'_>) -> Res<Outcome> {
    let ((b, _), (s, _)) = (w.taken(0).ok_or(NO_ROOM)?, w.taken(1).ok_or(NO_ROOM)?);
    if b.piece == s.piece {
        return Err("Back and side piece must be two pieces".into());
    }
    let base = |t: &Taken| -> Res<(Base<'_>, usize)> {
        let base = Base::new(w, t.piece, &[])?;
        let near = |s: &Seam| seam_line(&base.piece.outline, s).nearest(t.at).map_or(f64::INFINITY, |n| n.distance);
        let far = seams(&base.piece.outline).iter().map(near).enumerate().min_by(|a, b| a.1.total_cmp(&b.1));
        Ok((base, far.ok_or(NO_ROOM)?.0))
    };
    let ((back, one), (side, two)) = (base(b)?, base(s)?);
    // A seam with a corner at the waist is two. The click tells it, and on the side piece the length does.
    let line = &back.piece.outline;
    let s = *seams(line).get(one).ok_or(NO_ROOM)?;
    let at_end = [s.start, s.end].map(|p| p.distance(b.at) < LEAST);
    let old = Half::of(line, one, at_end).map_err(|_| AT_WAIST)?;
    let line = &side.piece.outline;
    let ways = [[false, false], [true, false], [false, true], [true, true]];
    let all = ways.into_iter().filter_map(|more| Half::of(line, two, more).ok());
    let off = |h: &Half| (long(&h.seam) - long(&old.seam)).abs();
    let own = all.min_by(|a, b| off(a).total_cmp(&off(b))).filter(|h| off(h) < APART);
    let own = own.ok_or("These two seams are not equally long: click the seams that are sewn together")?;
    let up = far_along(&old.seam, b.at);
    let low = long(&old.seam) - up;
    if up < LEAST || low < LEAST || long(&own.seam) - low < LEAST {
        return Err(AT_WAIST.into());
    }

    // The new edge of the back.
    let (top, waist, foot) = (start(&old.seam), at(&old.seam, up).ok_or(NO_ROOM)?, end(&old.seam));
    let [hem, _] = old.hem(&back.piece.outline)?;
    if w.get("atHem") > long(&hem) - 1.0 {
        return Err(LEAVES.into());
    }
    let new_waist = waist + old.within * w.get("inward");
    let [_, rest] = cut(&old.rest, w.get("atHem")).ok_or(LEAVES)?;
    let new_foot = start(&rest);
    let (chord, down) = ((new_waist - top).normalize(), (new_foot - new_waist).normalize());
    let square = (old.within - old.within.dot(chord) * chord).normalize();
    let high = 0.5 * top.distance(new_waist) - w.get("bowUp");
    if high < 1.0 {
        return Err(LEAVES.into());
    }
    let over = top + chord * high + square * w.get("bow");
    let upper = bow(top, over, new_waist, down);
    let edge = chain(&[&upper, &straight(new_waist, new_foot)]);
    let new_back = close(&[&edge, &rest]);
    if crosses_itself(&new_back) || crossings(&edge, &old.rest).iter().any(|p| p.distance(top) > 0.05 && p.distance(new_foot) > 0.05) {
        return Err(LEAVES.into());
    }

    // The same strip beside the side piece, below the waist first.
    let [above, _] = cut(&own.seam, long(&own.seam) - low).ok_or(NO_ROOM)?;
    let (top_s, waist_s, foot_s) = (start(&own.seam), end(&above), end(&own.seam));
    let dir = |a: Point, b: Point| (b - a).normalize();
    let below = onto((waist, dir(waist, foot), old.within), (waist_s, dir(waist_s, foot_s), -own.within));
    let above_it = onto((waist, dir(waist, top), old.within), (waist_s, dir(waist_s, top_s), -own.within));
    let to_waist = below * new_waist;
    let flared = below * new_foot - own.within * w.get("flare");
    let to_foot = to_waist + dir(to_waist, flared) * new_waist.distance(new_foot);

    // The upper part turns about the place where the waist meets the other seam.
    let pivot = hit(&own.rest, waist_s + own.within * 0.5, own.within).ok_or(NO_ROOM)?;
    let [under, beyond] = cut(&own.rest, pivot).ok_or(NO_ROOM)?;
    let pin = start(&beyond);
    if open_darts(line).iter().any(|d| d.ends.iter().any(|e| straight(*e, d.tip).nearest(pin).is_some_and(|n| n.distance < 0.05))) {
        return Err("A dart is in the way at the waist of the side piece".into());
    }
    let led = |angle: f64| {
        let turn = Affine::rotate_about(angle, pin);
        (turn, bow(turn * top_s, turn * (above_it * over), to_waist, dir(to_waist, to_foot)))
    };
    let angle = solve(|a| Some(long(&led(a).1) - long(&upper)), 0.0, 0.005, [-TURN, TURN]);
    let (turn, upper_s) = led(angle.ok_or("The side piece can't be turned so far that both seams are equally long")?);
    let [hem, _] = own.hem(line)?;
    let [_, on] = cut(&under, long(&hem)).ok_or(NO_ROOM)?;
    let hem = pulled_at_start(&hem, to_foot - foot_s);
    let edge_s = chain(&[&upper_s, &straight(to_waist, to_foot)]);
    let new_side = close(&[&edge_s, &hem, &on, &beyond.turned(turn)]);
    if crosses_itself(&new_side) {
        return Err("The new seam does not fit on the side piece. Make the measures smaller".into());
    }

    let mut out = Outcome::default();
    out.say("Seam of the first piece", long(&old.seam), Unit::Cm);
    out.say("Seam of the second piece", long(&own.seam), Unit::Cm);
    out.say("New seam of the piece that got wider", long(&edge_s), Unit::Cm);
    out.say("New seam of the other piece", long(&edge), Unit::Cm);
    out.say("Upper part of the side piece turned at the seam by", waist_s.distance(turn * waist_s), Unit::Cm);
    out.changes.push(Change {
        piece: back.index,
        segments: replaced_segments(&new_back, &back.given.piece.outline),
        inner: Some(back.inner(&new_back)),
        outline: Some(new_back),
        notches: vec![new_waist],
        ..Change::default()
    });
    let level = straight(waist_s, pin);
    let [_, lower] = cut(&own.seam, long(&own.seam) - low).ok_or(NO_ROOM)?;
    let parts = [(close(&[&above, &level, &beyond]), turn), (close(&[&lower, &under, &backwards(&level)]), Affine::IDENTITY)];
    let mut change = moved_on(&side, new_side, &parts);
    change.notches = vec![to_waist];
    out.changes.push(change);
    out.notes.push("Round the seam at the front of the side piece at the waist, and the armhole over both pieces");
    Ok(out)
}
