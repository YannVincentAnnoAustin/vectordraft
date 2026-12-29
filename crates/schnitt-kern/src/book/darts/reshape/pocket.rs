//! The bust dart turned into the waist dart, which ends in the slit of a pocket.

use kurbo::{Affine, Point, Vec2};

use crate::book::darts::shared::Res;
use crate::book::shape::body::length::front_cuts;
use crate::book::shape::star::{blended, shoulder};
use crate::book::shape::torso::{Role, at_height};
use crate::book::{Drawn, Look, NO_ROOM, Outcome, Unit, Work};
use crate::lay_on::run::{arrives, at, chain, close, cut, end, far_along, hit, leaves, long, start, straight};
use crate::shape::{Line, crosses_itself};
use crate::split::darts;

/// The upper tip of the waist dart lies no farther than this from the bust point (cm).
const NEAR: f64 = 7.0;

/// The waist dart on the common drawing: its tips, and its corners towards the centre and towards the side.
struct Diamond {
    top: Point,
    low: Point,
    inner: Point,
    outer: Point,
}

/// The place on a leg from the corner at the waist to the lower tip at the height `y`.
fn on_leg(corner: Point, low: Point, y: f64) -> Point {
    corner.lerp(low, (y - corner.y) / (low.y - corner.y))
}

