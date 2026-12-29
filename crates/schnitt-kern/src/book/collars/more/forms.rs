//! More shapes for collars that [`crate::collar`] has: a choice of its own on each of them, whose first entry
//! leaves the collar as it is.

use kurbo::{Affine, Point, Vec2};

use super::common::{Halves, Lengths, QUARTER, Res, above, between, dipped, drawn, far, no_room, part, stretch, swelling, told, up_from, whole};
use super::folded::{Fold, TAKES, divided, front_change, put, shawl_facing};
use super::fronts::behind_only;
use crate::book::{Field, Kind, Look, Outcome, Unit, Work};
use crate::collar::curve::{along, arc, ends, first, joined, last, left, line, long, ring, rounded, straight};
use crate::collar::laid::{higher, through_way};
use crate::collar::shawl::{Behind, attach, edge};
use crate::collar::{self, Half, Mark, Settings, Tick, What};
use crate::shape::backwards;
use crate::split::crossings;

const FORM: &str = "form";
const MORE: usize = Field::NOT_FIRST;

const SHIRTS: &[(&str, &str)] = &[
    ("plain", "Simple"),
    ("classic", "Classic"),
    ("kent", "Kent"),
    ("wide", "Wide Open, Short Points"),
    ("buttoned", "Buttoned-Down Points"),
    ("high", "High Stand with Two Buttons"),
    ("casual", "Casual, Wide Collar"),
    ("casualNarrow", "Casual, Narrower Collar"),
    ("trench", "Trench Coat Collar"),
    ("curved", "Strongly Curved, Long Points"),
];

const STANDS: &[(&str, &str)] =
    &[("level", "Level Behind"), ("third", "High, Lowest at the Front Third"), ("quarter", "Low, Lowest at the Front Quarter")];

/// `fields` with other start values where the choice stands elsewhere.
fn starting(fields: &mut [Field], key: &str, all: &'static [f64]) {
    fields.iter_mut().filter(|f| f.key == key).for_each(|f| f.starts = Some((FORM, all)));
}

