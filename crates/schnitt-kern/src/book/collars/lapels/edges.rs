//! Lapels that are the front's own edge: one that lies flat beside a standing collar, a flap that falls open when
//! it is not buttoned, and a slanted edge with a notch in it.

use kurbo::{Point, Vec2};

use super::super::more::common::{
    Halves, Res, above, between, drawn, facing_fields, lower_back, lower_front, necks_asked, no_room, part, stretch, told, whole, wider,
};
use super::super::more::folded::{TAKES, begin, facing, front_change, overlap, put};
use super::super::more::fronts::behind_only;
use super::CHAPTER;
use crate::book::details::draw::{button, hole};
use crate::book::{Field, Kind, Look, Outcome, Work};
use crate::collar::curve::{along, arc, ends, first, joined, last, left, line, long, parallel, ring, round, solve, straight};
use crate::collar::laid::{easy, faced, inner_edge};
use crate::collar::{self, CollarError, Mark, What};
use crate::facing::{comes_from, run_through};
use crate::measure::{seam_line, seams};
use crate::shape::backwards;

/// How long a buttonhole is (cm).
const HOLE: f64 = 2.3;
/// How long the bend is in which an edge leaves its straight line for a corner beside it (cm).
const BEND: f64 = 10.0;

pub fn kinds() -> Vec<Kind> {
    let [width, shoulder] = facing_fields();
    let facings = |across: f64, there: f64| {
        let [a, b] = [&width, &shoulder].map(|f| (f.key, f.label));
        [Field::cm(a.0, a.1, across, 0.5, 60.0).with("facing", 1), Field::cm(b.0, b.1, there, 0.0, 20.0).with("facing", 1)]
    };
    let mut standing = vec![
        Field::tick("facing", "Facing", true),
        Field::cm("begin", "Neck Ends Below at", 10.0, 2.0, 40.0),
        Field::cm("width", "Lapel's Corner Past the Centre Front by", 9.5, 2.0, 25.0),
        Field::cm("rise", "And Higher than the Neck's End by", 2.5, -5.0, 15.0),
        overlap(1.8),
        Field::cm("level", "Edge Runs Straight Below the Neck from", 45.0, 5.0, 100.0),
        Field::cm("height", "Height of the Standing Collar", 3.0, 1.0, 10.0),
        Field::cm("stand", "Collar Passes Beside the Shoulder by", 2.0, 0.0, 8.0),
        Field::cm("swing", "Longer Upper Edge by", 3.0, 0.0, 10.0),
        wider(0.8),
        lower_back(0.5),
    ];
    standing.extend(facings(7.0, 3.0));
    let mut flap = vec![
        Field::tick("facing", "Facing", true),
        begin(34.0),
        overlap(3.0),
        Field::cm("depth", "Flap's Corner Below the Neck", 5.0, -5.0, 30.0),
        Field::cm("width", "And Past the Centre Front by", 14.0, 4.0, 30.0),
        Field::count("buttons", "Buttons Along the Edge", 3.0, 0.0, 8.0),
        Field::cm("spacing", "Button Spacing", 9.2, 2.0, 20.0).with("buttons", Field::NOT_FIRST),
        Field::cm("inset", "Buttons from the Edge", 3.0, 1.0, 10.0).with("buttons", Field::NOT_FIRST),
        wider(0.7),
        lower_front(1.0),
        lower_back(0.5),
    ];
    flap.extend(facings(5.0, 3.0));
    let mut notched = vec![
        Field::tick("facing", "Facing", true),
        Field::cm("level", "Corner of the Edge Below the Neck", 41.0, 10.0, 90.0),
        Field::cm("out", "And Past the Centre Front by", 7.0, 1.0, 30.0),
        Field::cm("stand", "Shoulder Goes On by", 2.8, 0.5, 8.0),
        Field::tick("notch", "Notch like a Lapel", true),
        Field::cm("notchAt", "Notch Below the Shoulder at", 20.0, 6.0, 60.0).with("notch", 1),
        Field::cm("bulge", "Edge Bows Out There by", 1.5, 0.0, 5.0).with("notch", 1),
        Field::cm("gap", "Width of the Notch", 5.0, 0.5, 12.0).with("notch", 1),
        Field::cm("deep", "Length of Its Edges", 6.5, 1.0, 15.0).with("notch", 1),
        Field::cm("inside", "Edge Ends at the Hem Behind the Centre by", 4.0, 0.0, 30.0),
        Field::cm("round", "Round the Corner at the Hem by", 10.0, 0.0, 30.0),
        Field::count("buttons", "Buttons", 2.0, 0.0, 6.0),
        Field::cm("spacing", "Button Spacing", 10.0, 2.0, 20.0).with("buttons", Field::NOT_FIRST),
        Field::cm("inset", "Buttons from the Edge", 1.8, 1.0, 10.0).with("buttons", Field::NOT_FIRST),
        Field::cm("height", "Height at the Centre Back", 3.0, 0.5, 10.0),
        Field::cm("raise", "Raise the Standing Collar at the Shoulder by", 0.8, 0.0, 4.0),
        wider(0.8),
        lower_back(0.5),
    ];
    notched.extend(facings(12.0, 3.0));
    let kind = |key, label, about, fields| Kind { key, label, chapter: CHAPTER, about, asks: necks_asked(), fields };
    vec![
        kind(
            "standingLapel",
            "Flat Pointed Lapel with a Standing Collar",
            "The front's edge ends in a point that is not folded over; a standing collar is sewn to the open neck.",
            standing,
        ),
        kind(
            "openFlap",
            "Flap That Falls Open as a Lapel",
            "The front goes far past the centre above; buttoned it lies slanted over the other side, open it falls back.",
            flap,
        ),
        kind(
            "notchedEdge",
            "Slanted Front Edge with a Notch",
            "The edge runs straight from a corner at the waist to the shoulder; a notch in it looks like a lapel and its collar.",
            notched,
        ),
    ]
}

