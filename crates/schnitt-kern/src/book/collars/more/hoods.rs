//! Hoods from the lengths of the necks: one with a dart where it meets the shoulder, and one with a seam at the side.
//!
//! The end of the neck behind is at the origin, the hood goes up from there and to the left to the face.

use kurbo::{CubicBez, Point, Vec2};

use super::common::{Lengths, Res, between, drawn, far, flow, lower_back, lower_front, necks_asked, no_room, part, told, whole, wider};
use crate::book::{Field, Kind, Look, Outcome, Part, Unit, Work};
use crate::collar::curve::{along, arc, ends, first, joined, last, left, line, long, ring, round, solve};
use crate::collar::{self, CollarError, Mark, What};
use crate::shape::{Line, backwards};

const UP: Vec2 = Vec2::new(0.0, -1.0);
/// How far the neck is below its end behind where the dart is (cm).
const LOW: f64 = 2.0;
/// How far the close hood comes in at the back of the neck (cm).
const IN: f64 = 1.5;

pub fn kinds() -> Vec<Kind> {
    let sizes = |height: f64, width: f64, corner: f64| {
        [
            Field::cm("height", "Height from Neck to Crown", height, 15.0, 60.0),
            Field::cm("girth", "Width from Face to Back of the Head", width, 15.0, 50.0),
            Field::cm("corner", "Curve off the Corner by", corner, 2.0, 12.0),
            Field::cm("dart", "Width of the Dart", 3.5, 1.0, 8.0),
        ]
    };
    let necks = || [wider(1.5), lower_front(1.5), lower_back(0.75)];
    let mut dart = vec![Field::choice("fit", "Shape", &[("loose", "Loose, Away from the Face"), ("close", "Close to the Head")])];
    let [height, width, corner, wide] = sizes(33.0, 28.0, 6.0);
    dart.extend([height.starting("fit", &[33.0, 32.0]), width.starting("fit", &[28.0, 27.0]), corner, wide]);
    dart.extend([
        Field::cm("dartLength", "Length of the Dart", 14.0, 4.0, 25.0),
        Field::cm("deeper", "Lower in Front by", 4.5, 0.0, 15.0).with("fit", 0),
        Field::cm("forward", "Front Edge Curved Forward by", 6.0, 0.0, 12.0).with("fit", 0),
        Field::cm("overlap", "Overlap in Front", 0.0, 0.0, 12.0).with("fit", 1),
        Field::cm("overlapHigh", "Height of the Overlap", 8.5, 2.0, 20.0).with("fit", 1),
    ]);
    dart.extend(necks());
    let mut side = vec![Field::tick("fold", "Upper Edge on the Fold", true)];
    side.extend(sizes(32.0, 27.0, 5.0));
    side.extend([Field::cm("shift", "Seam Behind the Shoulder by", 1.5, 0.0, 5.0)]);
    side.extend(necks());
    vec![
        Kind {
            key: "hoodDart",
            label: "Hood with a Dart at the Neck",
            chapter: "Hoods",
            about: "Two halves with a seam over the head and a dart at the shoulder; loose and away from the face, or close.",
            asks: necks_asked(),
            fields: dart,
        },
        Kind {
            key: "hoodSide",
            label: "Hood with a Side Seam",
            chapter: "Hoods",
            about: "A front and a back part; the seam between them runs from the shoulder up to the crown.",
            asks: necks_asked(),
            fields: side,
        },
    ]
}

/// The neck of a hood, open for a dart in between.
struct Neck {
    /// From the centre back to the dart, and from the dart to the front.
    behind: Line,
    front: Line,
    /// Where the front ends.
    end: Point,
}

impl Neck {
    /// `behind` and `front` are the lengths, `deep` is how far down the front ends.
    fn new(start: Point, on: Vec2, [behind, front]: [f64; 2], (dart, deep): (f64, f64), loose: bool) -> Res<Self> {
        let back = |x: f64| line([round(start, start + 0.5 * x / on.x.abs() * on, Point::new(start.x - x, LOW))]);
        let bad = || told(CollarError::NoLength);
        let wide = solve((1.0, behind), |x| long(&back(x)) - behind).ok_or_else(bad)?;
        let from = Point::new(start.x - wide - dart, LOW);
        let before = |x: f64| {
            let end = Point::new(from.x - x, deep);
            if loose { line([round(from, Point::new(end.x, from.y), end)]) } else { line([round(from, from.lerp(end, 0.5) + 0.06 * x * UP, end)]) }
        };
        let x = solve((0.5, front), |x| long(&before(x)) - front).ok_or_else(|| String::from("The hood reaches lower in front than the neck is long"))?;
        Ok(Self { behind: back(wide), front: before(x), end: Point::new(from.x - x, deep) })
    }
}

