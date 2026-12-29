//! Collars that fold over with the front: one whose lapel is as wide as the overlap, one that stands behind
//! and falls in front in one piece, and a broad shawl collar with the back laid on.

use kurbo::{Affine, CubicBez, Point, Vec2};

use super::common::{
    Halves, Res, between, drawn, facing_fields, far, layers, lower_back, necks_asked, no_room, part, roll, stretch, told, upper, whole, wider,
};
use crate::book::{Change, Field, Kind, Look, Outcome, Part, Unit, Work};
use crate::collar::curve::{along, arc, ends, first, joined, last, left, line, long, ring, rounded, straight, turned};
use crate::collar::laid::{Lay, easy, faced, higher, inner_edge, lay, through_way};
use crate::collar::neck::Body;
use crate::collar::shawl::{Behind, attach};
use crate::collar::{self, CollarError, Mark, What};
use crate::facing::{Facing, fold_out, part_with};
use crate::shape::{Line, Node, SAME, backwards, bowed};
use crate::split::crossings;

const NECK_CROSSED: &str = "The fold does not cross the neck here: begin it lower or make the stand higher";
pub(super) const TAKES: &str = "Neck that takes the collar, front and back";
/// The lapel's edge has to be this long at least (cm).
const LEAST: f64 = 1.0;
/// How far beside the neck's end the seam of a collar with a lapel passes (cm).
const BESIDE: f64 = 0.7;

pub fn kinds() -> Vec<Kind> {
    let [width, shoulder] = facing_fields();
    vec![
        Kind {
            key: "slipOn",
            label: "Slip-On Collar",
            chapter: "Collars with Lapels",
            about: "The front edge runs straight up, so the lapel is only as wide as the overlap; the facing can be cut in one.",
            asks: necks_asked(),
            fields: vec![
                Field::choice("facing", "Facing", &[("cutOn", "Cut in One with the Front"), ("own", "A Piece of Its Own")]),
                upper(),
                begin(22.0),
                overlap(2.5),
                Field::cm("stand", "Stand Height", 2.0, 0.5, 8.0),
                Field::cm("fall", "Collar Height", 4.0, 0.5, 30.0),
                Field::cm("spring", "Longer Outer Edge by", 0.5, -2.0, 10.0),
                Field::cm("depth", "Lapel's Corner Below the Neck", 5.0, 0.0, 20.0),
                Field::cm("front", "Collar's Front Edge", 5.5, 1.0, 20.0),
                Field::number("angle", "Angle Between Lapel and Collar", Unit::Degrees, 50.0, 5.0, 150.0),
                Field::cm("round", "Rounded Corners", 0.0, 0.0, 10.0),
                wider(0.0),
                lower_back(0.0),
                roll(0.5),
                Field { with: None, ..width },
                Field { with: None, ..shoulder },
            ],
        },
        Kind {
            key: "spade",
            label: "Spade-Shaped Stand Collar",
            chapter: "Collars Cut in One",
            about: "In one piece with the front: a pointed lapel that runs without a notch into a stand behind.",
            asks: necks_asked(),
            fields: vec![
                Field::tick("facing", "Facing", true),
                begin(26.0),
                overlap(6.0),
                Field::cm("stand", "Fold Before the Neck at the Shoulder", 2.0, 0.0, 8.0),
                Field::cm("height", "Height at the Centre Back", 4.5, 0.5, 15.0),
                Field::cm("spring", "Longer Outer Edge by", 1.5, -2.0, 10.0),
                Field::cm("depth", "Lapel's Corner Below the Neck", 5.5, -5.0, 20.0),
                Field::cm("width", "Width of the Lapel", 9.0, 2.0, 25.0),
                Field::cm("bow", "Curve of the Edge", 0.5, 0.0, 4.0),
                wider(0.5),
                lower_back(0.2),
                Field::cm("roll", "Roll Allowance", 0.5, 0.0, 2.0).with("facing", 1),
                width,
                shoulder,
            ],
        },
        Kind {
            key: "wideShawl",
            label: "Wide Shawl Collar with the Back Laid On",
            chapter: "Collars Cut in One",
            about: "Wide over the shoulders in one curve from the button to the back; the under collar has a seam of its own.",
            asks: necks_asked(),
            fields: vec![
                Field::tick("facing", "Facing", true),
                begin(26.0),
                overlap(7.0),
                Field::cm("stand", "Stand Height", 2.0, 0.5, 6.0),
                Field::cm("fall", "Collar Height", 11.0, 2.0, 40.0),
                Field::cm("wide", "Width at the Shoulder", 11.5, 2.0, 40.0),
                Field::cm("gap", "Back Laid Off the Shoulder by", 0.5, -3.0, 5.0),
                Field::cm("under", "Seam of the Under Collar Below the Neck Point", 7.0, 2.0, 30.0),
                wider(1.0),
                lower_back(0.5),
                Field::cm("roll", "Roll Allowance", 0.7, 0.0, 2.0).with("facing", 1),
                width,
                shoulder,
            ],
        },
    ]
}

