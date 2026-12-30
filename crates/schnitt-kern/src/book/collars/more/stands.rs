//! A standing collar that is drawn on the front's neck, and the stand cut out of a finished collar.

use kurbo::{Affine, CubicBez, Point, Vec2};

use super::common::{
    Halves, Res, above, between, drawn, lower_back, lower_front, necks_asked, no_room, opened, part, stretch, swelling, told, way_at, whole, wider,
};
use crate::book::{Ask, Field, Kind, Look, Outcome, Part, Pick, Unit, Work};
use crate::collar::curve::{along, arc, ends, first, joined, last, left, line, long, ring, round, rounded, solve, straight, turned};
use crate::collar::laid::easy;
use crate::collar::{self, CollarError, Mark, What};
use crate::facing::comes_from;
use crate::measure::{seam_line, seams};
use crate::shape::{Line, SAME, backwards};

const STYLES: &[(&str, &str)] = &[("neck", "Follows the Neckline"), ("pointed", "Pointed in Front"), ("shoulder", "Close Past the Shoulder")];

const TO_NECK: &str = "neck";
const TO_EDGE: &str = "edge";

pub fn kinds() -> Vec<Kind> {
    vec![
        Kind {
            key: "standOnFront",
            label: "Stand Collar Drawn on the Front",
            chapter: "Standing Collars",
            about: "A standing collar for low and pointed necklines; its seam begins like the neckline of the front.",
            asks: necks_asked(),
            fields: vec![
                Field::choice("style", "Shape", STYLES),
                Field::cm("height", "Height at the Centre Back", 5.5, 0.5, 15.0).starting("style", &[5.5, 6.0, 3.0]),
                Field::cm("front", "Height in Front", 5.5, 0.5, 15.0).starting("style", &[5.5, 7.5, 3.0]),
                Field::cm("overlap", "Overlap in Front", 3.0, 0.0, 15.0).starting("style", &[3.0, 2.5, 2.5]),
                Field::cm("out", "Seam Crosses the Shoulder This Far from the Neck", 7.0, 0.5, 15.0).with("style", 0),
                Field::cm("rise", "Raise the Seam at the Centre Back by", 0.3, -8.0, 8.0).starting("style", &[0.3, -2.0, 0.0]),
                Field::cm("round", "Rounded Corners", 2.0, 0.0, 10.0).starting("style", &[2.0, 0.0, 0.0]),
                wider(1.5).starting("style", &[1.5, 2.0, 0.8]),
                lower_front(0.0).starting("style", &[0.0, 7.5, 3.0]),
                lower_back(0.0).starting("style", &[0.0, 1.0, 0.5]),
            ],
        },
        Kind {
            key: "splitStand",
            label: "Cut the Stand off the Collar",
            chapter: "Shirt Collars",
            about: "Divides a finished collar below its fold into collar and stand, so that it lies closer to the neck.",
            asks: vec![Ask::one(Pick::Seam, "Neck seam of the half collar"), Ask::one(Pick::Seam, "Centre back of the collar")],
            fields: vec![
                Field::choice("end", "The Stand Ends", &[(TO_NECK, "In the Neck Seam"), (TO_EDGE, "At the Front Edge")]),
                Field::cm("stand", "Stand Height", 2.5, 0.8, 10.0),
                Field::cm("below", "Seam Below the Fold", 0.7, 0.0, 3.0).starting("end", &[0.7, 1.0]),
                Field::cm("before", "Ends Before the Front by", 5.0, 0.5, 30.0).with("end", 0),
                Field::cm("tip", "Stand Height in Front", 1.0, 0.2, 6.0).with("end", 1),
                Field::tick("level", "Lay the Stand Straight", true).with("end", 0),
                Field::cm("open", "Open the Outer Edge in Two Places by", 0.0, 0.0, 3.0).starting("end", &[0.0, 0.4]),
                Field::cm("apart", "These Places Are Apart by", 5.5, 2.0, 15.0),
                Field::cm("less", "Shorten the Collar's Seam by", 0.0, 0.0, 1.0).starting("end", &[0.0, 0.25]),
            ],
        },
    ]
}

