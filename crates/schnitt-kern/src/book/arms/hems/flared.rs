//! A flared cuff in place of the lower arm: it laps over in front with a high point, and is cut in one piece.

use kurbo::{Affine, Point, Vec2};

use super::CHAPTER;
use crate::book::arms::fitting::read::{Res, any, eased_at, finished, hanging, on, piece_of};
use crate::book::arms::fitting::{DARTED, HEM};
use crate::book::arms::set_in::{Arm, Runs};
use crate::book::arms::swapped;
use crate::book::arms::walk::way;
use crate::book::details::draw::{button, hole};
use crate::book::{Ask, Field, Kind, Outcome, Part, Pick, Unit, Work};
use crate::lay_on::run::{arrives, chain, close, curve, cut, end, far_along, hit, leaves, long, start, straight};
use crate::shape::{Line, backwards, crosses_itself};
use crate::split::crossings;

pub const KEY: &str = "flaredCuff";
const FLAT: &str = "The cuff has no room with these measures: make its point lower or the flare larger";

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Flared Cuff with a Point",
        chapter: CHAPTER,
        about: "Below the elbow the sleeve becomes a wide cuff that laps over in front with a high point and is buttoned there.",
        asks: vec![Ask::one(Pick::Seam, HEM), Ask::maybe(Pick::Seam, "Curve of the under sleeve")],
        fields: vec![
            Field::cm("cuffUp", "Cuff Begins above the Hem by", 24.0, 8.0, 40.0),
            Field::cm("cuffDown", "Cuff Longer than the Sleeve by", 8.0, 0.0, 20.0),
            Field::cm("flareOut", "Flare at Each Seam", 4.0, 0.0, 15.0),
            Field::cm("lapped", "Laps over behind the Front Seam by", 7.5, 3.0, 12.0),
            Field::cm("pointUp", "Point Stands up by", 6.0, 1.0, 10.0),
            Field::cm("openLong", "Length of the Open Edge", 22.0, 8.0, 40.0),
            Field::cm("fuller", "Open the Hem of the Cuff by", 6.0, 0.0, 20.0),
            Field::cm("binding", "Width of the Binding", 0.7, 0.4, 2.0),
            swapped(),
        ],
    }
}

/// The lower arm between its two outer seams, which run down.
struct Lower {
    seams: [Line; 2],
    up: Vec2,
    /// From the front seam to the other one.
    side: Vec2,
    /// The line down the middle of the sleeve.
    middle: Line,
}

/// What becomes of the lower arm, where the sleeve lies.
struct Drawing {
    /// The cuff's lower layer ends here on the sleeve: from the front seam to below the point.
    low: Line,
    point: Point,
    /// The upper edge of the cuff, from its point to the other seam.
    top: Line,
    cuff: Line,
    marks: [Point; 2],
    open: Line,
}