/// The back of the head from `top`, which is reached along `on`, round the corner to the neck behind.
fn head(top: Point, on: Vec2, [corner, off]: [f64; 2], start: Point) -> Res<Line> {
    let (low, edge) = (Point::new(0.0, -0.5 * corner), Point::new(0.0, -corner));
    let far = (edge - top).cross(low - top).abs() / low.distance(top);
    let full = (1.0 - off / far) / 0.75;
    if !(0.1..=1.0).contains(&full) {
        return Err("The curve lies too far from the corner or too near it".into());
    }
    let down = (start - low).normalize();
    let bow = CubicBez::new(top, top + full * edge.distance(top) * on.normalize(), low.lerp(edge, full), low);
    Ok(line([bow, CubicBez::new(low, low + 0.2 * low.distance(start) * Vec2::new(0.0, 1.0), start - 0.4 * low.distance(start) * down, start)]))
}

/// The neck's measures: front and back, and how deep the front ends.
fn measures(w: &Work<'_>) -> Res<(Lengths, f64)> {
    let of = Lengths::of(w)?;
    let deep = of.across + w.get("lowerFront");
    Ok((of, deep))
}

fn said(out: &mut Outcome, necks: f64, seam: f64) {
    out.say("Both necks", necks, Unit::Cm);
    out.say("Hood's neck seam without the dart", seam, Unit::Cm);
}

pub fn with_dart(w: &Work<'_>) -> Res<Outcome> {
    let (of, deep) = measures(w)?;
    let loose = w.count("fit") == 0;
    let deep = if loose { deep + w.get("deeper") } else { deep };
    let (height, width, dart) = (w.get("height"), w.get("girth"), w.get("dart"));
    let start = Point::new(if loose { 0.0 } else { -IN }, 0.0);
    let (corner, middle) = (Point::new(-width, -height), Point::new(-0.5 * width, -height));
    let below = start - Point::new(0.0, -0.5 * height);
    // The neck begins square to the seam behind.
    let on = -left(below.normalize());
    let on = if on.x > 0.0 { -on } else { on };
    let necks = [of.necks.back, of.necks.front];
    let neck = Neck::new(start, on, necks, (dart, deep), loose)?;
    let end = neck.end;
    if end.x < corner.x + 1.0 && loose || end.x < corner.x - 8.0 {
        return Err("The hood is not wide enough for this neck".into());
    }
    // The front edge up to the crown's seam, which leaves it square.
    let up = (corner - end).normalize();
    let edge = if loose {
        let share = end.y / (end.y - corner.y);
        let q = end.lerp(corner, share) - Vec2::new(w.get("forward"), 0.0);
        let up = (corner - q).normalize();
        let top = q + (middle - q).dot(up) * up;
        if w.get("forward") > 0.0 {
            joined(&[&flow(&[(end, Vec2::new(-1.0, 0.0)), (q, up)]), &between(q, top)])
        } else {
            joined(&[&between(end, q), &between(q, top)])
        }
    } else {
        between(end, end + (middle - end).dot(up) * up)
    };
    let top = last(&edge).ok_or_else(no_room)?;
    let crown = joined(&[&between(top, middle), &head(middle, middle - top, [height, w.get("corner")], start)?]);
    let (a, b) = (last(&neck.behind).ok_or_else(no_room)?, first(&neck.front).ok_or_else(no_room)?);
    let tip = a.midpoint(b) + (w.get("dartLength") + LOW) * UP;
    let legs = joined(&[&between(a, tip), &between(tip, b)]);
    let mut seam = long(&neck.behind) + long(&neck.front);
    let mut around = vec![neck.behind.clone(), legs, neck.front.clone()];
    let mut notches = vec![(Mark::Shoulder, a), (Mark::Shoulder, b)];
    let over = if loose { 0.0 } else { w.get("overlap") };
    if over > 0.0 {
        let on = ends(&neck.front).ok_or_else(no_room)?.1;
        let (p, high) = (end + over * on, w.get("overlapHigh"));
        let side = -left(on);
        let side = if side.y > 0.0 { -side } else { side };
        let q = p + high * side;
        let meets = along(&edge, high + 0.8 * over).ok_or_else(no_room)?;
        let first_part = far(&edge, meets);
        let rest = super::common::stretch(&edge, first_part, long(&edge))?;
        around.extend([between(end, p), between(p, q), line([arc(q, -on, meets, up)]), rest]);
        notches.push((Mark::CentreFront, end));
        seam += over;
    } else {
        around.push(edge.clone());
    }
    around.push(crown.clone());
    let sewn = neck.behind.clone();
    let mut p = collar::Part::new(What::Hood, ring(&around.iter().collect::<Vec<_>>()), sewn);
    p.grain = UP;
    p.notches = notches;
    let mut made = part(p);
    made.count = 2;
    let both = of.both() + over;
    let mut out = of.made(w, vec![made]);
    said(&mut out, both, seam);
    out.say("Front edge", long(&edge), Unit::Cm);
    out.notes.push("The dart meets the shoulder seam; it can be a pleat instead");
    whole(out)
}