/// The seam along the front's neck as far as the line through `s` on the shoulder touches it, and on along that.
fn along_neck(neck: &Line, s: Point) -> Res<(Line, Vec2)> {
    let whole = long(neck);
    let off = |cm: f64| way_at(neck, cm).ok().zip(along(neck, cm)).map_or(f64::NAN, |(d, p)| d.cross(s - p));
    if let Some(cm) = solve((0.05 * whole, 0.95 * whole), off) {
        let on = way_at(neck, cm)?;
        return Ok((stretch(neck, 0.0, cm)?, on));
    }
    // A straight neck is left in a soft bend.
    let (before, corner) = (0.2 * whole, along(neck, 0.35 * whole).ok_or_else(no_room)?);
    let from = along(neck, before).ok_or_else(no_room)?;
    let on = (s - corner).normalize();
    Ok((joined(&[&stretch(neck, 0.0, before)?, &line([round(from, corner, corner + 0.15 * whole * on)])]), on))
}

/// `seam` goes on along `on`, its end `rise` to the left of that from the place `bend` cm on, until it is `whole` long.
fn gone_on(seam: &Line, on: Vec2, bend: f64, rise: f64, whole: f64) -> Res<Line> {
    let from = last(seam).ok_or_else(no_room)?;
    let k = from + bend.max(0.0) * on;
    let of = |more: f64| {
        let end = k + more * on + rise * left(on);
        let last = if rise == 0.0 { straight(k, end) } else { round(k, k + 0.5 * more * on, end) };
        if bend > SAME { joined(&[seam, &line([straight(from, k), last])]) } else { joined(&[seam, &line([last])]) }
    };
    let more = solve((1.0, whole), |more| long(&of(more)) - whole).ok_or_else(|| told(CollarError::NoLength))?;
    Ok(of(more))
}

pub fn on_front(w: &Work<'_>) -> Res<Outcome> {
    let mut h = Halves::of(w)?;
    let mut out = h.told();
    let sum: f64 = h.necks().iter().sum();
    let (neck, a, low) = (h.body.neck(), h.body.shoulder_point(), h.body.low_point());
    let (over, rise, front) = (w.get("overlap"), w.get("rise"), w.get("front"));
    let zero = Point::ZERO;
    let s = h.body.over_shoulder(if w.count("style") == 0 { w.get("out") } else { 7.0 }).map_err(told)?;
    let leaves = ends(&neck).ok_or_else(no_room)?.0;
    let edge_of = |d: Vec2| if d.x > 0.2 { Ok(zero - over / d.x * d) } else { Err(no_room()) };
    let before = |edge: Point, rest: &Line| if over > 0.0 { joined(&[&between(edge, zero), rest]) } else { rest.clone() };
    let up = Vec2::new(0.0, -1.0);
    // The seam from the front edge to the centre back, and the upper edge.
    let (sewn, corner, top) = match w.count("style") {
        0 => {
            let (start, on) = along_neck(&neck, s)?;
            let reach = (s - last(&start).ok_or_else(no_room)?).dot(on);
            let seam = gone_on(&start, on, reach, rise, sum)?;
            let sewn = before(edge_of(leaves)?, &seam);
            let (all, height) = (long(&sewn), w.get("height"));
            let edge = first(&sewn).ok_or_else(no_room)?;
            // Beside the neck's curve one bow leads from the front to where the seam runs straight.
            let bent = over / leaves.x + 0.9 * long(&start);
            let after = swelling(&sewn, [bent, all], 3, |cm| front + (height - front) * cm / all)?;
            let corner = edge + front * up;
            let (p, d) = (first(&after).ok_or_else(no_room)?, way_at(&after, 0.0)?);
            (sewn, corner, joined(&[&line([arc(corner, leaves, p, d)]), &after]))
        }
        1 => {
            let on = (s - zero).normalize();
            let sewn = before(edge_of(on)?, &gone_on(&between(zero, zero + SAME * 2.0 * on), on, s.distance(zero) - 6.0, rise, sum)?);
            let (edge, end, v) = (first(&sewn).ok_or_else(no_room)?, last(&sewn).ok_or_else(no_room)?, ends(&sewn).ok_or_else(no_room)?.1);
            let corner = edge + front / on.x * up;
            (sewn, corner, line([easy(corner, end + w.get("height") * left(v), v)]))
        }
        _ => {
            let on = (a - zero).normalize();
            let of = |far: f64| {
                let end = zero + far * on + rise * left(on);
                let v = turned(on, -10.0);
                line([CubicBez::new(zero, zero + 0.2 * far * leaves, end - 0.35 * far * v, end)])
            };
            let far = solve((0.3 * sum, sum), |far| long(&of(far)) - sum).ok_or_else(|| told(CollarError::NoLength))?;
            let sewn = before(edge_of(leaves)?, &of(far));
            let (all, height) = (long(&sewn), w.get("height"));
            let top = swelling(&sewn, [0.0, all], 6, |cm| front + (height - front) * cm / all)?;
            (sewn, first(&top).ok_or_else(no_room)?, top)
        }
    };
    let (edge, end, crown) = (first(&sewn).ok_or_else(no_room)?, last(&sewn).ok_or_else(no_room)?, last(&top).ok_or_else(no_room)?);
    let outline = rounded(ring(&[&backwards(&sewn), &between(edge, corner), &top]), corner, w.get("round")).map_err(told)?;
    let mut p = collar::Part::new(What::Collar, outline, backwards(&sewn)).centred(end, crown);
    let past = edge.distance(zero);
    for (mark, cm) in [(Mark::Shoulder, past + h.necks()[0]), (Mark::CentreFront, past)] {
        p.notches.push((mark, along(&sewn, cm).ok_or_else(no_room)?));
    }
    // The front goes on along the collar's seam up to its edge.
    let taken = if over > 0.0 { joined(&[&between(edge, zero), &neck]) } else { neck };
    if over > 0.0 {
        h.body.rebuild(over, &taken, 0).map_err(told)?;
    }
    out.say("Collar seam with overlap", long(&sewn), Unit::Cm);
    out.say("Neck with overlap", long(&taken) + h.necks_behind(), Unit::Cm);
    if h.body.is_changed() {
        let mut change = super::super::change(h.front_number(), h.front(&taken));
        if over > 0.0 {
            change.lines.push(drawn(between(zero, Point::new(0.0, low.y)).turned(h.body.frame), "Vordere Mitte", Look::Plain));
        }
        out.changes.push(change);
    }
    out.changes.extend(h.back_change());
    out.parts = vec![part(p.turned(h.body.frame))];
    whole(out)
}

