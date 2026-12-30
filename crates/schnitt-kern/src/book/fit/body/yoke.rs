//! Strong shoulder blades in a shirt with a yoke: the back gets wider at the armhole, the yoke longer at its lower edge.

use kurbo::{Affine, Point, Vec2};

use super::super::common::{apart, below_yoke, tell_holes};
use super::super::form::{Form, HEM, HOLE, SHOULDER, SIDEWAY, halves, shifted};
use super::BACK;
use crate::book::darts::shared::Res;
use crate::book::{Ask, Field, Kind, NO_ROOM, Outcome, Pick, Unit, Work};
use crate::bridge::stretched;
use crate::lay_on::run::{end, long, start, straight};
use crate::shape::backwards;

pub const KEY: &str = "bladesYoke";

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Strong Shoulder Blades, with a Yoke",
        chapter: BACK,
        about: "The back below a yoke gets wider at the top of its armhole, and the lower edge of the yoke longer by as much.",
        asks: vec![Ask::one(Pick::Seam, "Armhole of the back below the yoke"), Ask::one(Pick::Seam, "Armhole of the yoke")],
        fields: vec![Field::cm("wider", "Wider at the Armhole by", 0.5, 0.1, 2.0)],
    }
}

/// The lower edge of the yoke lies between its armhole and its centre: a yoke is read with it as its side seam and hem.
fn lower(y: &Form<'_>) -> f64 {
    y.long(SIDEWAY) + y.long(HEM)
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let (mut back, mut yoke) = (Form::body(w, 0)?, Form::body(w, 1)?);
    apart(&[&back, &yoke])?;
    if !below_yoke(&back) {
        return Err("This back has a shoulder: use the function for a back without a yoke".into());
    }
    if below_yoke(&yoke) || yoke.long(HOLE) > 20.0 {
        return Err("Click the armhole of the yoke, the short edge between the shoulder and the back".into());
    }
    let wider = w.get("wider");
    let before = back.long(HOLE) + yoke.long(HOLE);
    let was = [back.long(SHOULDER), lower(&yoke), yoke.long(HOLE)];

    // The top edge goes on in the way it arrives, the armhole runs out to the underarm.
    let top = back.run(SHOULDER);
    let tip = end(&top);
    let on = crate::lay_on::run::arrives(&top);
    let out = Vec2::new(wider, wider * (on.y / on.x.max(0.5)).clamp(-0.5, 0.5));
    let top = stretched(&shifted(&top, out, true), was[0] + wider);
    back.put(HOLE, shifted(&back.run(HOLE), end(&top) - tip, false));
    back.put(SHOULDER, top);

    let (point, corner) = (yoke.begin(SHOULDER), yoke.finish(SHOULDER));
    let edge = [yoke.run(SIDEWAY), yoke.run(HEM)];
    let flat = edge.get(1).is_some_and(|h| long(h) - start(h).distance(end(h)) < 0.005);
    let hits: Vec<Point> = edge.iter().flat_map(|e| crate::split::crossings(e, &straight(point, point + Vec2::new(0.0, 60.0)))).collect();
    let foot = hits.into_iter().max_by(|a, b| a.y.total_cmp(&b.y)).ok_or(NO_ROOM)?;
    let [outer, inner] = halves(&yoke.line(), corner, foot, |p| if (foot - corner).cross(p - corner) < 0.0 { 0.0 } else { 1.0 })?;
    let turn = Affine::rotate_about(-2.0 * (0.5 * wider / corner.distance(foot).max(1.0)).asin(), corner);
    yoke.slice(vec![(outer, turn), (inner, Affine::IDENTITY)], &[])?;
    // Exactly as much longer as the back.
    let hem = yoke.run(HEM);
    let side = yoke.run(SIDEWAY);
    let want = was[1] + wider;
    if long(&hem) < 5.0 {
        return Err(NO_ROOM.into());
    }
    let hem = if flat {
        // A straight edge stays straight.
        let (a, b) = (start(&hem), end(&hem));
        straight(b + (a - b).normalize() * (want - long(&side)), b)
    } else {
        backwards(&stretched(&backwards(&hem), want - long(&side)))
    };
    let by = start(&hem) - yoke.begin(HEM);
    if long(&side) > 0.01 {
        yoke.put(SIDEWAY, side.turned(Affine::translate(by)));
    }
    let hole = yoke.run(HOLE);
    yoke.put(HOLE, shifted(&hole, by, true));
    yoke.put(HEM, hem);

    let mut out = Outcome::default();
    out.say("Top edge of the back before", was[0], Unit::Cm);
    out.say("Top edge of the back", back.long(SHOULDER), Unit::Cm);
    out.say("Lower edge of the yoke before", was[1], Unit::Cm);
    out.say("Lower edge of the yoke", lower(&yoke), Unit::Cm);
    out.say("Armhole of the yoke before", was[2], Unit::Cm);
    out.say("Armhole of the yoke", yoke.long(HOLE), Unit::Cm);
    tell_holes(w, None, &mut out, before, back.long(HOLE) + yoke.long(HOLE));
    out.changes = vec![back.change(), yoke.change()];
    Ok(out)
}