/// `kind` with the choice of shapes this file has for it.
pub fn with_forms(mut kind: Kind) -> Kind {
    let fields = &mut kind.fields;
    match kind.key {
        "shirtStand" => {
            let mut set = |key: &str, all: &'static [f64]| starting(fields, key, all);
            set("stand", &[3.0, 3.0, 3.0, 2.8, 3.0, 4.0, 3.5, 3.5, 4.0, 2.7]);
            set("fall", &[4.5, 4.0, 4.0, 3.6, 4.0, 5.0, 4.8, 4.5, 7.0, 7.0]);
            set("raise", &[3.0, 1.2, 1.2, 1.2, 1.2, 2.5, 1.2, 1.2, 9.0, 9.5]);
            set("frontRaise", &[1.5, 1.4, 1.4, 1.4, 1.4, 1.4, 1.4, 1.4, 3.0, 2.5]);
            set("front", &[6.0, 8.5, 7.0, 6.5, 9.0, 9.0, 7.2, 6.7, 10.0, 12.2]);
            set("point", &[1.5, 0.0, -0.5, -3.0, 2.0, 0.0, 1.5, 1.5, 8.0, 10.0]);
            set("overlap", &[1.5, 1.75, 1.75, 1.75, 1.75, 1.75, 1.5, 1.5, 0.0, 0.0]);
            let at = fields.iter().position(|f| f.key == "stand").map_or(0, |i| i + 1);
            let stand_front = Field::cm("standFront", "Stand Height in Front", 3.0, 0.5, 8.0);
            fields.insert(at, stand_front.starting(FORM, &[3.0, 2.8, 2.8, 2.8, 2.8, 3.8, 3.0, 3.0, 4.0, 2.7]).with(FORM, MORE));
            fields.extend([
                Field::cm("lift", "Raise the Stand at the Centre Back by", 0.7, 0.0, 5.0)
                    .starting(FORM, &[0.7, 0.7, 0.7, 0.7, 0.7, 0.7, 0.7, 0.7, 0.0, 0.0])
                    .with(FORM, MORE),
                Field::cm("slant", "Front Edge of the Stand Leans Back by", 0.0, 0.0, 4.0)
                    .starting(FORM, &[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 2.0, 1.5])
                    .with(FORM, MORE),
                Field::cm("bow", "Curve of the Collar's Seam", 0.0, 0.0, 6.0)
                    .starting(FORM, &[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 3.0, 3.0])
                    .with(FORM, MORE),
                Field::count("buttons", "Buttons on the Stand", 1.0, 0.0, 3.0)
                    .starting(FORM, &[1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 0.0, 0.0])
                    .with(FORM, MORE),
                Field::tick("tipButton", "Buttonhole in the Points", false)
                    .starting(FORM, &[0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0])
                    .with(FORM, MORE),
            ]);
            fields.insert(0, Field::choice(FORM, "Shape", SHIRTS));
        }
        "standStraight" => {
            let mut set = |key: &str, all: &'static [f64]| starting(fields, key, all);
            set("height", &[4.0, 7.0, 3.3]);
            set("frontRaise", &[0.5, 0.7, 1.2]);
            set("overlap", &[0.0, 0.0, 1.5]);
            set("round", &[0.0, 0.0, 1.5]);
            set("wider", &[0.5, 0.0, 0.0]);
            set("lowerFront", &[0.5, 0.0, 0.0]);
            set("lowerBack", &[0.2, 0.0, 0.0]);
            fields.extend([
                Field::cm("front", "Height in Front", 7.0, 0.5, 20.0).starting(FORM, &[4.0, 7.0, 3.0]).with(FORM, MORE),
                Field::cm("lift", "Raise the Seam at the Centre Back by", 0.7, 0.0, 5.0).with(FORM, MORE),
                Field::cm("slant", "Upper Corner in Front Leans Back by", 0.5, 0.0, 4.0).starting(FORM, &[0.0, 0.5, 0.0]).with(FORM, MORE),
                Field::cm("tunnel", "Line for a Cord Below the Upper Edge", 0.0, 0.0, 10.0).with(FORM, MORE),
                Field::cm("zip", "Zip for a Hood, Half as Long as", 0.0, 0.0, 20.0).with(FORM, MORE),
            ]);
            fields.insert(0, Field::choice(FORM, "Shape", STANDS));
        }
        "cutOnFront" => {
            // How the seam swings behind counts only where the front goes on to there.
            fields.iter_mut().filter(|f| f.key == "spring").for_each(|f| f.with = Some(("behind", 0)));
            fields.extend([
                Field::cm("backHeight", "Height at the Centre Back", 4.0, 0.5, 15.0).with("behind", 1),
                Field::cm("rise", "Raise the Standing Collar at the Shoulder by", 0.8, 0.0, 4.0).with("behind", 1),
                Field::cm("backOpen", "Open Its Upper Edge by", 0.0, 0.0, 3.0).with("behind", 1),
            ]);
            fields.insert(0, Field::choice("behind", "Collar Behind", &[("cutOn", "In One with the Front"), ("own", "A Piece of Its Own")]));
        }
        "shawl" => {
            fields.extend([
                Field::cm("underAt", "Seam of the Under Collar Below the Neck Point", 4.0, 0.5, 20.0).with("under", 1),
                Field::cm("secondWidth", "Width There", 5.0, 0.5, 60.0).with("second", 1),
                Field::cm("secondAt", "Measured from the Lower End of the Fold", 7.0, 1.0, 40.0).with("second", 1),
            ]);
            let ticks = [Field::tick("under", "Under Collar of Its Own", false), Field::tick("second", "A Second Width Farther Down", false)];
            let at = fields.iter().position(|f| f.key == "begin").unwrap_or(0);
            fields.splice(at..at, ticks);
        }
        _ => {}
    }
    kind
}

