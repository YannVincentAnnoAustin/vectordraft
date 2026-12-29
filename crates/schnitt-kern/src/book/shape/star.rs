//! Half a front or back cut from the tip of its shoulder dart to the centre, the armhole and the hem, and laid
//! anew: the upper centre moves, the upper side turns with it until the armhole is as far open as wanted, and
//! the lower side turns out at the hem. What that leaves of the shoulder dart stays, or goes into the shoulder.

use std::f64::consts::PI;

use kurbo::{Affine, Point, Vec2};

use super::torso::{Role, Torso, bare};
use crate::book::NO_ROOM;
use crate::book::darts::shared::Res;
use crate::closed::OpenDart;
use crate::lay_on::run::{arrives, at, chain, close, curve, cut, end, far_along, leaves, long, pulled_at_start, start, straight};
use crate::shape::{Line, Node};
use crate::smooth::{ROUNDNESS, Way, two_lines};

/// The armhole and the hem are drawn anew this far from where they were opened (cm).
const BLEND: f64 = 5.0;
/// A dart narrower than this is none (cm).
const NARROW: f64 = 0.05;
/// Where the notch of an armhole is without one on the piece, as a part of its length from the underarm.
const NOTCH: f64 = 0.33;

const TOO_MUCH: &str = "The shoulder dart is too small for that: open less at the armhole or at the hem";

/// Where the piece is cut.
pub struct Cuts {
    pub tip: Point,
    /// The shoulder dart from its leg at the neck to the other one, or twice the place on the shoulder where one opens.
    pub mouth: [Point; 2],
    /// On the armhole: where the upper part ends and where the lower one begins.
    pub arm: [Point; 2],
}

/// What becomes of the shoulder dart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rest {
    /// It stays a dart, no longer than this, and the shoulder gets this much wider at its outer leg.
    Dart(f64, f64),
    /// No dart: the shoulder gets wider.
    Wider,
    /// No dart: the shoulder keeps its width and the armhole moves in.
    Armhole,
}

pub struct How {
    /// How the upper centre moves.
    pub upper: Affine,
    /// How far the upper side lies over the upper centre at the tip.
    pub over: f64,
    /// How far the armhole opens.
    pub arm: f64,
    /// How far the hem opens, and the point it turns around.
    pub hem: f64,
    pub about: Point,
    /// What is taken off at the side seam at the hem, below this height.
    pub side: f64,
    pub below: Option<f64>,
    pub rest: Rest,
}

/// The piece laid anew, on the common drawing.
pub struct Star {
    pub line: Line,
    pub parts: Vec<(Line, Affine)>,
    /// What was left of the dart before anything became of it (cm).
    pub left: f64,
    pub centre: f64,
    pub armhole: f64,
    /// The shoulder with its dart closed.
    pub shoulder: f64,
    pub side: f64,
    pub hem: f64,
}

/// Where the notch of the armhole is, from the underarm up along it.
pub fn notch(t: &Torso<'_>) -> f64 {
    let hole = t.run(Role::Armhole);
    let whole = long(&hole);
    let known = t.base.given.notches.iter().map(|p| t.to * *p).filter(|p| hole.nearest(*p).is_some_and(|n| n.distance < 0.3));
    let known = known.map(|p| 1.0 - far_along(&hole, p) / whole).filter(|s| (0.1..0.62).contains(s));
    known.min_by(|a, b| (a - NOTCH).abs().total_cmp(&(b - NOTCH).abs())).unwrap_or(NOTCH) * whole
}

/// The place `cm` from the underarm up along the armhole.
pub fn up_armhole(t: &Torso<'_>, cm: f64) -> Res<Point> {
    let hole = t.run(Role::Armhole);
    at(&hole, long(&hole) - cm).ok_or_else(|| "The armhole is too short for that".into())
}

/// The ends of a dart from the neck on.
pub fn mouth(t: &Torso<'_>, d: &OpenDart) -> [Point; 2] {
    let run = t.run(Role::Shoulder);
    if far_along(&run, d.ends[0]) <= far_along(&run, d.ends[1]) { d.ends } else { [d.ends[1], d.ends[0]] }
}

