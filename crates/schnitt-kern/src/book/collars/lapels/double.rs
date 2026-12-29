//! Two lapels one over the other: two collars that share the inner edge of their facings, or one collar and a
//! tuck in the front beside its lapel that looks like a second one.

use kurbo::{Affine, Point, Vec2};

use super::super::more::common::{
    Halves, Res, drawn, facing_fields, far, layers, lower_back, necks_asked, no_room, part, roll, stretch, told, upper, whole, wider,
};
use super::super::more::folded::{begin, overlap, put};
use super::drawn::{Cut, Plan, cloth, collar_parts, front, front_piece, tell};
use super::{CHAPTER, below, drawn_fields};
use crate::book::{Ask, Field, Kind, Look, Outcome, Part, Pick, Unit, Work};
use crate::closed::open_darts;
use crate::collar::curve::{along, first, joined, last, left, line, long, ring, round, solve, straight, way};
use crate::collar::laid::{easy, inner_edge};
use crate::collar::neck::Body;
use crate::collar::{self, CollarError, What};
use crate::shape::{Line, Piece, SAME, backwards, inside};
use crate::split::{crossings, darts, split_at_darts};

const STYLE: &str = "style";
const STYLES: &[(&str, &str)] = &[("two", "Two Collars with Lapels"), ("tuck", "A Tuck Beside the Lapel")];
/// How far the tuck stays away from the fold of the lapel (cm).
const OFF_FOLD: f64 = 1.0;

pub fn kinds() -> Vec<Kind> {
    let [width, shoulder] = facing_fields();
    let [down, rise, angle, bow, _, shorter, _] = drawn_fields();
    let measure = |key, label, start: &'static [f64], least, most| {
        Field::cm(key, label, start.first().copied().unwrap_or(0.0), least, most).starting(STYLE, start)
    };
    let mut fields = vec![
        Field::choice(STYLE, "Second Lapel", STYLES),
        upper(),
        begin(35.0),
        overlap(5.0).starting(STYLE, &[5.0, 7.5]),
        Field::cm("stand", "Stand Height", 2.0, 0.5, 8.0),
        measure("fall", "Collar Height", &[6.0, 4.0], 0.5, 30.0),
        measure("spring", "Longer Outer Edge by", &[0.5, -0.2], -5.0, 10.0),
        shorter.starting(STYLE, &[0.0, 1.0]),
        measure("width", "Width of the Lapel", &[9.0, 9.0], 2.0, 25.0),
        measure("gorge", "Collar Seam Below the Shoulder", &[5.0, 6.5], 1.0, 40.0),
        down.starting(STYLE, &[2.5, 5.5]),
        rise,
        measure("notch", "Lapel's Upper Edge", &[6.0, 4.2], 0.5, 20.0),
        measure("front", "Collar's Front Edge", &[5.0, 3.8], 0.5, 20.0),
        angle.starting(STYLE, &[17.0, 56.0]),
        bow.starting(STYLE, &[1.5, 0.5]),
        wider(1.5).starting(STYLE, &[1.5, 0.0]),
        lower_back(0.75).starting(STYLE, &[0.75, 0.0]),
        roll(0.5),
        Field { with: None, ..width },
        Field { with: None, ..shoulder },
        Field::cm("backFacing", "Facing at the Back Neck", 3.0, 0.5, 20.0).with(STYLE, 0),
    ];
    let low = |f: Field, key, label, start| below(f, key, label, start).with(STYLE, 0);
    let cm = |key, label, start, least, most| Field::cm(key, label, start, least, most).with(STYLE, 0);
    fields.extend([
        low(begin(0.0), "underBegin", "Lower Lapel Begins Below the Neck", 28.0),
        low(overlap(1.0), "underOverlap", "Lower Lapel: Overlap in Front", 3.0),
        cm("underFall", "Lower Lapel: Collar Height", 5.0, 0.5, 30.0),
        cm("underWidth", "Lower Lapel: Width", 6.0, 2.0, 25.0),
        cm("underGorge", "Lower Lapel: Collar Seam Below the Shoulder", 10.0, 1.0, 40.0),
        cm("underNotch", "Lower Lapel: Upper Edge", 3.0, 0.5, 20.0),
        cm("underFront", "Lower Lapel: Collar's Front Edge", 4.0, 0.5, 20.0),
        low(angle, "underAngle", "Lower Lapel: Angle Between Lapel and Collar", 53.0),
        cm("underWider", "Lower Layer: Widen the Neck More by", 1.0, 0.0, 5.0),
        cm("underLower", "Lower Layer: Lower the Neck Behind More by", 0.5, 0.0, 5.0),
        Field::cm("tuckBelow", "Tuck Begins Below the Fold by", 2.0, 0.5, 20.0).with(STYLE, 1),
        Field::cm("tuckBeside", "Its Corner Beside the Lapel's Corner", 2.5, 0.5, 10.0).with(STYLE, 1),
        Field::cm("tuckShorter", "And Lower by", 2.0, -3.0, 15.0).with(STYLE, 1),
        Field::cm("tuckDeep", "Depth of the Tuck", 4.0, 1.0, 10.0).with(STYLE, 1),
    ]);
    let mut asks = necks_asked();
    asks.push(Ask::maybe(Pick::Edge, "Where the tuck's seam ends, at a dart or the hem"));
    vec![Kind {
        key: "doubleLapel",
        label: "Double Lapel",
        chapter: CHAPTER,
        about: "Two collars with lapels one over the other, or a tuck in the front that looks like a second lapel.",
        asks,
        fields,
    }]
}