/// A standing collar whose seam is lowest near the front.
pub fn dipped_stand(w: &Work<'_>) -> Res<Outcome> {
    let of = Lengths::of(w)?;
    let (neck, over) = (of.both(), w.get("overlap"));
    let share = if w.count(FORM) == 1 { 1.0 / 3.0 } else { QUARTER };
    let sewn = dipped(neck, over, [w.get("lift"), w.get("frontRaise")], share)?;
    let (whole_seam, height, front) = (long(&sewn), w.get("height"), w.get("front"));
    let wide = |cm: f64| height + (front - height) * (cm / neck).min(1.0);
    let upto = 0.8 * whole_seam;
    let start = swelling(&sewn, [0.0, upto], 5, |cm| -wide(cm))?;
    let (end, on) = (last(&sewn).ok_or_else(no_room)?, ends(&sewn).ok_or_else(no_room)?.1);
    let corner = end + front * up_from(on) - w.get("slant") * on;
    let (p, d) = (last(&start).ok_or_else(no_room)?, ends(&start).ok_or_else(no_room)?.1);
    let top = joined(&[&start, &line([arc(p, d, corner, on)])]);
    let (low, high) = (first(&sewn).ok_or_else(no_room)?, first(&top).ok_or_else(no_room)?);
    let outline = rounded(ring(&[&sewn, &between(end, corner), &backwards(&top)]), corner, w.get("round")).map_err(told)?;
    let mut p = collar::Part::new(What::Collar, outline, sewn.clone()).centred(low, high);
    p.notches.push((Mark::Shoulder, along(&sewn, of.necks.back).ok_or_else(no_room)?));
    p.notches.push((Mark::CentreFront, along(&sewn, neck).ok_or_else(no_room)?));
    let mut made = part(p);
    let (tunnel, zip) = (w.get("tunnel"), w.get("zip"));
    if tunnel > 0.0 {
        if tunnel > height.min(front) - 0.5 {
            return Err("The line for the cord lies below the collar".into());
        }
        let length = long(&top);
        let below = swelling(&top, [0.0, length], 8, |_| tunnel)?;
        // It ends at the front edge.
        let edge = between(end - 0.1 * (corner - end), corner);
        let stop = crossings(&below, &edge).first().map_or_else(|| long(&below), |p| far(&below, *p));
        made.lines.push(drawn(stretch(&below, 0.0, stop)?, "Tunnel", Look::Plain));
    }
    if zip > 0.0 {
        let to = Point::new(low.x - zip, low.y - 0.5 * height);
        made.lines.push(drawn(between(Point::new(low.x, to.y), to), "Reißverschluss Kapuze", Look::Plain));
    }
    let mut out = of.made(w, vec![made]);
    out.say("Both necks", neck, Unit::Cm);
    out.say("Collar seam with overlap", whole_seam, Unit::Cm);
    whole(out)
}

/// The collar is cut in one with the front up to the shoulder; behind it is a piece of its own.
pub fn own_back(w: &Work<'_>) -> Res<Outcome> {
    let (Some((t, front)), Some((u, back))) = (w.taken(0), w.taken(1)) else { return Err(no_room()) };
    let h = Halves::of(w)?;
    let mut set = Settings::of(collar::Kind::CutOn);
    for f in w.kind.fields.iter().filter(|f| f.key != "round") {
        if let Some(field) = collar::Field::from_key(f.key) {
            set.set(field, w.values.get(f));
        }
    }
    set.set(collar::Field::Round, 0.0);
    // The back's facing is not used, so it must not be in the way.
    set.set(collar::Field::BackFacing, 0.5);
    set.tick(Tick::Facing, w.on("facing"));
    // Both are laid upright for this, and the front goes back to where it was.
    let to = h.body.frame;
    let upright = |g: &crate::book::Given, by: Affine| crate::shape::Piece { outline: g.piece.outline.turned(by), inner: vec![] };
    let (a, b) = (upright(front, to.inverse()), upright(back, h.behind.frame.inverse()));
    let made = collar::collar(Half { piece: &a, neck: t.seam }, Half { piece: &b, neck: u.seam }, &set).map_err(told)?;
    let mut out = h.told();
    out.changes.extend(made.front.map(|c| {
        let inner = front.piece.inner.clone();
        let from = (0..inner.len()).collect();
        let piece = crate::shape::Piece { outline: c.piece.outline.turned(to), inner };
        super::super::change(t.piece, collar::Changed { piece, from, roll: None, ..c })
    }));
    out.changes.extend(h.back_change());
    out.parts = made.parts.into_iter().filter(|p| p.what == What::FrontFacing).map(|p| part(p.turned(to))).collect();
    let (stand, sewn) = behind_only(h.necks_behind(), [w.get("backHeight"), w.get("height")], w.get("rise"), w.get("backOpen"))?;
    out.parts.extend(above(w, vec![stand]));
    out.say("Standing collar's seam behind", long(&sewn), Unit::Cm);
    out.say("Collar at the shoulder, front and back", w.get("height"), Unit::Cm);
    whole(out)
}