pub fn with_side_seam(w: &Work<'_>) -> Res<Outcome> {
    let (of, deep) = measures(w)?;
    let (height, width, dart, shift) = (w.get("height"), w.get("girth"), w.get("dart"), w.get("shift"));
    let start = Point::new(-IN, 0.0);
    let on = {
        let square = left((start - Point::new(0.0, -0.5 * height)).normalize());
        if square.x > 0.0 { -square } else { square }
    };
    let neck = Neck::new(start, on, [of.necks.back - shift, of.necks.front + shift], (dart, deep), false)?;
    let (end, corner) = (neck.end, Point::new(-width, -height));
    let (a, b) = (last(&neck.behind).ok_or_else(no_room)?, first(&neck.front).ok_or_else(no_room)?);
    let x = a.midpoint(b).x;
    let waist = Point::new(x, -0.5 * height);
    if x - 1.5 < corner.x + 3.0 || x + 1.0 > -4.0 || end.x > x - 2.0 {
        return Err("The hood is not wide enough for this neck".into());
    }
    let side = |low: Point, top: Point| {
        let bow = |from: Point, to: Point| round(from, Point::new(from.x, from.y.midpoint(to.y)), to);
        joined(&[&backwards(&line([bow(waist, low)])), &line([bow(waist, top)])])
    };
    let behind = side(a, Point::new(x + 1.0, -height));
    let front = |lower: f64| side(b, Point::new(x - 1.5, -height + lower));
    let lower = solve((-2.0, 2.0), |lower| long(&behind) - long(&front(lower))).ok_or_else(|| told(CollarError::NoLength))?;
    let front = front(lower);
    let (high, crown) = (last(&front).ok_or_else(no_room)?, last(&behind).ok_or_else(no_room)?);

    // The front part's upper edge leaves the face's edge square.
    let up = (corner - end).normalize();
    let top = end + (high - end).dot(up) * up;
    let outline = ring(&[&neck.front, &between(end, top), &between(top, high), &backwards(&front)]);
    let mut face = collar::Part::new(What::HoodSide, outline, neck.front.clone());
    let fold = w.on("fold");
    (face.fold, face.grain) = (fold, UP);
    face.notches = vec![(Mark::Match, waist)];
    let back = head(crown, Vec2::new(1.0, 0.0), [height, w.get("corner")], start)?;
    let mut rear = collar::Part::new(What::HoodSide, ring(&[&neck.behind, &behind, &back]), neck.behind.clone());
    rear.grain = UP;
    rear.notches = vec![(Mark::Match, waist)];
    let named = |p: collar::Part, name: &str| -> Part {
        let mut made = part(p);
        made.name = name.into();
        made.count = if made.fold { 1 } else { 2 };
        made
    };
    let mut face = named(face, "Kapuze vorne");
    if fold {
        face.lines.push(drawn(between(top, high), "Umbruch", Look::Fold));
    }
    let both = of.both();
    let mut out = of.made(w, vec![face, named(rear, "Kapuze hinten")]);
    said(&mut out, both, long(&neck.behind) + long(&neck.front));
    out.say("Side seam, front", long(&front), Unit::Cm);
    out.say("Side seam, back", long(&behind), Unit::Cm);
    whole(out)
}