pub fn standing(w: &Work<'_>) -> Res<Outcome> {
    let mut h = Halves::of(w)?;
    let mut out = h.told();
    let behind = h.necks_behind();
    let (a, low) = (h.body.shoulder_point(), h.body.low_point());
    let begins = Point::new(0.0, w.get("begin"));
    let tip = begins - Vec2::new(w.get("width"), w.get("rise"));
    let over = w.get("overlap");
    let z = Point::new(-over, w.get("level").min(low.y - 1.0));
    if z.y < begins.y + 2.0 || w.get("width") < over + 1.0 {
        return Err(no_room());
    }
    // Halfway to a right angle, so that both sides meet in one.
    let leaves = Vec2::new(1.0, -1.0).normalize();
    let chord = (a - begins).normalize();
    if chord.dot(leaves) < 0.5 {
        return Err("The neck is too shallow: let it end lower".into());
    }
    let neck = line([arc(begins, leaves, a, 2.0 * leaves.dot(chord) * chord - leaves)]);
    let edge = easy(tip, z, Vec2::new(0.0, 1.0));
    let edge = backwards(&line([edge]));

    // The collar goes on from the neck's front end past the shoulder and is swung out behind.
    let beside = a - w.get("stand") * h.body.along_shoulder().map_err(told)?;
    let up = (beside - begins).normalize();
    let right = -left(up);
    let off = (a - beside).dot(right);
    if behind < off + 1.0 {
        return Err(told(CollarError::NoLength));
    }
    let end = a - off * right + (behind * behind - off * off).sqrt() * up + w.get("swing") * right;
    let v = (end - a).normalize();
    let takes = long(&neck) + behind;
    let of = |far: f64| line([arc(begins, leaves, end + far * v, v)]);
    let far = solve((-0.6 * behind, behind), |far| long(&of(far)) - takes).ok_or_else(|| told(CollarError::NoLength))?;
    let seam = of(far);
    let end = last(&seam).ok_or_else(no_room)?;
    let height = w.get("height");
    // In front it ends along the other side's neck.
    let other = kurbo::Affine::new([-1.0, 0.0, 0.0, 1.0, 0.0, 0.0]) * neck.clone().segment(0).ok_or_else(no_room)?;
    let side = stretch(&line([other]), 0.0, height)?;
    let corner = last(&side).ok_or_else(no_room)?;
    let beside = parallel(&seam, height).ok_or_else(no_room)?;
    let rest = stretch(&beside, 0.15 * takes, long(&beside))?;
    let (from, goes) = first(&rest).zip(ends(&rest)).ok_or_else(no_room)?;
    let upper = joined(&[&line([arc(corner, leaves, from, goes.0)]), &rest]);
    let top = last(&upper).ok_or_else(no_room)?;
    let sewn = backwards(&seam);
    let outline = ring(&[&sewn, &side, &upper]);
    let mut p = collar::Part::new(What::Collar, outline, sewn.clone()).centred(end, top);
    p.notches.push((Mark::Shoulder, along(&sewn, behind).ok_or_else(no_room)?));
    let mut p = part(p.turned(h.body.frame));
    (p.name, p.count) = ("Stehkragen".into(), if p.fold { 2 } else { 4 });
    let mut parts = vec![p];
    out.say("Collar seam", long(&sewn), crate::book::Unit::Cm);
    out.say(TAKES, takes, crate::book::Unit::Cm);

    let there = h.body.on_shoulder(w.get("facingShoulder")).map_err(told)?;
    h.body.rebuild(over, &joined(&[&edge, &between(tip, begins), &neck]), 2).map_err(told)?;
    if w.on("facing") {
        parts.push(part(facing(&h, &h.body, there, z, &neck)?.turned(h.body.frame)));
    }
    let mut change = front_change(&h, &neck, &between(begins, begins), between(begins, Point::new(0.0, low.y)));
    change.lines.retain(|l| l.look != Look::Fold);
    put(&mut out, &h, change, parts);
    out.notes.push("Both necks meet at a right angle at the centre front, and the collar ends there along the other side's neck");
    whole(out)
}

