//! A lapel and its collar as flat pieces that are laid on the front; there is no collar behind.

use kurbo::{Point, Vec2};

use super::super::more::common::{Res, between, drawn, far, from_shoulder, no_room, told, whole};
use super::super::more::folded::{begin, overlap};
use super::CHAPTER;
use crate::book::{Ask, Change, Field, Kind, Look, Outcome, Part, Pick, Unit, Work};
use crate::collar::Half;
use crate::collar::curve::{along, last, left, line, long, parted, ring, straight, turned, way};
use crate::collar::neck::Body;
use crate::shape::{Line, backwards, bowed, inside};

const CUT: &str = "cut";

pub fn kinds() -> Vec<Kind> {
    let cm = |key, label, start: &'static [f64; 2], least, most| Field::cm(key, label, start[0], least, most).starting(CUT, start);
    vec![Kind {
        key: "appliedLapel",
        label: "Lapel Laid On",
        chapter: CHAPTER,
        about: "A short lapel with a piece of collar, both double, lies flat on the front up to the shoulder.",
        asks: vec![Ask::one(Pick::Seam, "Neck of the front")],
        fields: vec![
            Field::choice(CUT, "Shape", &[("broad", "Broad, for Few Buttons"), ("narrow", "Narrow, for Many Buttons")]),
            Field::choice("neckline", "Neck", &[("deep", "Draw a V-Neck"), ("own", "Keep the Neck")]),
            begin(29.0).with("neckline", 0),
            overlap(1.5).with("neckline", 0),
            Field::cm("hollow", "Hollow of the Neck", 1.5, 0.0, 5.0).with("neckline", 0),
            cm("measure", "Lapel Measured Below the Shoulder at", &[24.0, 19.0], 5.0, 60.0),
            cm("width", "Width of the Lapel", &[8.5, 7.0], 2.0, 20.0),
            cm("rise", "Lapel's Corner Points Up by", &[1.5, 2.0], 0.0, 8.0),
            cm("above", "Seam to the Collar Begins Higher by", &[4.5, 4.0], 0.5, 15.0),
            cm("apart", "Collar and Lapel Part Beside the Edge at", &[4.0, 3.5], 1.0, 15.0),
            cm("front", "Collar's Front Edge", &[3.3, 3.3], 0.5, 12.0),
            Field::number("angle", "Angle Between Lapel and Collar", Unit::Degrees, 28.0, 0.0, 120.0).starting(CUT, &[28.0, 17.0]),
            cm("fall", "Collar on the Shoulder", &[3.5, 3.0], 1.0, 12.0),
            Field::cm("bow", "Curve of the Lapel's Edge", 1.5, 0.0, 4.0),
        ],
    }]
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let mut out = Outcome::default();
    let (taken, given, s) = w.seam(0).ok_or_else(no_room)?;
    let half = Half { piece: &given.piece, neck: taken.seam };
    let mut body = Body::with_shoulder(half, 0.0, from_shoulder(given, &s)).map_err(told)?;
    let (a, low, frame) = (body.shoulder_point(), body.low_point(), body.frame);
    let there = body.on_shoulder(w.get("fall")).map_err(told)?;
    if there.distance(a) < w.get("fall") - 0.1 {
        return Err("The shoulder is too short for this collar".into());
    }
    // The edge from the shoulder down, and the straight line it is measured on.
    let edge = if w.count("neckline") == 0 {
        let z = Point::new(-w.get("overlap"), w.get("begin"));
        if z.y > low.y - 1.0 {
            return Err("The front is too short for so deep a neck".into());
        }
        let chord = straight(z, a);
        let hollow = w.get("hollow");
        let through = z.midpoint(a) - hollow * left((a - z).normalize());
        let neck = line([if hollow > 0.0 { bowed(&chord, 0.5, through) } else { chord }]);
        body.rebuild(w.get("overlap"), &neck, 0).map_err(told)?;
        out.changes.push(super::super::change(taken.piece, body.changed(half, &neck)));
        out.say("New neck of the front", long(&neck), Unit::Cm);
        backwards(&neck)
    } else {
        backwards(&body.neck())
    };
    let z = last(&edge).ok_or_else(no_room)?;
    let down = (z - a).normalize();
    let right = left(down);
    let at = w.get("measure");
    if at > z.distance(a) - 3.0 {
        return Err("The neck ends above the lapel: make the neck deeper or measure the lapel higher".into());
    }
    let foot = a + at * down;
    let tip = foot + w.get("width") * right - w.get("rise") * down;
    let begins = far(&edge, foot) - w.get("above");
    if begins < 2.0 || w.get("apart") > foot.distance(tip) - 0.5 {
        return Err(no_room());
    }
    let from = along(&edge, begins).ok_or_else(no_room)?;
    let parts = foot + w.get("apart") * (tip - foot).normalize();
    let corner = parts + w.get("front") * turned((tip - parts).normalize(), -w.get("angle"));
    let [upper, lower] = parted(&edge, begins).ok_or_else(no_room)?;
    let outer = straight(z, tip);
    let bow = w.get("bow");
    let outer = line([if bow > 0.0 { bowed(&outer, 0.5, z.midpoint(tip) - bow * left((tip - z).normalize())) } else { outer }]);
    let seam = between(from, parts);
    let on = body.outline.to_path();
    if ![tip, corner, parts].iter().all(|p| inside(&on, *p)) {
        return Err("The lapel does not lie on the front: make it narrower".into());
    }
    let grain = way(frame, Vec2::new(0.0, 1.0));
    let made = |outline: Line, name: &str| {
        let mut p = Part::new(name, outline.turned(frame));
        p.count = 4;
        crate::book::details::draw::cut(p, 4, grain)
    };
    let lapel = ring(&[&seam, &between(parts, tip), &backwards(&outer), &backwards(&lower)]);
    let collar = ring(&[&upper, &seam, &between(parts, corner), &between(corner, there)]);
    out.parts = vec![made(lapel, "Revers"), made(collar, "Kragen")];
    out.say("Seam between lapel and collar", long(&seam), Unit::Cm);
    out.say("Edges of lapel and collar along the neck", long(&lower) + long(&upper), Unit::Cm);
    let marks = [outer, between(tip, parts), seam, line([straight(parts, corner), straight(corner, there)])];
    let marks = marks.map(|l| drawn(l.turned(frame), "Aufgesetztes Revers", Look::Help));
    if out.changes.is_empty() {
        out.changes.push(Change { piece: taken.piece, ..Change::default() });
    } else {
        let centre = between(Point::new(0.0, centre_at(&edge)), Point::new(0.0, low.y));
        out.changes.iter_mut().for_each(|c| c.lines.push(drawn(centre.turned(frame), "Vordere Mitte", Look::Plain)));
    }
    out.changes.iter_mut().for_each(|c| c.lines.extend(marks.clone()));
    out.notes.push("Sew lapel and collar together, turn them, and catch their edges in the seam at the neck and in the shoulder");
    whole(out)
}

/// How far down the edge crosses the centre front.
fn centre_at(edge: &Line) -> f64 {
    let level = between(Point::new(0.0, -100.0), Point::new(0.0, 200.0));
    crate::split::crossings(&level, edge).first().map_or(0.0, |p| p.y)
}