/// The shawl collar with a second width, or with an under collar that is cut off the front.
pub fn shawl(w: &Work<'_>) -> Res<Outcome> {
    let mut h = Halves::of(w)?;
    let mut out = h.told();
    let fold = Fold::of(&h)?;
    let (z, up, low, stand) = (fold.z, fold.up, h.body.low_point(), w.get("stand"));
    let (neck, back) = (h.body.neck(), h.necks_behind());
    let behind = Behind::new(h.body.shoulder_point(), up, back, w.get("spring")).map_err(told)?;
    let end = behind.end() + (stand + higher(stand)) * behind.out;
    let outer = |more: f64| -> Res<crate::shape::Line> {
        let sizes = [w.get("fall"), w.get("down"), w.get("width")];
        let plain = edge(z, (fold.over, up), (end, &behind), sizes, w.on("corner"), more);
        if !w.on("second") {
            return Ok(plain);
        }
        let place = z + w.get("secondAt") * up + (w.get("secondWidth") + more) * left(up);
        let (wide, top) = (plain.nodes.get(1).map(|n| n.p).ok_or_else(no_room)?, last(&plain).ok_or_else(no_room)?);
        if (wide - place).dot(up) < 1.0 {
            return Err("The second width has to lie below the first one".into());
        }
        let on = through_way(z, place, wide);
        if w.on("corner") {
            return Ok(joined(&[
                &line([arc(z, left(up) + 0.3 * up, place, on), arc(place, on, wide, up)]),
                &stretch(&plain, far(&plain, wide), long(&plain))?,
            ]));
        }
        let next = through_way(place, wide, top);
        Ok(line([arc(z, Vec2::new(0.0, -1.0), place, on), arc(place, on, wide, next), arc(wide, next, top, behind.arrives)]))
    };
    let plain = outer(0.0)?;
    let top = last(&plain).ok_or_else(no_room)?;
    let roll = if stand > 0.0 { line([straight(z, fold.over), arc(fold.over, up, end, behind.arrives)]) } else { between(z, fold.over) };
    let there = h.body.on_shoulder(w.get("facingShoulder")).map_err(told)?;
    let (mut larger, overlap) = (h.body.clone(), w.get("overlap"));
    let (mut parts, mut taken, mut shown) = (vec![], behind.seam.clone(), roll.clone());
    if w.on("under") {
        // From the neck square to the fold to the outer edge.
        let whole_neck = long(&neck);
        let at = whole_neck - w.get("underAt");
        let n = along(&neck, at).filter(|_| at > 0.5).ok_or_else(no_room)?;
        let o = crossings(&between(n, n + 60.0 * left(up)), &plain).into_iter().min_by(|p, q| p.distance(n).total_cmp(&q.distance(n)));
        let o = o.ok_or("The seam of the under collar does not meet the outer edge here")?;
        let to_o = far(&plain, o);
        let rest = stretch(&neck, at, whole_neck)?;
        let sewn = joined(&[&backwards(&behind.seam), &backwards(&rest)]);
        let mut under = collar::Part::new(What::UnderCollar, ring(&[&sewn, &between(n, o), &stretch(&plain, to_o, long(&plain))?]), sewn.clone())
            .centred(behind.end(), top);
        under.notches.push((Mark::Shoulder, h.body.shoulder_point()));
        let cross = crossings(&roll, &between(n, o)).first().map(|p| far(&roll, *p)).ok_or_else(no_room)?;
        under.roll = Some(stretch(&roll, cross, long(&roll))?);
        parts.push(part(under.turned(h.body.frame)));
        shown = stretch(&roll, 0.0, cross)?;
        let lapel = stretch(&plain, 0.0, to_o)?;
        let edge_line = divided(joined(&[&lapel, &between(o, n), &rest]), o);
        h.body.rebuild(overlap, &edge_line, lapel.segments()).map_err(told)?;
        out.say("Under collar's neck seam", long(&sewn), Unit::Cm);
        out.say(TAKES, long(&rest) + back, Unit::Cm);
        out.say("Under collar's seam to the front", n.distance(o), Unit::Cm);
        taken = rest;
    } else {
        attach(&mut h.body, overlap, &plain, &behind).map_err(told)?;
        out.say("Collar seam behind", long(&behind.seam), Unit::Cm);
    }
    if w.on("facing") {
        let outer = outer(if w.on("upper") { w.get("roll") } else { 0.0 })?;
        attach(&mut larger, overlap, &outer, &behind).map_err(told)?;
        parts.push(shawl_facing(&h, &larger, there, z, &behind, last(&outer).ok_or_else(no_room)?, roll.clone())?);
    }
    let change = front_change(&h, &taken, &shown, between(fold.at_centre(), Point::new(0.0, low.y)));
    put(&mut out, &h, change, parts);
    whole(out)
}