pub fn down(w: &Work<'_>) -> Res<Outcome> {
    let (t, cuts) = front_cuts(w, 0)?;
    let bust = cuts.tip;
    let given = &t.base.given.piece;
    let missing = "Below the bust the front needs a waist dart with two tips: draw it first";
    let found = darts(given).into_iter().filter_map(|d| {
        let ends = [t.to * d.tip, t.to * d.other?];
        let (top, low) = if ends[0].y < ends[1].y { (ends[0], ends[1]) } else { (ends[1], ends[0]) };
        // The widest place of both legs is the waist.
        let axis = (low - top).normalize();
        let far = |l: &Line| {
            let l = l.turned(t.to);
            let all = l.nodes.iter().map(|n| n.p).collect::<Vec<_>>();
            all.into_iter().max_by(|a, b| axis.cross(*a - top).abs().total_cmp(&axis.cross(*b - top).abs()))
        };
        let (a, b) = (far(&d.legs[0])?, far(&d.legs[1])?);
        let (inner, outer) = if a.x < b.x { (a, b) } else { (b, a) };
        Some((d, Diamond { top, low, inner, outer }))
    });
    let near = found.filter(|(_, d)| d.top.distance(bust) < NEAR && d.low.y > bust.y);
    let (dart, d) = near.min_by(|a, b| a.1.top.distance(bust).total_cmp(&b.1.top.distance(bust))).ok_or(missing)?;
    if t.darts(Role::Hem).len() + t.darts(Role::Side).len() > 0 {
        return Err("Close the darts at the side and at the hem first".into());
    }

    // The slit from the dart to the side.
    let waist = 0.5 * (d.inner.y + d.outer.y);
    let y = waist + w.get("depth");
    if y > d.low.y - 1.0 {
        return Err("The waist dart ends above the pocket: put the pocket higher".into());
    }
    let (p, q) = (on_leg(d.outer, d.low, y), on_leg(d.inner, d.low, y));
    let side = t.run(Role::Side);
    let high = y + w.get("fall");
    if high < start(&side).y + 2.0 || high > end(&side).y - 2.0 {
        return Err("The pocket has to end on the side seam".into());
    }
    let [side_up, side_low] = at_height(&side, high)?;
    let s = end(&side_up);

    // The upper side turns about the bust point until the bust dart is closed, the lower one until the waist dart is.
    let angle = |a: Vec2, b: Vec2| a.cross(b).atan2(a.dot(b));
    let up = Affine::rotate_about(angle(cuts.mouth[1] - bust, cuts.mouth[0] - bust), bust);
    let low = Affine::rotate_about(angle(p - d.low, q - d.low), d.low);

    let old = t.run(Role::Shoulder);
    let first = cut(&old, far_along(&old, cuts.mouth[0])).ok_or(NO_ROOM)?[0].clone();
    let second = cut(&old, far_along(&old, cuts.mouth[1])).ok_or(NO_ROOM)?[1].clone().turned(up);
    let top = if start(&second).distance(end(&first)) < 0.02 && arrives(&first).cross(leaves(&second)).abs() < 0.01 {
        chain(&[&first, &second])
    } else {
        shoulder(start(&first), leaves(&first), end(&second), arrives(&second))
    };
    let hole = t.run(Role::Armhole);

    // The dart, a little shorter than up to the bust.
    let (o, i) = (up * d.outer, d.inner);
    let axis = ((o - bust).normalize() + (i - bust).normalize()).normalize();
    let tip = bust + axis * w.get("short");
    let above = Line::polyline([s, p]).turned(up);
    let legs = Line::polyline([up * p, o, tip, i, q]);
    let below = straight(q, low * s);
    let hem = t.run(Role::Hem);
    let foot = hit(&hem, d.low, Vec2::new(0.0, 1.0)).ok_or(NO_ROOM)?;
    let [outer, inner] = cut(&hem, foot).ok_or(NO_ROOM)?;
    let f = at(&hem, foot).ok_or(NO_ROOM)?;
    let new_hem = blended(&outer.turned(low), &inner);
    let centre = t.run(Role::Centre);
    let neck = t.run(Role::Neck);
    let line = close(&[&neck, &top, &hole.turned(up), &side_up.turned(up), &above, &legs, &below, &side_low.turned(low), &new_hem, &centre]);

    if crosses_itself(&line) {
        return Err("The edges of the pocket would lie over each other: let the pocket fall more to the side, or make the waist dart smaller".into());
    }

    let area = |runs: &[&Line]| Line { nodes: runs.iter().flat_map(|l| l.nodes.clone()).collect(), closed: true }.without_doubles();
    let old_second = second.turned(up.inverse());
    let parts = [
        (area(&[&old_second, &hole, &side_up, &Line::polyline([p, d.outer, d.top, bust])]), up),
        (area(&[&side_low, &outer, &Line::polyline([d.low, p])]), low),
        (area(&[&centre, &neck, &first, &Line::polyline([bust, d.top, d.inner, d.low, f]), &inner]), Affine::IDENTITY),
    ];
    let mut change = t.moved(&line, &parts);
    // The dart is an edge now.
    let own = |l: &Line| {
        l.iter_segments().all(|s| dart.legs.iter().any(|g| g.nearest(kurbo::ParamCurve::eval(&s, 0.5)).is_some_and(|n| n.distance < 0.02)))
    };
    if let Some(all) = change.inner.as_mut() {
        all.retain(|i| !given.inner.get(i.from).is_some_and(own));
    }
    let page = t.to.inverse();
    change.lines.push(Drawn { line: straight(tip, bust).turned(page), name: "Hilfslinie", look: Look::Help });
    let mut out = Outcome::default();
    out.say("Upper edge of the pocket slit", (up * s).distance(up * p), Unit::Cm);
    out.say("Lower edge of the pocket slit", (low * s).distance(q), Unit::Cm);
    out.say("Leg of the dart at the side", (up * p).distance(o) + o.distance(tip), Unit::Cm);
    out.say("Leg of the dart at the centre", q.distance(i) + i.distance(tip), Unit::Cm);
    out.say("Shoulder before, without the dart", t.bare(Role::Shoulder), Unit::Cm);
    out.say("Shoulder after", long(&top), Unit::Cm);
    out.say("Side before", long(&side), Unit::Cm);
    out.say("Side after, above and below the pocket", long(&side_up) + long(&side_low), Unit::Cm);
    out.say("Hem wider by", long(&new_hem) - long(&hem), Unit::Cm);
    out.changes.push(change);
    out.notes.push("Let the flap or the welt begin 1 cm before the dart, towards the centre, and end in the side seam");
    out.notes.push("Sew the dart first, then the pocket: with the dart closed both edges of the slit are as long");
    Ok(out)
}