pub(super) const fn begin(start: f64) -> Field {
    Field::cm("begin", "Begins Below the Neck", start, 1.0, 80.0)
}

pub(super) const fn overlap(start: f64) -> Field {
    Field::cm("overlap", "Overlap in Front", start, 0.5, 20.0)
}

/// Where the front folds.
pub(super) struct Fold {
    pub z: Point,
    pub over: Point,
    pub up: Vec2,
}

impl Fold {
    pub fn of(h: &Halves<'_>) -> Res<Self> {
        let z = Point::new(-h.get("overlap"), h.get("begin"));
        if z.y > h.body.low_point().y - 1.0 {
            return Err("The front is too short to begin the fold so low".into());
        }
        let over = h.body.shoulder_point() - h.get("stand") * h.body.along_shoulder().map_err(told)?;
        Ok(Self { z, over, up: (over - z).normalize() })
    }

    /// Where it crosses the centre front.
    pub fn at_centre(&self) -> Point {
        self.z - self.z.x / self.up.x.max(0.01) * self.up
    }

    /// Where it crosses the front's neck.
    pub fn at_neck(&self, neck: &Line) -> Res<Point> {
        let long = between(self.z, self.over + 3.0 * self.up);
        crossings(&long, neck).into_iter().max_by(|a, b| a.y.total_cmp(&b.y)).ok_or_else(|| NECK_CROSSED.into())
    }
}

/// The facing of the front as `body` is now, up to the shoulder. `sewn` is the seam that takes the collar.
pub(super) fn facing(h: &Halves<'_>, body: &Body, there: Point, begins: Point, sewn: &Line) -> Res<collar::Part> {
    let low = body.low_point();
    let edge = inner_edge(body, there, low.y, h.get("facingWidth")).map_err(told)?;
    faced(body, &edge, begins.midpoint(low), sewn).map_err(told)
}

/// The front as it is now, with its fold and its centre.
pub(super) fn front_change(h: &Halves<'_>, sewn: &Line, fold: &Line, centre: Line) -> Change {
    let mut change = super::super::change(h.front_number(), h.front(sewn));
    let at = h.body.frame;
    change.lines.push(drawn(fold.turned(at), "Kragenbruch", Look::Fold));
    change.lines.push(drawn(centre.turned(at), "Vordere Mitte", Look::Plain));
    change
}

pub(super) fn put(out: &mut Outcome, h: &Halves<'_>, change: Change, parts: Vec<Part>) {
    out.changes.push(change);
    out.changes.extend(h.back_change());
    out.parts = parts;
}