fn draw(w: &Work<'_>, l: &Lower) -> Res<Drawing> {
    let high = w.get("cuffUp");
    let split =
        |s: &Line| cut(s, long(s) - high).filter(|_| long(s) > high + 2.0).ok_or("The sleeve is too short for this cuff: begin it nearer to the hem");
    let [[_, lf], [_, lb]] = [split(&l.seams[0])?, split(&l.seams[1])?];
    let lower = |s: &Line, out: Vec2| {
        let to = end(s) - l.up * w.get("cuffDown") + out * w.get("flareOut");
        straight(start(s), to)
    };
    let (f, b) = (lower(&lf, -l.side), lower(&lb, l.side));
    // Both seams are sewn together below the elbow: they are equally long.
    let b = straight(start(&b), start(&b) + way(&b) * long(&f));
    let square = |s: &Line| {
        let v = way(s);
        let q = Vec2::new(-v.y, v.x);
        if q.dot(l.side) < 0.0 { -q } else { q }
    };
    let (sf, sb) = (square(&f), square(&b));
    let base = curve(start(&f), sf, start(&b), sb);
    let hem = curve(end(&f), sf, end(&b), sb);
    let lap = w.get("lapped");
    if long(&base) < lap + 6.0 {
        return Err("The lower arm is too narrow for this: let the cuff lap over less".into());
    }
    let low = piece_of(&base, 0.0, lap)?;
    let foot = end(&low);
    let v = arrives(&low);
    let plumb = Vec2::new(-v.y, v.x);
    let plumb = if plumb.dot(l.up) < 0.0 { -plumb } else { plumb };
    let point = foot + plumb * w.get("pointUp");
    // The upper edge sinks from the point to the other seam in one bow; the open edge is square to it.
    let chord = (start(&b) - point).normalize();
    let leave = chord * (2.0 * chord.dot(sb)) - sb;
    let top = curve(point, leave, start(&b), sb);
    let open = {
        let q = Vec2::new(-leave.y, leave.x);
        if q.dot(l.up) > 0.0 { -q } else { q }
    };
    let corner = point + open * w.get("openLong");
    let edge = curve(corner, leave, end(&b), sb);
    if (end(&b) - corner).dot(l.side) < 4.0 {
        return Err(FLAT.into());
    }
    // The strip under the lap goes to the other seam, where both seams of the sleeve meet.
    let below = hit(&hem, foot, -plumb).ok_or(FLAT)?;
    let strip = close(&[&low, &straight(foot, on(&hem, below)?), &backwards(&piece_of(&hem, 0.0, below)?), &backwards(&f)]);
    if crosses_itself(&strip) {
        return Err(FLAT.into());
    }
    let turn = way(&f).cross(way(&b)).atan2(way(&f).dot(way(&b)));
    let lay = Affine::translate(start(&b) - start(&f)) * Affine::rotate_about(turn, start(&f));
    // Opened at the hem below the place where the middle of the sleeve meets the upper edge.
    let pivot = crossings(&top, &l.middle).first().map_or(0.5 * long(&top), |p| far_along(&top, *p)).clamp(0.2 * long(&top), 0.8 * long(&top));
    let hinge = on(&top, pivot)?;
    let near = edge.nearest(hinge).map(|n| far_along(&edge, n.p)).ok_or(FLAT)?;
    let far = on(&edge, near)?;
    let radius = hinge.distance(far);
    let half = 0.5 * w.get("fuller") / radius;
    if half > 0.6 {
        return Err("The hem of the cuff is opened too far: open it less".into());
    }
    let angle = 2.0 * half.asin();
    let spin = |a: f64| Affine::rotate_about(a, hinge);
    let away = |a: f64| (spin(a) * far - far).dot(l.side) > 0.0;
    let by = if angle.abs() < 1e-9 || away(angle) { spin(angle) } else { spin(-angle) };
    let moved = by * lay;
    let upper = chain(&[&piece_of(&top, 0.0, pivot)?, &piece_of(&top, pivot, long(&top))?.turned(by), &low.turned(moved)]);
    let mut hems = vec![piece_of(&edge, 0.0, near)?];
    if angle > 1e-9 {
        hems.push(straight(far, by * far));
    }
    hems.push(piece_of(&edge, near, long(&edge))?.turned(by));
    hems.push(piece_of(&hem, 0.0, below)?.turned(moved));
    let mut hem = chain(&hems.iter().collect::<Vec<_>>());
    let joint = long(&hem) - below;
    let gap = if angle > 1e-9 { far.distance(by * far) } else { 0.0 };
    let reach = (0.4 * below).min(4.0);
    hem = eased_at(&hem, joint, reach);
    let (a, z) = (near - (0.3 * near).min(5.0), near + gap + (0.3 * (joint - near - gap)).min(5.0));
    if gap > 0.0 && z > a {
        let [first, rest] = cut(&hem, a).ok_or(FLAT)?;
        let [_, last] = cut(&rest, z - a).ok_or(FLAT)?;
        hem = chain(&[&first, &curve(end(&first), arrives(&first), start(&last), leaves(&last)), &last]);
    }
    let cuff = close(&[&upper, &straight(end(&upper), end(&hem)), &backwards(&hem), &straight(corner, point)]);
    if crosses_itself(&cuff) {
        return Err(FLAT.into());
    }
    let marks = [by * start(&b), end(&hem)];
    Ok(Drawing { low, point, top, cuff, marks, open: straight(point, corner) })
}