/// Two parts of an edge as one that runs evenly from the one to the other.
pub fn blended(a: &Line, b: &Line) -> Line {
    if end(a).distance(start(b)) < 1e-9 && arrives(a).cross(leaves(b)).abs() < 0.01 {
        return chain(&[a, b]);
    }
    let (la, lb) = (long(a), long(b));
    let plain = || {
        // Across the corner in one curve.
        let near = cut(a, (la - BLEND).max(0.3 * la)).zip(cut(b, BLEND.min(0.7 * lb)));
        near.map_or_else(
            || chain(&[a, &straight(end(a), start(b)), b]),
            |([head, near], [far, tail])| chain(&[&head, &curve(end(&head), leaves(&near), start(&tail), arrives(&far)), &tail]),
        )
    };
    let made = || {
        let [head, near] = cut(a, (la - BLEND).max(0.0))?;
        let [far, tail] = cut(b, BLEND.min(lb))?;
        let made = two_lines(&near, &far, [near.segments().checked_sub(1)?, 0], Some(Way::Along), ROUNDNESS).ok()?;
        let whole = chain(&[&head, &made.line, &tail]);
        // Lines with a corner near the place come back shorter.
        (made.after > 0.6 * (long(&near) + long(&far))).then_some(whole)
    };
    made().unwrap_or_else(plain)
}

/// A shoulder from `a` to `b` that keeps the directions it had at both ends.
pub fn shoulder(a: Point, out: Vec2, b: Point, into: Vec2) -> Line {
    let chord = (b - a).normalize();
    let off = |v: Vec2| chord.cross(v.normalize()).abs();
    if off(out) < 0.005 && off(into) < 0.005 { straight(a, b) } else { curve(a, out, b, into) }
}

/// `tip` for a dart from `a` to `b` whose legs are `leg` long, on the side where `old` was.
fn tip_of([a, b]: [Point; 2], old: Point, leg: f64) -> Option<Point> {
    let v = b - a;
    let half = 0.5 * v.hypot();
    let n = Vec2::new(-v.y, v.x).normalize();
    let n = if n.dot(old - a) < 0.0 { -n } else { n };
    (leg > half).then(|| a.midpoint(b) + n * (leg * leg - half * half).sqrt())
}

/// The parts laid anew, before the edges are drawn.
struct Laid {
    first: Line,
    second: Line,
    arm_up: Line,
    /// The lower armhole up to the point the lower side turns about, and the rest of it.
    still: Line,
    turns: Line,
    on_hole: bool,
    /// Where the hem opens.
    foot: Option<f64>,
    out: Affine,
    side_up: Affine,
    /// The new armhole below the opening.
    arm_low: Line,
    /// Along the shoulder, and what is left open on it.
    along: Vec2,
    left: f64,
}

fn laid(t: &Torso<'_>, c: &Cuts, how: &How) -> Res<Laid> {
    let hole = t.run(Role::Armhole);
    let arm = c.arm.map(|p| far_along(&hole, p));
    let (first, second) = split_shoulder(t, c)?;
    let [arm_up, rest] = cut(&hole, arm[0]).ok_or(NO_ROOM)?;
    let arm_low = cut(&rest, arm[1] - arm[0]).ok_or(NO_ROOM)?[1].clone();
    let hem = t.run(Role::Hem);

    // The lower side turns out about its point.
    let mut foot = None;
    let mut out = Affine::IDENTITY;
    if how.hem.abs() > 1e-9 {
        if !t.darts(Role::Hem).is_empty() {
            return Err("A dart begins at the hem of this piece: open the hem there and leave the hem closed here".into());
        }
        let cm = crate::lay_on::run::hit(&hem, how.about, Vec2::new(0.0, 1.0)).ok_or(NO_ROOM)?;
        let p = at(&hem, cm).ok_or(NO_ROOM)?;
        out = Affine::rotate_about(-2.0 * (0.5 * how.hem / p.distance(how.about)).clamp(-0.5, 0.5).asin(), how.about);
        foot = Some(cm);
    }
    // Of the lower armhole only what lies beyond that point turns.
    let far = far_along(&arm_low, how.about);
    let on_hole = arm_low.nearest(how.about).is_some_and(|n| n.distance < 1e-3);
    let [still, turns] = if on_hole { cut(&arm_low, far).ok_or(NO_ROOM)? } else { cut(&arm_low, 0.0).ok_or(NO_ROOM)? };
    let arm_low = chain(&[&still, &turns.turned(out)]);
    let lower = start(&arm_low);
    let lower = if on_hole { lower } else { out * start(&turns) };

    // The upper side hangs on the upper centre.
    let hung = how.upper * c.tip;
    let v = end(&arm_up) - c.tip;
    let sine = (lower.y - how.arm - hung.y) / v.hypot();
    if sine.is_nan() || sine.abs() >= 0.95 || v.x <= 0.0 {
        return Err("The armhole can't be opened so far".into());
    }
    let turn = sine.asin() - v.y.atan2(v.x);
    let side_up = Affine::translate((-how.over, 0.0)) * Affine::rotate_about(turn, hung) * Affine::translate(hung - c.tip);
    let along = (side_up * end(&second) - how.upper * start(&first)).normalize();
    let left = (side_up * start(&second) - how.upper * end(&first)).dot(along);
    Ok(Laid { first, second, arm_up, still, turns, on_hole, foot, out, side_up, arm_low, along, left })
}