pub fn slip_on(w: &Work<'_>) -> Res<Outcome> {
    let mut h = Halves::of(w)?;
    let mut out = h.told();
    let back = h.necks()[1];
    let fold = Fold::of(&h)?;
    let (up, shoulder, over) = (fold.up, h.body.along_shoulder().map_err(told)?, w.get("overlap"));
    let (neck, low) = (h.body.neck(), h.body.low_point());
    let x = fold.at_neck(&neck)?;
    let rest = stretch(&neck, far(&neck, x), long(&neck))?;
    let corner = Point::new(-over, x.y - (w.get("depth") - (x.x + over) * up.x) / up.y);
    if corner.y > fold.z.y - LEAST || x.x < 0.3 {
        return Err(no_room());
    }
    // The collar begins at the centre front, on the seam that leads to the lapel's corner.
    let v = corner.lerp(x, over / (x.x + over));

    // Its seam follows the neck, passes a little beside the neck's end and gets the rest of its length behind.
    let swing = w.get("fall") + w.get("spring");
    let beside = h.body.shoulder_point() - BESIDE * shoulder;
    let behind_of = |neck: f64| Behind::new(beside, up, neck, swing).map_err(told);
    let (leaves, starts) = ends(&rest).zip(ends(&behind_of(back)?.seam)).map(|(a, b)| (a.0, b.0)).ok_or_else(no_room)?;
    let first_part = line([arc(x, leaves, beside, starts)]);
    let behind = behind_of(back + long(&rest) - long(&first_part))?;
    let sewn = backwards(&joined(&[&line([straight(v, x)]), &first_part, &behind.seam]));
    let stand = w.get("stand");
    let fold_end = behind.end() + (stand + higher(stand)) * behind.out;
    let roll = line([straight(x, fold.over), arc(fold.over, up, fold_end, behind.arrives)]);
    let way = turned((corner - v).normalize(), w.get("angle"));
    let mut parts = vec![];
    for (what, more) in layers(w) {
        let (tip, top) = (v + (w.get("front") + more) * way, fold_end + (w.get("fall") + more) * behind.out);
        let outline = ring(&[&sewn, &line([straight(v, tip), easy(tip, top, behind.arrives)])]);
        let outline = rounded(outline, tip, w.get("round")).map_err(told)?;
        let mut p = collar::Part::new(what, outline, sewn.clone()).centred(behind.end(), top);
        p.roll = Some(roll.clone());
        p.notches.push((Mark::Shoulder, along(&sewn, back).ok_or_else(no_room)?));
        p.notches.push((Mark::CentreFront, v));
        parts.push(part(p.turned(h.body.frame)));
    }
    out.say("Collar seam", long(&sewn), Unit::Cm);
    out.say(TAKES, v.distance(x) + long(&rest) + back, Unit::Cm);

    let there = h.body.on_shoulder(w.get("facingShoulder")).map_err(told)?;
    let mut whole_neck = joined(&[&line([straight(corner, v), straight(v, x)]), &rest]);
    whole_neck.nodes.iter_mut().skip(1).take(1).for_each(|n| n.divides = true);
    h.body.rebuild(over, &whole_neck, 0).map_err(told)?;
    let edge = [Point::new(-over, low.y), corner];
    let taken = joined(&[&line([straight(v, x)]), &rest]);
    let mut change = front_change(&h, &taken, &between(fold.z, x), between(v, Point::new(0.0, low.y)));
    change.notches.push(h.body.frame * v);
    if w.count("facing") == 0 {
        let inner = inner_edge(&h.body, there, low.y, w.get("facingWidth")).map_err(told)?.turned(h.body.frame);
        fold_facing(&mut change, &inner, edge.map(|p| h.body.frame * p))?;
    } else {
        parts.push(part(facing(&h, &h.body, there, corner, &taken)?.turned(h.body.frame)));
    }
    put(&mut out, &h, change, parts);
    out.notes.push("Put the top button just below the place where the fold begins");
    whole(out)
}

/// Cut the facing beside `inner` in one with the piece, folded at the front edge from `a` up to `b`.
fn fold_facing(change: &mut Change, inner: &Line, [a, b]: [Point; 2]) -> Res<()> {
    let bad = || told(CollarError::NoFacing);
    let outline = change.outline.as_mut().ok_or_else(bad)?;
    let n = outline.nodes.len();
    let at = |k: usize, p: Point| outline.nodes.get(k % n).is_some_and(|q| q.p.distance(p) < SAME);
    let k = (0..n).find(|k| (at(*k, a) && at(k + 1, b)) || (at(*k, b) && at(k + 1, a))).ok_or_else(bad)?;
    let ends = if at(k, a) { [a, b] } else { [b, a] };
    outline.nodes.rotate_left((k + 1) % n);
    change.segments.rotate_left((k + 1) % n);
    let made: Facing = part_with(&crate::shape::Piece { outline: outline.clone(), inner: vec![] }, inner, a.midpoint(b)).map_err(told)?;
    fold_out(outline, &mut change.segments, &made, ends).ok_or_else(bad)?;
    change.lines.push(drawn(between(b, a), "Umbruch", Look::Fold));
    Ok(())
}