/// The part of the sleeve above the cuff: its new hem runs from the back to the front.
fn above(arm: &mut Arm, high: f64, hem: Line) -> Res<()> {
    let Runs { cap, back, front, .. } = arm.now.clone();
    let hits = |l: &Line, p: Point| l.nearest(p).filter(|n| n.distance < 0.02).map(|n| far_along(l, n.p));
    let b = hits(&back, start(&hem)).unwrap_or(long(&back) - high);
    let f = hits(&front, end(&hem)).unwrap_or(high);
    arm.now = Runs { cap, back: piece_of(&back, 0.0, b)?, hem, front: piece_of(&front, f, long(&front))? };
    Ok(())
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let mut out = Outcome::default();
    let mut arm = any(w, 0)?;
    if Arm::fill(&mut arm.now.hem) {
        out.notes.push(DARTED);
    }
    let mut under = w.taken(1).map(|(t, g)| Arm::under(t.piece, g, t.seam)).transpose()?;
    if arm.is_part() != under.is_some() || under.as_ref().is_some_and(|u| u.number() == arm.number()) {
        return Err("Click a sleeve in one piece, or the upper sleeve and then the curve of its under sleeve".into());
    }
    let high = w.get("cuffUp");
    // The under sleeve laid on at the back seam, as far up as the cuff goes.
    let lay = match &under {
        None => Affine::IDENTITY,
        Some(u) => {
            let frame = |s: &Line, inside: Point, turn: f64| -> Res<Affine> {
                let (p, q) = (end(s), on(s, long(s) - high)?);
                let v = (q - p).normalize();
                let x = Vec2::new(-v.y, v.x);
                let x = if x.dot(inside - p) < 0.0 { -x } else { x } * turn;
                Ok(Affine::new([v.x, v.y, x.x, x.y, p.x, p.y]))
            };
            if long(&u.now.back) < high + 2.0 || long(&arm.now.back) < high + 2.0 {
                return Err("The sleeve is too short for this cuff: begin it nearer to the hem".into());
            }
            frame(&arm.now.back, end(&arm.now.hem), -1.0)? * frame(&u.now.back, end(&u.now.hem), 1.0)?.inverse()
        }
    };
    let other = under.as_ref().map_or_else(|| arm.now.back.clone(), |u| backwards(&u.now.front).turned(lay));
    let up = under.as_ref().map_or_else(|| arm.up(), |_| -(way(&backwards(&arm.now.front)) + way(&other)).normalize());
    let v = Vec2::new(-up.y, up.x);
    let side = if v.dot(arm.to_back()) < 0.0 { -v } else { v };
    let below = arm.middle - up * 60.0;
    let l = Lower { seams: [backwards(&arm.now.front), other], up, side, middle: straight(arm.top, below) };
    let d = draw(w, &l)?;
    // The sleeve ends in front where the lower layer is sewn on, and then along the upper edge of the cuff.
    let step = straight(d.point, end(&d.low));
    let front_end = chain(&[&step, &backwards(&d.low)]);
    let top = backwards(&d.top);
    let sewn;
    if let Some(u) = &mut under {
        let meets = |s: &Line| {
            crossings(&d.top, s)
                .first()
                .map(|p| far_along(&d.top, *p))
                .ok_or("The cuff's upper edge does not meet the back seam: let it begin elsewhere")
        };
        let (a, b) = (meets(&arm.now.back)?, meets(&u.now.back.turned(lay))?);
        let whole = long(&d.top);
        let mine = chain(&[&backwards(&piece_of(&d.top, 0.0, a)?), &front_end]);
        let its = piece_of(&d.top, b, whole)?.turned(lay.inverse());
        sewn = a + whole - b + long(&d.low);
        above(&mut arm, high, mine)?;
        // On the under sleeve the outer seam is the front one, and its hem runs to it.
        above(u, high, its)?;
    } else {
        sewn = long(&d.top) + long(&d.low);
        above(&mut arm, high, chain(&[&top, &front_end]))?;
    }
    out.say("Upper edge of the cuff", long(&d.top) + long(&d.low), Unit::Cm);
    out.say("Lower edge of the sleeve, without the step", sewn, Unit::Cm);
    out.say("Open edge of the cuff", long(&d.open), Unit::Cm);
    let mut change = finished(&mut arm)?;
    let v = way(&d.open);
    let q = Vec2::new(-v.y, v.x);
    let q = if q.dot(side) < 0.0 { -q } else { q };
    let place = d.point + v * 5.0 + q * 1.5;
    change.lines.extend(button(place, v));
    out.changes.push(change);
    if let Some(mut u) = under {
        out.changes.push(finished(&mut u)?);
    }
    let mut cuff = Part::new("Stulpe", d.cuff.clone());
    cuff.lines.push(hole(place, -q, 2.0));
    cuff.notches = vec![d.marks[0]];
    if cuff.outline.nearest(d.marks[1]).is_some_and(|n| n.distance < 0.01) {
        cuff.notches.push(d.marks[1]);
    }
    out.parts.push(hanging(cuff, -up, 2));
    let wide = w.get("binding");
    let mut band = Part::new("Einfassung Stulpe", crate::book::details::draw::rect(4.0 * wide, long(&d.open) + 2.0));
    band.lines =
        [1.0, 2.0, 3.0].map(|k| crate::book::details::draw::fold(Point::new(k * wide, 0.0), Point::new(k * wide, long(&d.open) + 2.0))).to_vec();
    band.count = 2;
    out.parts.push(band.upright());
    out.notes.push(
        "The cuff laps over from the front seam to the open edge: sew its inner end to the sleeve up to the step, then its upper edge all round",
    );
    Ok(out)
}