/// The facing at the back neck of `body`, whose inner edge is `inner` from the centre back to the shoulder.
fn back_facing(body: &Body, inner: &Line, name: &str) -> Res<Part> {
    let neck = body.neck();
    let (low, there) = first(inner).zip(last(inner)).ok_or_else(no_room)?;
    let shoulder = body.stretch(body.shoulder_point(), body.shoulder_end().map_err(told)?).map_err(told)?;
    let to = far(&shoulder, there);
    if low.y < 0.5 || to < 0.5 {
        return Err(told(CollarError::NoFacing));
    }
    let outline = ring(&[&neck, &stretch(&shoulder, 0.0, to)?, &backwards(inner)]);
    let mut made = part(collar::Part::new(What::BackFacing, outline, neck).centred(Point::ZERO, low).turned(body.frame));
    made.name += name;
    Ok(made)
}

pub fn two(w: &Work<'_>) -> Res<Outcome> {
    let mut h = Halves::of(w)?;
    let mut out = h.told();
    let m = Cut::of(w);
    let get = |key: &str| w.get(key);
    let lower = Cut {
        overlap: get("underOverlap"),
        begin: get("underBegin"),
        stand: m.stand + 0.2,
        fall: get("underFall"),
        width: get("underWidth"),
        gorge: get("underGorge"),
        notch: get("underNotch"),
        front: get("underFront"),
        angle: get("underAngle"),
        bow: 0.6 * m.bow,
        ..m
    };
    let more = if w.on("upper") { get("roll") } else { 0.0 };
    let (mut body, mut back) = (h.body.clone(), h.behind.clone());
    body.deepen(get("underWider"), 0.0).map_err(told)?;
    back.deepen(get("underWider"), get("underLower")).map_err(told)?;
    if get("facingShoulder") < get("underWider") + 0.5 {
        return Err("The facing on the shoulder is too narrow for the wider neck of the lower layer".into());
    }

    // The upper layer is the front itself.
    let plan = Plan::new(&h.body, m)?;
    let there = h.body.on_shoulder(get("facingShoulder")).map_err(told)?;
    let behind = h.necks_behind();
    let c = plan.collar(behind)?;
    let frame = h.body.frame;
    let low = h.body.low_point();
    let mut parts = collar_parts(&plan, &c, &layers(w), (frame, ""))?;
    let (change, faced) = front(&mut h, &plan, Some(more))?;
    parts.extend(faced);

    // The lower one is only as wide as its facing, so that both are sewn together along that.
    let plan2 = Plan::new(&body, lower)?;
    let behind2 = long(&back.neck());
    let c2 = plan2.collar(behind2)?;
    let strip = |more: f64, name: &str| -> Res<Part> {
        let on = plan2.on(&body, more)?;
        let edge = inner_edge(&on, there, low.y, get("facingWidth")).map_err(told)?;
        let mut p = collar::laid::faced(&on, &edge, plan2.z.midpoint(on.low_point()), &plan2.neck()).map_err(told)?;
        p.roll = Some(line([straight(plan2.z, plan2.crosses)]));
        p.notches.push((collar::Mark::Match, plan2.crosses));
        let mut made = part(p.turned(frame));
        made.name = name.into();
        Ok(made)
    };
    parts.push(strip(0.0, "Revers unten")?);
    parts.push(strip(more, "Beleg vorne unten")?);
    parts.extend(collar_parts(&plan2, &c2, &layers(w), (frame, " unten"))?);

    // One curve for the facings behind the neck of both layers.
    let (deep, on) = (get("backFacing"), h.behind.on_shoulder(get("facingShoulder")).map_err(told)?);
    let inner = line([round(Point::new(0.0, deep), Point::new(0.75 * on.x, deep), on)]);
    let into = back.frame.inverse() * h.behind.frame;
    parts.push(back_facing(&h.behind, &inner, "")?);
    parts.push(back_facing(&back, &inner.turned(into), " unten")?);

    tell(&mut out, &plan, &c, behind);
    out.say("Lower collar's seam", long(&c2.sewn), Unit::Cm);
    out.say("Lower neck that takes the collar, front and back", long(&plan2.neck()) + behind2, Unit::Cm);
    out.say("Inner edge of the facings behind", long(&inner), Unit::Cm);
    put(&mut out, &h, change, parts);
    out.notes.push("Sew both layers together along the inner edges of their facings, which are the same");
    whole(out)
}

