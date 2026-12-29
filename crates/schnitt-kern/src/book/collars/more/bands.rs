//! Collars whose stand is special: one that runs out before the front, and a stand that ends in a tongue.

use kurbo::{Affine, Point, Vec2};

use super::common::{
    Lengths, QUARTER, Res, between, dipped, drawn, layers, lower_back, lower_front, necks_asked, no_room, opened, part, past, roll, swelling, told,
    up_from, upper, whole, wider,
};
use crate::book::{Field, Kind, Look, Outcome, Unit, Work};
use crate::collar::curve::{along, arc, ends, first, joined, last, left, line, long, ring, solve, straight, turned};
use crate::collar::laid::easy;
use crate::collar::{self, CollarError, Mark, What};
use crate::shape::{Line, backwards};

const UP: Vec2 = Vec2::new(0.0, -1.0);
/// How much of the stand's upper edge is straight, before it bows down to its end.
const STRAIGHT_FOR: f64 = 0.6;

pub fn kinds() -> Vec<Kind> {
    vec![
        Kind {
            key: "shortStand",
            label: "Collar with a Short Stand",
            chapter: "Shirt Collars",
            about: "The stand is only behind and runs out before the front, where the collar itself is sewn to the neck.",
            asks: necks_asked(),
            fields: vec![
                Field::choice("form", "Shape", &[("shirt", "Turn-Down Collar for Shirts"), ("high", "High Collar for Zipped Jackets")]),
                upper(),
                Field::cm("stand", "Stand Height", 3.0, 1.0, 10.0).starting("form", &[3.0, 4.0]),
                Field::cm("fall", "Collar Height", 4.5, 1.0, 20.0).starting("form", &[4.5, 7.5]),
                Field::cm("front", "Collar's Front Edge", 10.5, 2.0, 25.0).starting("form", &[10.5, 10.2]),
                Field::cm("point", "Move the Point Forward by", 1.5, -10.0, 12.0).starting("form", &[1.5, 2.0]),
                Field::cm("begins", "Stand Begins Before the Front Third by", 1.5, 0.0, 6.0).starting("form", &[1.5, 2.0]),
                Field::cm("raise", "Raise the Seam at the Centre Back by", 3.0, 0.5, 8.0),
                Field::cm("frontRaise", "Raise the Seam in Front by", 0.7, 0.0, 5.0).starting("form", &[0.7, 1.0]),
                Field::cm("collarRaise", "Raise the Collar's Seam at the Centre Back by", 4.0, 1.0, 12.0).starting("form", &[4.0, 5.0]),
                Field::cm("open", "Open the Outer Edge in Two Places by", 0.0, 0.0, 3.0).starting("form", &[0.0, 0.5]),
                wider(0.0),
                lower_front(0.0),
                lower_back(0.0),
                past(),
                roll(0.3),
            ],
        },
        Kind {
            key: "tongueStand",
            label: "Stand Collar with a Tongue",
            chapter: "Standing Collars",
            about: "A standing collar in one piece whose one end goes on as a pointed tongue with a buttonhole.",
            asks: necks_asked(),
            fields: vec![
                Field::cm("height", "Height at the Centre Back", 4.0, 1.0, 10.0),
                Field::cm("front", "Height at the Centre Front", 3.3, 1.0, 10.0),
                Field::cm("end", "Height of the Ends", 3.0, 1.0, 10.0),
                Field::cm("tongue", "Tongue Past the Centre Front", 5.5, 1.0, 20.0),
                Field::cm("point", "Its Point Goes On by", 1.8, 0.0, 6.0),
                Field::cm("other", "Other End Past the Centre Front", 3.5, 0.0, 20.0),
                Field::cm("lift", "Raise the Seam at the Centre Back by", 0.7, 0.0, 5.0),
                Field::cm("frontRaise", "Raise the Seam in Front by", 0.7, 0.0, 5.0),
                wider(0.0),
                lower_front(0.0),
                lower_back(0.0),
            ],
        },
    ]
}