pub fn spade(w: &Work<'_>) -> Res<Outcome> {
    let mut h = Halves::of(w)?;
    let mut out = h.told();
    let back = h.necks()[1];
    let fold = Fold::of(&h)?;
    let (z, up, low) = (fold.z, fold.up, h.body.low_point());
    let x = fold.at_neck(&h.body.neck())?;
    let behind = Behind::new(h.body.shoulder_point(), up, back, w.get("height") + w.get("spring")).map_err(told)?;
    let outer = |more: f64| {
        let tip = x - w.get("depth") * up + (w.get("width") + more) * left(up);
        let top = behind.end() + (w.get("height") + more) * behind.out;
        let bow = z.midpoint(tip) + w.get("bow") * left((tip - z).normalize());
        line([bowed(&straight(z, tip), 0.5, bow), nearly_straight(tip, top, behind.arrives)])
    };
    let plain = outer(0.0);
    if (x - z).dot(up) - w.get("depth") < LEAST {
        return Err(no_room());
    }
    let there = h.body.on_shoulder(w.get("facingShoulder")).map_err(told)?;
    let (mut larger, overlap) = (h.body.clone(), w.get("overlap"));
    attach(&mut h.body, overlap, &plain, &behind).map_err(told)?;
    let mut parts = vec![];
    // The fold runs into the upper edge at the centre back: there the collar stands.
    let top = |more: f64| last(&outer(more)).unwrap_or_default();
    let roll = |more: f64| line([straight(z, fold.over), arc(fold.over, up, top(more), behind.arrives)]);
    if w.on("facing") {
        let more = w.get("roll");
        attach(&mut larger, w.get("overlap"), &outer(more), &behind).map_err(told)?;
        parts.push(shawl_facing(&h, &larger, there, z, &behind, top(more), roll(more))?);
    }
    let sewn = &behind.seam;
    out.say("Collar seam behind", long(sewn), Unit::Cm);
    let mut change = front_change(&h, sewn, &roll(0.0), between(fold.at_centre(), Point::new(0.0, low.y)));
    change.notches.push(h.body.frame * h.body.shoulder_point());
    put(&mut out, &h, change, parts);
    out.notes.push("The centre back of the collar is a seam");
    whole(out)
}

/// From `a` to `b`, straight but for its end, which comes in along `v`.
fn nearly_straight(a: Point, b: Point, v: Vec2) -> CubicBez {
    let near = b - 0.12 * a.distance(b) * v;
    CubicBez::new(a, a.lerp(near, 0.5), near, b)
}

pub(super) fn shawl_facing(h: &Halves<'_>, body: &Body, there: Point, z: Point, behind: &Behind, top: Point, roll: Line) -> Res<Part> {
    let mut p = facing(h, body, there, z, &backwards(&behind.seam))?;
    p.centre = Some(between(behind.end(), top));
    p.notches.push((Mark::CentreBack, behind.end()));
    p.roll = Some(roll);
    Ok(part(p.turned(h.body.frame)))
}