/// The stand laid with its lower edge straight, or its upper edge where that has to be the shorter one: they are
/// `under` and `over` long, `high` apart at the centre back.
fn level(under: f64, over: f64, high: f64) -> Option<[Line; 2]> {
    let (zero, top) = (Point::ZERO, Point::new(0.0, -high));
    let tip = Point::new(-under, 0.0);
    let above = |full: f64| {
        let shoulder = Point::new(-(0.67 + 0.33 * full) * under, -high * (0.4 + 0.6 * full));
        line([CubicBez::new(top, Point::new(-(0.33 + 0.5 * full) * under, -high), shoulder, tip)])
    };
    if let Some(full) = solve((0.0, 1.3), |full| long(&above(full)) - over) {
        return Some([between(zero, tip), above(full)]);
    }
    let tip = Point::new(-over, -high);
    let below = |bow: f64| line([CubicBez::new(zero, Point::new(-over / 3.0, 0.0), Point::new(-2.0 * over / 3.0, bow), tip)]);
    let bow = solve((-0.5 * high, 0.3 * over), |bow| long(&below(bow)) - under)?;
    Some([below(bow), between(top, tip)])
}

pub fn split(w: &Work<'_>) -> Res<Outcome> {
    let (Some((t, given, neck)), Some((u, _, back))) = (w.seam(0), w.seam(1)) else { return Err(no_room()) };
    let old = &given.piece.outline;
    let all = seams(old);
    if t.piece != u.piece || all.len() < 4 {
        return Err("Click the neck seam and the centre back of the same half collar".into());
    }
    let forth = back.to == neck.from;
    if !forth && neck.to != back.from {
        return Err("The neck seam and the centre back have to meet".into());
    }
    // The rest from the front end of the neck seam round to the upper end of the centre back.
    let n = all.len();
    let at = all.iter().position(|s| s.from == neck.from).ok_or_else(no_room)?;
    let mut rest: Vec<Line> = (1..n - 1).filter_map(|k| all.get(if forth { at + k } else { at + n - k } % n)).map(|s| seam_line(old, s)).collect();
    let mut sewn = seam_line(old, &neck);
    if !forth {
        rest = rest.iter().map(backwards).collect();
        sewn = backwards(&sewn);
    }
    let (zero, top) = (first(&sewn).ok_or_else(no_room)?, last(rest.last().ok_or_else(no_room)?).ok_or_else(no_room)?);
    // The centre back runs up from the origin, the neck seam to the left.
    let up = (top - zero).normalize();
    let to = way_at(&sewn, 0.0)?;
    let right = if left(up).dot(to) < 0.0 { -left(up) } else { left(up) };
    let frame = Affine::new([-right.x, -right.y, -up.x, -up.y, zero.x, zero.y]);
    let home = frame.inverse();
    let sewn = sewn.turned(home);
    let rest: Vec<Line> = rest.iter().map(|l| l.turned(home)).collect();
    let outer = rest.last().ok_or_else(no_room)?;
    let neck = long(&sewn);
    let high = w.get("stand") - w.get("below");
    if high < 0.3 {
        return Err("The stand is too low for a seam this far below the fold".into());
    }
    if top.distance(zero) < high + 1.0 {
        return Err("The collar is not high enough at the centre back for this stand".into());
    }

    // The new seam from the centre back to the front, above the neck seam. Up is on its right as it runs.
    let to_edge = w.count("end") == 1;
    let stops = if to_edge { neck } else { neck - w.get("before") };
    if stops < 4.0 {
        return Err(no_room());
    }
    let (tip, front_edge) = (if to_edge { w.get("tip") } else { 0.0 }, rest.first().ok_or_else(no_room)?);
    if to_edge && (rest.len() < 2 || tip > long(front_edge) - 0.5) {
        return Err("The front edge is too short for this stand".into());
    }
    let falling = |cm: f64| -(tip + (high - tip) * (1.0 - (cm / stops).powi(2)));
    let mut cut = swelling(&sewn, [0.0, stops], 6, falling)?;
    if to_edge {
        // It ends on the front edge itself.
        let end = along(front_edge, tip).ok_or_else(no_room)?;
        let kept = stretch(&cut, 0.0, 0.6 * long(&cut))?;
        let (p, d) = (last(&kept).ok_or_else(no_room)?, way_at(&kept, long(&kept))?);
        cut = joined(&[&kept, &line([arc(p, d, end, end - p)])]);
    }
    let m = long(&cut);
    let less = w.get("less");
    let apart = w.get("apart");
    let whole_seam = if to_edge { cut.clone() } else { joined(&[&cut, &stretch(&sewn, stops, neck)?]) };
    let [seam, new_outer] = opened([&backwards(&whole_seam), outer], &[2.0 * apart, apart], w.get("open"), long(&whole_seam) - less)?;
    let seam = backwards(&seam);
    let mut around = vec![seam.clone()];
    let count = rest.len();
    for (i, l) in rest.iter().take(count - 1).enumerate() {
        around.push(if i == 0 && to_edge { stretch(l, tip, long(l))? } else { l.clone() });
    }
    around.push(new_outer.clone());
    let collar = ring(&around.iter().collect::<Vec<_>>());
    let (o, crown) = (first(&seam).ok_or_else(no_room)?, last(&new_outer).ok_or_else(no_room)?);
    let mut p = collar::Part::new(What::Collar, collar, seam.clone()).centred(o, crown);
    let match_at = if to_edge { 0.5 * m } else { m - less };
    p.notches.push((Mark::Match, along(&seam, match_at).ok_or_else(no_room)?));

    let mut out = Outcome::default();
    let kept = stretch(&sewn, 0.0, stops)?;
    let flat = if to_edge || !w.on("level") { None } else { level(stops, m, high) };
    if w.on("level") && !to_edge && flat.is_none() {
        out.notes.push("The stand keeps its curve: it can't be laid straight with these lengths");
    }
    let [under, over] = flat.unwrap_or([kept, cut]);
    let stand = ring(&[&under, &between(last(&under).ok_or_else(no_room)?, last(&over).ok_or_else(no_room)?), &backwards(&over)]);
    let mut q = collar::Part::new(What::Stand, stand, under.clone()).centred(Point::ZERO, first(&over).ok_or_else(no_room)?);
    if to_edge {
        q.notches.push((Mark::Match, along(&over, 0.5 * m).ok_or_else(no_room)?));
    }
    out.say("Neck seam", neck, Unit::Cm);
    out.say("Neck seam of stand and collar together", long(&under) + if to_edge { 0.0 } else { long(&seam) - (m - less) }, Unit::Cm);
    out.say("Upper edge of the stand", long(&over), Unit::Cm);
    out.say("Collar's seam to the stand", if to_edge { long(&seam) } else { m - less }, Unit::Cm);
    if less > 0.0 {
        out.notes.push("Stretch the collar's seam behind until it is as long as the stand");
    }
    let made: Vec<Part> = [p, q]
        .into_iter()
        .map(|p| {
            let mut made = part(p.turned(frame));
            made.from = Some((t.piece, comes_from(&made.outline, old)));
            made
        })
        .collect();
    out.parts = above(w, made);
    whole(out)
}