/// The seam from the corner `t` of the tuck down to where it ends: a place that was clicked, the widest dart
/// below, or else the hem. All on a front that lies upright.
fn seam_down(piece: &Piece, t: Point, clicked: Option<Point>) -> Res<Line> {
    let down = Vec2::new(0.0, 1.0);
    let outline = &piece.outline;
    let middle = |ends: [Point; 2]| ends[0].midpoint(ends[1]);
    let mut open = open_darts(outline);
    open.retain(|d| d.tip.y > t.y + 2.0 && middle(d.ends).y > d.tip.y + 1.0 && clicked.is_none_or(|p| p.distance(d.tip) < 0.05));
    if let Some(d) = open.iter().max_by(|a, b| a.mouth().total_cmp(&b.mouth())) {
        return Ok(line([easy(t, d.tip, (middle(d.ends) - d.tip).normalize())]));
    }
    if let Some(p) = clicked {
        let on = outline.nearest(p).map_or(p, |n| n.p);
        if on.y < t.y + 2.0 {
            return Err("The tuck's seam must end below its corner".into());
        }
        return Ok(line([easy(t, on, down)]));
    }
    let hem = |p: Point| {
        let below = Line::polyline([p, p + 300.0 * down]);
        crossings(&below, outline).into_iter().filter(|q| q.y > p.y + 0.5).min_by(|a, b| a.y.total_cmp(&b.y)).ok_or_else(no_room)
    };
    // Drawn darts: their upper tip, and where the line leaves them below.
    let mut all: Vec<(Point, Option<Point>)> = vec![];
    for d in darts(piece) {
        let other = d.other.unwrap_or_else(|| {
            let [a, b] = d.legs.each_ref().map(|l| last(l).unwrap_or(d.tip));
            a.midpoint(b)
        });
        let (top, low) = if d.tip.y < other.y { (d.tip, other) } else { (other, d.tip) };
        // Beside the corner it is the front's own, under the arm it is another one.
        if top.y > t.y + 2.0 && (top.x - t.x).abs() < 10.0 && (d.other.is_some() || top == d.tip) {
            all.push((top, Some(low)));
        }
    }
    match all.iter().min_by(|a, b| (a.0.x - t.x).abs().total_cmp(&(b.0.x - t.x).abs())) {
        Some((top, Some(low))) => {
            let axis = (*low - *top).normalize();
            let upto = line([easy(t, *top, axis), straight(*top, *low)]);
            if outline.nearest(*low).is_some_and(|n| n.distance < 0.05) {
                return Ok(upto);
            }
            Ok(joined(&[&upto, &line([straight(*low, hem(*low)?)])]))
        }
        _ => Ok(line([straight(t, hem(t)?)])),
    }
}

/// The closed `outline` opened where its points `a` and `b` follow each other, from `b` round to `a`.
fn opened_at(outline: &Line, a: Point, b: Point) -> Res<Line> {
    let n = outline.nodes.len();
    let at = |l: &Line, k: usize, p: Point| l.nodes.get(k % n).is_some_and(|q| q.p.distance(p) < SAME);
    for l in [outline.clone(), Line { closed: true, ..backwards(outline) }] {
        if let Some(i) = (0..n).find(|k| at(&l, *k, a) && at(&l, k + 1, b)) {
            return Ok(line((1..n).filter_map(|k| l.segment((i + k) % n))));
        }
    }
    Err(no_room())
}