impl Star {
    /// What the parts leave of the shoulder dart; less than 0 when they overlap there.
    pub fn left(t: &Torso<'_>, c: &Cuts, how: &How) -> Option<f64> {
        laid(t, c, how).ok().map(|l| l.left)
    }

    pub fn of(t: &Torso<'_>, c: &Cuts, how: &How) -> Res<Self> {
        let Laid { first, second, arm_up, still, turns, on_hole, foot, out, side_up, arm_low, along, left } = laid(t, c, how)?;
        let (neck, centre, side, hem) = (t.run(Role::Neck), t.run(Role::Centre), t.run(Role::Side), t.run(Role::Hem));
        let [low, up] = super::torso::at_height(&centre, c.tip.y)?;
        let hung = how.upper * c.tip;
        let first_now = first.turned(how.upper);
        let second_now = second.turned(side_up);
        let mut arm_now = arm_up.turned(side_up);
        let (a, b) = (end(&first_now), start(&second_now));
        if left < -NARROW {
            return Err(TOO_MUCH.into());
        }
        let bare_long = long(&first_now) + long(&second_now);
        let (neck_end, dir, into) = (start(&first_now), leaves(&first_now), arrives(&second_now));
        let top = match how.rest {
            Rest::Dart(leg, wider) if left - wider > NARROW => {
                let b = b - along * wider;
                let second_now = if wider.abs() > 1e-9 { pulled_from(&second_now, b) } else { second_now.clone() };
                let was = c.mouth[0].distance(c.tip);
                let tip = tip_of([a, b], hung, leg.min(was)).ok_or(TOO_MUCH)?;
                let legs = Line::polyline([a, tip, b]);
                chain(&[&first_now, &legs, &second_now])
            }
            Rest::Armhole if left > NARROW => {
                let to = at(&second_now, long(&second_now) - left).ok_or(NO_ROOM)?;
                let made = shoulder(neck_end, dir, to, into);
                // As long as it was with the dart sewn.
                let to = to + into * (bare_long - long(&made));
                arm_now = pulled_at_start(&arm_now, to - start(&arm_now));
                shoulder(neck_end, dir, to, into)
            }
            _ => shoulder(neck_end, dir, end(&second_now), into),
        };

        let armhole = blended(&arm_now, &arm_low);
        // The side below and what is taken off there.
        let mut side_now = side.turned(out);
        if how.side.abs() > 1e-9 {
            side_now = taken_off(&side_now, how.below.map(|y| y.max(start(&side_now).y)), how.side)?;
        }
        let corner = end(&side_now);
        let hem_now = match foot {
            Some(cm) => {
                let [outer, inner] = cut(&hem, cm).ok_or(NO_ROOM)?;
                let outer = pulled_at_start(&outer.turned(out), corner - out * start(&outer));
                blended(&outer, &inner)
            }
            None => pulled_at_start(&hem, corner - start(&hem)),
        };
        let centre_now = joined(&low, &up.turned(how.upper));
        let neck_now = neck.turned(how.upper);
        let line = close(&[&neck_now, &top, &armhole, &side_now, &hem_now, &centre_now]);

        let dot = |p: Point| Line { nodes: vec![Node::corner(p)], closed: false };
        let area = |lines: &[&Line]| {
            let mut nodes: Vec<Node> = vec![];
            for l in lines {
                match (nodes.last_mut(), l.nodes.first()) {
                    (Some(last), Some(first)) if last.p.distance(first.p) < 1e-9 => {
                        last.h_out = first.h_out;
                        nodes.extend(l.nodes.iter().skip(1));
                    }
                    _ => nodes.extend(&l.nodes),
                }
            }
            Line { nodes, closed: true }
        };
        let mut parts = vec![(area(&[&up, &neck, &first, &dot(c.tip)]), how.upper), (area(&[&second, &arm_up, &dot(c.tip)]), side_up)];
        match foot {
            None => parts.push((area(&[&still, &turns, &side, &hem, &low, &dot(c.tip)]), Affine::IDENTITY)),
            Some(cm) => {
                let [outer, inner] = cut(&hem, cm).ok_or(NO_ROOM)?;
                let (outside, within) = if on_hole {
                    (area(&[&turns, &side, &outer]), area(&[&still, &inner, &low, &dot(c.tip)]))
                } else {
                    (area(&[&turns, &side, &outer, &dot(c.tip)]), area(&[&inner, &low, &dot(c.tip)]))
                };
                parts.push((outside, out));
                parts.push((within, Affine::IDENTITY));
            }
        }
        Ok(Self {
            left: left.max(0.0),
            centre: long(&centre_now),
            armhole: long(&armhole),
            shoulder: bare(&line, &top),
            side: long(&side_now),
            hem: long(&hem_now),
            line,
            parts,
        })
    }
}