pub fn short_stand(w: &Work<'_>) -> Res<Outcome> {
    let of = Lengths::of(w)?;
    let neck = of.both();
    let behind = 2.0 * neck / 3.0 + w.get("begins");
    let bad = || told(CollarError::NoLength);
    let front_length = neck - behind;
    if front_length < 1.5 {
        return Err("The stand comes too near the front".into());
    }

    // The seam of the stand runs from its end, level there, straight up to the centre back.
    let end = Point::new(-behind, 0.0);
    let third = Point::new(-2.0 * neck / 3.0, 0.0);
    let on = (Point::new(0.0, -w.get("raise")) - third).normalize();
    let bent = third + 2.0 * on;
    let start = arc(end, Vec2::new(1.0, 0.0), bent, on);
    let under = |more: f64| line([start, straight(bent, bent + more * on)]);
    let more = solve((0.5, neck), |more| long(&under(more)) - behind).ok_or_else(bad)?;
    let under = under(more);
    let low = last(&under).ok_or_else(no_room)?;
    let high = low + w.get("stand") * left(on);
    let turn = high - STRAIGHT_FOR * behind * on;
    if turn.y > -1.0 {
        return Err("The stand is too low where it bows down to its end".into());
    }
    // From the end up over the bow and on to the centre back.
    let chord = (turn - end).normalize();
    let bow = line([arc(end, 2.0 * chord.dot(on) * chord - on, turn, on)]);
    let over = joined(&[&bow, &between(turn, high)]);

    // The collar's seam: along the neck in front, over the same bow, and level to its own centre back.
    let front = |x: f64| line([arc(Point::new(-x, -w.get("frontRaise")), Vec2::new(1.0, 0.3 * w.get("frontRaise")), end, Vec2::new(1.0, 0.0))]);
    let x = solve((behind + 0.5, neck + 0.1), |x| long(&front(x)) - front_length).ok_or_else(bad)?;
    let front = front(x);
    let straight_part = turn.distance(high);
    let rest = |x: f64| line([arc(turn, on, Point::new(x, -w.get("collarRaise")), Vec2::new(1.0, 0.0))]);
    let x = solve((turn.x + 1.0, turn.x + straight_part + 0.1), |x| long(&rest(x)) - straight_part).ok_or_else(bad)?;
    let seam = joined(&[&front, &bow, &rest(x)]);
    let (corner, back) = (first(&seam).ok_or_else(no_room)?, last(&seam).ok_or_else(no_room)?);

    let mut stand = collar::Part::new(What::Stand, ring(&[&under, &between(low, high), &backwards(&over)]), under.clone()).centred(low, high);
    stand.notches.push((Mark::Match, turn));
    if of.necks.back < behind {
        stand.notches.push((Mark::Shoulder, along(&under, behind - of.necks.back).ok_or_else(no_room)?));
    }
    let mut parts = vec![part(stand)];
    let mut sewn = 0.0;
    for (what, extra) in layers(w) {
        let length = w.get("front") + extra;
        if w.get("point").abs() > 0.9 * length {
            return Err(no_room());
        }
        let tip = corner + length * turned(UP, -(w.get("point") / length).asin().to_degrees());
        let top = back + (w.get("fall") + extra) * UP;
        let outer = line([easy(tip, top, Vec2::new(1.0, 0.0))]);
        let whole_edge = long(&outer);
        let [seam, outer] = opened([&seam, &outer], &[0.5 * whole_edge - 1.0, 0.25 * whole_edge], w.get("open"), long(&seam))?;
        let (low, high) = (last(&seam).ok_or_else(no_room)?, last(&outer).ok_or_else(no_room)?);
        let mut p = collar::Part::new(what, ring(&[&backwards(&seam), &between(corner, tip), &outer]), backwards(&seam)).centred(low, high);
        p.notches.push((Mark::Match, end));
        p.notches.push((Mark::Match, along(&seam, long(&front) + long(&bow)).ok_or_else(no_room)?));
        sewn = long(&seam) - long(&front);
        parts.push(part(p));
    }
    let mut out = of.made(w, parts);
    out.say("Neck seam of stand and collar together", long(&under) + long(&front), Unit::Cm);
    out.say("Upper edge of the stand", long(&over), Unit::Cm);
    out.say("Collar's seam to the stand", sewn, Unit::Cm);
    whole(out)
}

pub fn tongue(w: &Work<'_>) -> Res<Outcome> {
    let of = Lengths::of(w)?;
    let neck = of.both();
    let half = dipped(neck, 0.0, [w.get("lift"), w.get("frontRaise")], QUARTER)?;
    let (front, on) = (last(&half).ok_or_else(no_room)?, ends(&half).ok_or_else(no_room)?.1);
    let [height, at_front, at_end] = ["height", "front", "end"].map(|k| w.get(k));
    // One half with its end `past` the centre front, from the centre back: its seam and its upper edge.
    let side = |past: f64| -> Res<[Line; 2]> {
        let sewn = if past > 0.0 { joined(&[&half, &between(front, front + past * on)]) } else { half.clone() };
        let wide = |cm: f64| {
            if cm < neck { height + (at_front - height) * cm / neck } else { at_front + (at_end - at_front) * (cm - neck) / past.max(0.1) }
        };
        let top = swelling(&sewn, [0.0, neck], 6, |cm| -wide(cm))?;
        let end = front + past * on + if past > 0.0 { at_end } else { at_front } * up_from(on);
        let top = if past > 0.0 { joined(&[&top, &between(last(&top).ok_or_else(no_room)?, end)]) } else { top };
        Ok([sewn, top])
    };
    let mirror = Affine::new([-1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    let [sewn, top] = side(w.get("tongue"))?;
    let [other, other_top] = side(w.get("other"))?.map(|l| l.turned(mirror));
    let (p, q) = (last(&sewn).ok_or_else(no_room)?, last(&top).ok_or_else(no_room)?);
    let tip = p.midpoint(q) + w.get("point") * on;
    let pointed = if w.get("point") > 0.0 { Line::polyline([p, tip, q]) } else { between(p, q) };
    let outline = ring(&[&backwards(&other), &sewn, &pointed, &backwards(&top), &other_top]);
    let mut made = collar::Part::new(What::Collar, outline, sewn.clone());
    let back = first(&sewn).ok_or_else(no_room)?;
    made.grain = UP;
    made.notches = vec![(Mark::CentreBack, back), (Mark::CentreFront, front), (Mark::CentreFront, mirror * front)];
    for (line, by) in [(&sewn, Affine::IDENTITY), (&sewn, mirror)] {
        made.notches.push((Mark::Shoulder, by * along(line, of.necks.back).ok_or_else(no_room)?));
    }
    let mut made = part(made);
    made.count = 2;
    made.lines.push(drawn(between(back, first(&top).ok_or_else(no_room)?), "Hintere Mitte", Look::Plain));
    let hole = p.midpoint(q) - 1.5 * on;
    made.lines.push(drawn(between(hole, hole + 1.8 * on), "Knopfloch", Look::Cut));
    let mut out = of.made(w, vec![made]);
    out.say("Half the neck with the tongue", long(&sewn), Unit::Cm);
    out.say("Half the neck with the other end", long(&other), Unit::Cm);
    out.notes.push("Give both fronts an overlap at the neck as long as the ends of the collar");
    whole(out)
}