pub fn wide_shawl(w: &Work<'_>) -> Res<Outcome> {
    let mut h = Halves::of(w)?;
    let mut out = h.told();
    let fold = Fold::of(&h)?;
    let (z, a, shoulder) = (fold.z, h.body.shoulder_point(), h.body.along_shoulder().map_err(told)?);
    let neck = line([straight(z, a)]);
    let m = Lay { stand: w.get("stand"), front_stand: 0.0, wide: w.get("wide"), lap: -w.get("gap"), at: None };
    let laid = lay(&neck, shoulder, &h.behind, &m).map_err(told)?;
    let Some([front_roll, back_roll]) = laid.roll.clone() else { return Err(no_room()) };
    let up = ends(&front_roll).ok_or_else(no_room)?.0;
    let outer = |more: f64| {
        let plain = laid.outer(z, w.get("fall"), more);
        let (Some(q), Some(top)) = (plain.nodes.get(1).map(|n| n.p), last(&plain)) else { return Err(no_room()) };
        let on = through_way(z, q, top);
        let chord = (q - z).normalize();
        let leaves = 2.0 * chord.dot(on) * chord - on;
        Ok(line([arc(z, leaves, q, on)].into_iter().chain(plain.iter_segments().skip(1))))
    };
    let plain = outer(0.0)?;

    // The under collar's seam runs square to the fold, as far below the neck's end as was said.
    let radius = z.distance(a);
    let d = radius - w.get("under");
    if d < 3.0 {
        return Err(no_room());
    }
    let (c, right) = (z + d * up, turned(up, 90.0));
    let o =
        crossings(&between(c, c + 60.0 * right), &plain).into_iter().min_by(|p, q| p.distance(c).total_cmp(&q.distance(c))).ok_or_else(no_room)?;
    let beside = d / (0.5 * laid.angle).cos();
    let [n, s] = [&neck, &laid.sewn[0]].map(|l| along(l, beside));
    let (n, s) = (n.ok_or_else(no_room)?, s.ok_or_else(no_room)?);
    let to_o = far(&plain, o);
    let sewn = joined(&[&backwards(&laid.sewn[1]), &backwards(&stretch(&laid.sewn[0], beside, radius)?)]);
    let (end, top) = first(&sewn).zip(last(&plain)).ok_or_else(no_room)?;
    let outline = ring(&[&sewn, &line([straight(s, o)]), &stretch(&plain, to_o, long(&plain))?]);
    let mut under = collar::Part::new(What::UnderCollar, outline, sewn.clone()).centred(end, top);
    under.roll = Some(joined(&[&stretch(&front_roll, d, radius)?, &back_roll]));
    under.notches.push((Mark::Shoulder, last(&laid.sewn[0]).ok_or_else(no_room)?));
    under.notches.push((Mark::Match, c));
    let mut parts = vec![part(under.turned(h.body.frame))];

    // What is below that seam unfolds and stays on the front; the facing takes all of it.
    let unfold = Affine::reflect(z, up);
    let there = h.body.on_shoulder(w.get("facingShoulder")).map_err(told)?;
    let (low, mut larger) = (h.body.low_point(), h.body.clone());
    let lapel = stretch(&plain, 0.0, to_o)?.turned(unfold);
    let rest = stretch(&neck, beside, radius)?;
    let whole_neck = divided(joined(&[&lapel, &line([straight(unfold * o, n)]), &rest]), unfold * o);
    let overlap = w.get("overlap");
    h.body.rebuild(overlap, &whole_neck, lapel.segments()).map_err(told)?;
    if w.on("facing") {
        let outer = outer(w.get("roll"))?.turned(unfold);
        let (top, end) = (last(&outer).ok_or_else(no_room)?, unfold * end);
        let behind = Behind { seam: backwards(&backwards(&laid.sewn[1])).turned(unfold), arrives: Vec2::ZERO, out: (top - end).normalize() };
        attach(&mut larger, w.get("overlap"), &outer, &behind).map_err(told)?;
        let roll = joined(&[&front_roll, &back_roll]).turned(unfold);
        parts.push(shawl_facing(&h, &larger, there, z, &behind, top, roll)?);
    }
    out.say("Collar seam", long(&sewn), Unit::Cm);
    out.say(TAKES, long(&rest) + h.necks_behind(), Unit::Cm);
    out.say("Under collar's seam to the front", s.distance(o), Unit::Cm);
    let mut change = front_change(&h, &rest, &between(z, c), between(fold.at_centre(), low));
    change.notches.push(h.body.frame * c);
    put(&mut out, &h, change, parts);
    whole(out)
}

/// `line` with a seam ending at its corner `at`.
pub(super) fn divided(mut line: Line, at: Point) -> Line {
    let there = |n: &&mut Node| n.p.distance(at) < SAME;
    line.nodes.iter_mut().filter(there).for_each(|n| n.divides = true);
    line
}
