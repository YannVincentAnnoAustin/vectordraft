//! The front of a drawn-on bat sleeve for a fuller bust: longer at the bust, with a dart that opens at the
//! shoulder. Its seam under the arm stays as long as at the back.

use kurbo::{Affine, Point};

use super::drawn::Added;
use super::kind::{Key, Measures};
use super::made::{Joint, Role};
use super::parts::Draft;
use super::run::{arrives, at, chain, close, cut, end, far_along, hit, leaves, long, right, solve, start, straight};
use super::side::Torso;
use crate::shape::{Line, backwards};

/// Where the piece is cut through to the bust point.
pub(super) struct Bust {
    /// How far the cut from the centre is along the edge from the side to the neck, and the one from the shoulder
    /// along the upper edge.
    centre: f64,
    pub shoulder: f64,
    point: Point,
    /// How far along the seam under the arm the place is around which the sleeve turns.
    turns: f64,
}

/// The bust point on the front whose edge from the side to the neck is `rest`.
pub(super) fn bust(body: &Torso, new: &Added, rest: &Line, m: &Measures) -> Option<Bust> {
    let level = body.neck() + body.down * m.get(Key::Bust);
    let centre = hit(rest, level, -body.out)?;
    let point = at(rest, centre)? + body.out * m.get(Key::BustOut);
    let shoulder = hit(&new.upper, point, -body.down).filter(|s| *s > 1.0 && *s < long(&body.shoulder) + 5.0)?;
    let turns = hit(&new.under, point, new.corner - point).filter(|t| *t > 1.0 && *t < long(&new.under) - 1.0)?;
    // The bust point needs room before the seam under the arm.
    (at(&new.under, turns)?.distance(point) > 4.0).then_some(Bust { centre, shoulder, point, turns })
}

/// The front cut from the centre and from the shoulder to the bust point, and from there to the seam under the
/// arm: the upper part at the centre goes up by `cm`, and the one with the sleeve turns until it is open by as
/// much at the bust point.
pub(super) fn fuller(body: &Torso, new: &Added, rest: &Line, b: &Bust, cm: f64) -> Option<Draft> {
    let [low, high] = cut(rest, b.centre)?;
    let [inner, outer] = cut(&new.upper, b.shoulder)?;
    let [first, second] = cut(&new.under, b.turns)?;
    let pivot = end(&first);
    let up = Affine::translate(-body.down * cm);
    let angle = 2.0 * (cm / (2.0 * pivot.distance(b.point))).asin();
    let turned = [angle, -angle].map(|a| Affine::rotate_about(a, pivot));
    let turn = turned.into_iter().min_by(|p, q| (*p * b.point).to_vec2().dot(body.down).total_cmp(&(*q * b.point).to_vec2().dot(body.down)))?;
    let (high, inner, outer, hem) = (high.turned(up), inner.turned(up), outer.turned(turn), new.hem.turned(turn));
    let under = evened(&first, &second.turned(turn))?;
    // The tip lies between the two bust points, as far from one end of the dart as from the other.
    let (a, z) = (end(&inner), start(&outer));
    let across = (z - a).normalize();
    let near = (up * b.point).midpoint(turn * b.point);
    let tip = near - across * (near - a.midpoint(z)).dot(across);
    let open = (z - a).dot(body.out) > 0.3;
    let dart = Line::polyline([a, tip, z]);
    let longer = straight(end(&low), start(&high));
    let outline = close(&[&high, &inner, &dart, &outer, &hem, &backwards(&under), &new.side, &low, &longer]);
    let end_of_shoulder = if long(&body.shoulder) > b.shoulder { turn * body.tip() } else { up * body.tip() };
    let seams = vec![(Joint::Shoulder, inner), (Joint::UpperArm, outer), (Joint::UnderArm, under.clone()), (Joint::Side, new.side.clone())];
    open.then(|| Draft::new(Role::Front, outline, vec![end_of_shoulder, start(&under)], seams))
}

/// Two lines that meet with a corner as one curve that is as long as both.
fn evened(first: &Line, second: &Line) -> Option<Line> {
    let whole = long(first) + long(second);
    let way = (arrives(first) + leaves(second)).normalize();
    let out = right(way);
    let made = |x: f64| {
        let (mut a, mut b) = (first.clone(), second.clone());
        let p = end(first) + out * x;
        if let (Some(n), Some(k)) = (a.nodes.last_mut(), b.nodes.first_mut()) {
            let (before, after) = (n.p.distance(n.h_in), k.p.distance(k.h_out));
            (n.p, n.h_in, n.h_out) = (p, p - way * before.max(1.0), p);
            (k.p, k.h_in, k.h_out) = (p, p, p + way * after.max(1.0));
        }
        chain(&[&a, &b])
    };
    let x = solve(|x| Some(long(&made(x)) - whole), 0.0, 0.1, [-2.0, 2.0])?;
    Some(made(x)).filter(|l| far_along(l, end(second)) > 0.0)
}