pub fn flap(w: &Work<'_>) -> Res<Outcome> {
    let mut h = Halves::of(w)?;
    let mut out = h.told();
    let (neck, low) = (h.body.neck(), h.body.low_point());
    let over = w.get("overlap");
    let z = Point::new(-over, w.get("begin"));
    let tip = Point::new(-w.get("width"), w.get("depth"));
    if z.y > low.y - 1.0 {
        return Err("The front is too short to begin the fold so low".into());
    }
    if z.y < tip.y + 5.0 || tip.x > z.x - 1.0 {
        return Err(no_room());
    }
    let there = h.body.on_shoulder(w.get("facingShoulder")).map_err(told)?;
    let end = Point::ZERO;
    h.body.rebuild(over, &joined(&[&between(z, tip), &between(tip, end), &neck]), 2).map_err(told)?;
    let mut parts = vec![];
    if w.on("facing") {
        parts.push(part(facing(&h, &h.body, there, z, &neck)?.turned(h.body.frame)));
    }
    let mut change = front_change(&h, &neck, &between(z, end), between(end, Point::new(0.0, low.y)));
    let at = h.body.frame;
    let count = w.count("buttons");
    if count > 0 {
        // Along a line beside both edges; the button at the neck is where that meets the centre.
        let (down, inwards) = ((z - tip).normalize(), (end - tip).normalize());
        let inset = w.get("inset");
        let corner = tip + inset / down.cross(inwards).abs() * (down + inwards);
        let mut places: Vec<Point> = (0..count).map(|k| corner + k as f64 * w.get("spacing") * down).collect();
        if places.iter().any(|p| p.y > z.y - 1.0) || corner.x > -1.0 {
            return Err("The buttons have no room along the edge: take fewer or set them closer".into());
        }
        places.push(corner - corner.x / inwards.x * inwards);
        let across = crate::collar::curve::way(at, Vec2::new(-1.0, 0.0));
        for p in places {
            change.lines.push(hole(at * p, across, HOLE));
            change.lines.extend(button(at * Point::new(-p.x, p.y), across));
        }
        out.notes.push(
            "Buttonholes and buttons are drawn where they lie when the flap is closed: cut the holes on one side, sew the buttons to the other",
        );
    }
    put(&mut out, &h, change, parts);
    whole(out)
}