pub fn tucked(w: &Work<'_>) -> Res<Outcome> {
    let mut h = Halves::of(w)?;
    let mut out = h.told();
    let plan = Plan::new(&h.body, Cut::of(w))?;
    let behind = h.necks_behind();
    let c = plan.collar(behind)?;
    let (frame, neck_end) = (h.body.frame, h.body.shoulder_point());
    let mut parts = collar_parts(&plan, &c, &layers(w), (frame, ""))?;
    let more = if w.on("upper") { w.get("roll") } else { 0.0 };
    let (change, faced) = front(&mut h, &plan, Some(more))?;

    // The slanted edge beside the folded lapel, and the seam that goes down from its upper end.
    let e = (plan.tip - plan.z).normalize();
    let z = plan.z + Vec2::new(0.0, w.get("tuckBelow"));
    let t = plan.tip - w.get("tuckBeside") * left(e) - w.get("tuckShorter") * e;
    let upright = frame.inverse();
    let given = w.taken(0).ok_or_else(no_room)?;
    let inner = given.1.piece.inner.iter().map(|l| l.turned(upright)).collect();
    let piece = Piece { outline: h.body.outline.clone(), inner };
    if !inside(&piece.outline.to_path(), t) || t.y > z.y - 3.0 {
        return Err("The tuck's corner does not lie on the front: make the lapel narrower".into());
    }
    let clicked = match w.taken(2) {
        Some((at, _)) if at.piece != given.0.piece => return Err("Click the end of the tuck's seam on the front".into()),
        Some((at, _)) => Some(upright * at.at),
        None => None,
    };
    let seam = seam_down(&piece, t, clicked)?;
    let dividing = joined(&[&line([straight(z, t)]), &seam]);
    let halves = split_at_darts(&piece, &dividing, 0.05, &darts(&piece), 0.1).map_err(told)?;
    let has = |l: &Line, p: Point| l.nodes.iter().any(|n| n.p.distance(p) < 1e-3);
    let [a, b] = halves.map(|h| h.piece.outline);
    let (above, under) = if has(&a, neck_end) { (a, b) } else { (b, a) };

    // Both get the same cloth beside that edge: it ends on the seam, and stays off the fold.
    let deep = w.get("tuckDeep");
    let flip = Affine::reflect(z, t - z);
    let side = (t - z).normalize();
    let off = |p: Point| (p - z).dot(left(side)).abs();
    let reach = solve((0.0, long(&seam)), |cm| along(&seam, cm).map_or(f64::NAN, |p| off(p) - deep)).ok_or("The tuck is too deep for its seam")?;
    let stub = stretch(&seam, 0.0, reach)?;
    let q = last(&stub).ok_or_else(no_room)?;
    // Where the line `deep` beside the edge comes too near to the fold.
    let (p0, f0) = (z + deep * left(side), plan.z + OFF_FOLD * plan.right);
    let along_edge = (f0 - p0).cross(plan.up) / side.cross(plan.up);
    let bend = p0 + along_edge * side;
    let upto = (flip * q - z).dot(side);
    if !(0.2..upto - 0.2).contains(&along_edge) {
        return Err("The tuck is too deep: it reaches the fold of the lapel".into());
    }
    let low_line = joined(&[&stub.turned(flip), &line([straight(flip * q, bend), straight(bend, z)])]);
    let low_part = ring(&[&opened_at(&under, t, z)?, &low_line]);
    let rest = opened_at(&above, t, z)?;
    let above_part = ring(&[&stretch(&rest, 0.0, long(&rest) - reach)?, &line([straight(q, flip * bend), straight(flip * bend, z)])]);
    let fold = drawn(line([straight(z, t)]).turned(frame), "Umbruch", Look::Fold);
    for (outline, name) in [(low_part, "Vorderteil unten"), (above_part, "Vorderteil oben")] {
        let mut p = front_piece(w, &change, outline.turned(frame), name)?;
        p.lines.extend(cloth(&change.lines, &p.outline));
        p.lines.push(fold.clone());
        if name == "Vorderteil oben" {
            p.lines.push(drawn(stub.turned(frame), "Einschnitt", Look::Cut));
            p.notches.extend(change.notches.iter().copied());
        }
        p.grain = p.grain.map(|(at, _)| (at, way(frame, Vec2::new(0.0, 1.0))));
        parts.push(p);
    }
    parts.extend(faced);
    tell(&mut out, &plan, &c, behind);
    let inner = |q: Point, bend: Point| z.distance(bend) + bend.distance(q);
    out.say("Slanted edge of the tuck", z.distance(t), Unit::Cm);
    out.say("Tuck's inner edge, lower part", inner(flip * q, bend), Unit::Cm);
    out.say("Tuck's inner edge, upper part", inner(q, flip * bend), Unit::Cm);
    out.changes.extend(h.back_change());
    out.parts = parts;
    out.notes.push("Sew the tuck along its inner edges, so that both slanted edges are folds that lie on each other");
    out.notes.push("Cut the upper part in along the marked line, so that the tuck can fold inwards");
    whole(out)
}