/// The shoulder before its dart and after it.
fn split_shoulder(t: &Torso<'_>, c: &Cuts) -> Res<(Line, Line)> {
    let run = t.run(Role::Shoulder);
    let [a, b] = c.mouth.map(|p| far_along(&run, p));
    let first = cut(&run, a).ok_or(NO_ROOM)?[0].clone();
    let second = cut(&run, b).ok_or(NO_ROOM)?[1].clone();
    if long(&first) < 0.2 || long(&second) < 0.2 {
        return Err("The dart must begin on the shoulder, away from its ends".into());
    }
    Ok((first, second))
}

/// A line that begins at `p` on it or before its start.
fn pulled_from(line: &Line, p: Point) -> Line {
    let on = straight(p, start(line));
    if (start(line) - p).dot(leaves(line)) > 0.0 {
        straightened(&on, line)
    } else {
        cut(line, far_along(line, p)).map_or_else(|| line.clone(), |[_, l]| l)
    }
}

/// Two parts of an edge that meet, as one straight line when both lie on it.
fn straightened(a: &Line, b: &Line) -> Line {
    let (p, q) = (start(a), end(b));
    let flat = |l: &Line| {
        l.nodes.iter().all(|n| ((q - p).cross(n.p - p) / p.distance(q).max(1e-9)).abs() < 1e-3) && long(l) - start(l).distance(end(l)) < 1e-4
    };
    if flat(a) && flat(b) { straight(p, q) } else { chain(&[a, b]) }
}

/// The centre from the hem up, whose upper part moved: it is led on over a gap, and shorter where the parts overlap.
fn joined(low: &Line, up: &Line) -> Line {
    let (p, q) = (end(low), start(up));
    let gap = (q - p).dot(arrives(low));
    if p.distance(q) < 1e-9 {
        return straightened(low, up);
    }
    let low = if gap < 0.0 { cut(low, long(low) + gap).map_or_else(|| low.clone(), |[l, _]| l) } else { chain(&[low, &straight(p, q)]) };
    straightened(&low, up)
}

/// A side seam turned in at its lower end by `by`, below the height `from`; it keeps its length.
pub fn taken_off(side: &Line, from: Option<f64>, by: f64) -> Res<Line> {
    let [head, tail] = match from.filter(|y| *y > start(side).y + 1e-6) {
        Some(y) => super::torso::at_height(side, y)?,
        None => cut(side, 0.0).ok_or(NO_ROOM)?,
    };
    let (p, q) = (start(&tail), end(&tail));
    let half = 0.5 * by / p.distance(q).max(1e-6);
    if half.abs() > 0.4 {
        return Err("The side seam is too short below its waist for that".into());
    }
    let turned = |s: f64| tail.turned(Affine::rotate_about(s * 2.0 * half.abs().asin(), p));
    // In is towards the centre, on the left.
    let made = [turned(1.0), turned(-1.0)].into_iter().min_by(|a, b| (end(a).x * by.signum()).total_cmp(&(end(b).x * by.signum())));
    let made = made.ok_or(NO_ROOM)?;
    Ok(if long(&head) < 1e-9 { made } else { chain(&[&head, &made]) })
}

/// The angle at which something `by` high at the distance `far` stands (radians).
pub fn slope(by: f64, far: f64) -> Res<f64> {
    let sine = by / far;
    if sine.abs() < 0.6 { Ok(sine.asin().clamp(-PI, PI)) } else { Err(NO_ROOM.into()) }
}