pub fn notched(w: &Work<'_>) -> Res<Outcome> {
    let mut h = Halves::of(w)?;
    let mut out = h.told();
    let behind = h.necks_behind();
    let (a, low) = (h.body.shoulder_point(), h.body.low_point());
    h.body.check_edge().map_err(told)?;
    let corner = Point::new(-w.get("out"), w.get("level"));
    let top = a - w.get("stand") * h.body.along_shoulder().map_err(told)?;
    let (whole_edge, down) = (top.distance(corner), (corner - top).normalize());
    if corner.y > low.y - 5.0 {
        return Err("The front is too short for a corner so low".into());
    }
    let mut upper = vec![];
    if w.on("notch") {
        let (at, gap, deep, bulge) = (w.get("notchAt"), w.get("gap"), w.get("deep"), w.get("bulge"));
        let outward = -left(down);
        let rest = whole_edge - at;
        if at < gap + 4.0 || rest < 6.0 {
            return Err("The notch does not lie on the edge between its corner and the shoulder".into());
        }
        if deep < 0.5 * gap + 0.3 {
            return Err("The edges of the notch are too short to meet".into());
        }
        let (lower, higher) = (top + at * down + bulge * outward, top + (at - gap) * down + bulge * outward);
        let inmost = lower.midpoint(higher) - (deep * deep - 0.25 * gap * gap).sqrt() * outward;
        let on = top + (at + BEND.min(0.7 * rest)) * down;
        upper.push(straight(corner, on));
        upper.extend(line([easy(lower, on, down)]).iter_segments().next().map(|c| kurbo::CubicBez::new(c.p3, c.p2, c.p1, c.p0)));
        upper.extend([straight(lower, inmost), straight(inmost, higher), easy(higher, top, -down)]);
    } else {
        upper.push(straight(corner, top));
    }
    let upper = line(upper);

    // Below it runs back over the centre, into the hem.
    let hem = seams(&h.body.outline).into_iter().find(|s| s.end.distance(low) < 1e-3).ok_or_else(no_room)?;
    let hem = backwards(&seam_line(&h.body.outline, &hem));
    let (inside, reach) = (w.get("inside"), w.get("round"));
    // As far along the hem as half of what the corner takes from the edge.
    let after = inside + 0.5 * reach;
    if long(&hem) < after + 2.0 {
        return Err("The hem is too short for this rounded corner".into());
    }
    let (x, on) = along(&hem, inside).zip(along(&hem, after)).ok_or_else(no_room)?;
    if corner.distance(x) < reach + 1.0 {
        return Err("The hem is too short for this rounded corner".into());
    }
    let mut lower = vec![];
    if reach > 0.0 {
        let before = x + reach * (corner - x).normalize();
        lower.extend([round(on, x, before), straight(before, corner)]);
    } else {
        lower.push(straight(x, corner));
    }
    let old = h.body.outline.clone();
    let shoulder_on = h.body.stretch(a, low).map_err(told)?;
    let kept = stretch(&shoulder_on, 0.0, long(&shoulder_on) - after)?;
    let new = ring(&[&between(top, a), &kept, &line(lower), &upper]);
    let edge = old.nodes.len().checked_sub(1);
    let next = old.nodes.iter().position(|n| n.p.distance(a) < 1e-6);
    let shoulder = h.body.on_shoulder(0.5).ok().zip(next).map(|(_, i)| i);
    let kept_to = 1 + kept.segments();
    let on = comes_from(&new, &old).into_iter().enumerate();
    let on = on
        .map(|(i, s)| {
            if i == 0 {
                shoulder
            } else if i < kept_to {
                s.or(shoulder)
            } else {
                edge
            }
        })
        .collect();
    let there = h.body.on_shoulder(w.get("facingShoulder")).map_err(told)?;
    h.body.replace(new, on).map_err(told)?;

    let sewn = between(top, a);
    let mut parts = vec![];
    if w.on("facing") {
        let across = w.get("facingWidth");
        if across < after + 1.0 {
            return Err("The facing is narrower than the rounded corner at the hem".into());
        }
        let edge = inner_edge(&h.body, there, low.y, across).map_err(told)?;
        parts.push(part(faced(&h.body, &edge, corner, &sewn).map_err(told)?.turned(h.body.frame)));
    }
    let end = top.distance(a);
    let (stand, seam) = behind_only(behind, [w.get("height"), end], w.get("raise"), 0.0)?;
    parts.extend(above(w, vec![stand]));
    out.say("Standing collar's seam behind", long(&seam), crate::book::Unit::Cm);
    out.say("Shoulder that goes on beside the neck, and end of the standing collar", end, crate::book::Unit::Cm);

    let at = h.body.frame;
    let mut change = super::super::change(h.front_number(), h.front(&sewn));
    if let Some(centre) = run_through(&h.body.outline, &between(Point::new(0.0, -200.0), Point::new(0.0, 300.0)), Point::new(0.0, corner.y)) {
        change.lines.push(drawn(centre.turned(at), "Vordere Mitte", Look::Plain));
    }
    let across = crate::collar::curve::way(at, Vec2::new(-1.0, 0.0));
    let first_one = corner + Vec2::new(w.get("inset"), 0.0);
    let most = if w.on("notch") { whole_edge - w.get("notchAt") } else { whole_edge };
    let count = w.count("buttons");
    if count > 0 && (count - 1) as f64 * w.get("spacing") > most - 2.0 {
        return Err("The buttons have no room along the edge: take fewer or set them closer".into());
    }
    for k in 0..count {
        let p = first_one - k as f64 * w.get("spacing") * down;
        change.lines.push(hole(at * p, across, HOLE));
        change.lines.extend(button(at * Point::new(-p.x, p.y), across));
    }
    put(&mut out, &h, change, parts);
    out.notes.push("Buttonholes and buttons are drawn where they lie when it is closed: cut the holes on one side, sew the buttons to the other");
    whole(out)
}
