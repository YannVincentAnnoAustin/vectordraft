//! A front that wraps over the other one, cut in two below the bust.

use kurbo::{Affine, Point, Vec2};

use super::bust::{Bust, Moves, REACH};
use super::cuts::{dot, region};
use super::gather::{GATHER, GATHER_FROM, GATHER_TO, below, noted, up_side, worn};
use super::{BUST, FRONT};
use crate::book::darts::shared::Res;
use crate::book::shape::torso::Role;
use crate::book::{Ask, Field, Kind, NO_ROOM, Outcome, Part, Pick, Unit, Work};
use crate::bridge::{Bit, Join, bridged, outline, wedge};
use crate::lay_on::run::{at, chain, end, far_along, hit, long, part, start, straight};
use crate::measure::seams;
use crate::shape::{Line, Piece, backwards};

pub const FORMS: &[(&str, &str)] = &[("wrap", "Wrapped Front"), ("hint", "Whole Front with Pleats from One Side")];
pub const OVER: Affine = Affine::new([-1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

pub fn kind() -> Kind {
    Kind {
        key: "wrapFront",
        label: "Wrapped Front with Gathers",
        chapter: BUST,
        about: "Makes a front that wraps over the other one, or one that only looks wrapped, with the darts gathered into the seam below the bust.",
        asks: vec![Ask::one(Pick::Piece, FRONT)],
        fields: vec![
            Field::choice("form", "Form", FORMS),
            Field::cm("beside", "Edge Begins beside the Neck by", 1.0, 0.0, 10.0).with("form", 0),
            Field::cm("beyond", "Edge Ends beyond the Centre by", 8.0, 2.0, 25.0).with("form", 0),
            Field::cm("low", "Seam Begins beyond the Centre by", 4.0, 0.0, 20.0).with("form", 0),
            Field::cm("corner", "Corner of the Seam beside the Centre by", 5.0, 0.0, 15.0).with("form", 0),
            Field::cm("high", "Corner above the Hem by", 14.0, 3.0, 40.0).with("form", 0),
            Field::cm("side", "Seam at the Side above the Hem by", 8.0, 1.0, 40.0),
            Field::cm("first", "Gathers Begin after the Corner by", 3.0, 0.0, 15.0).with("form", 0),
            Field::cm("smooth", "Gathers Begin after the End of the Slash by", 15.5, 1.0, 40.0).with("form", 1),
            Field::cm("last", "Gathers End before the Side by", 12.0, 0.5, 30.0).starting("form", &[12.0, 10.0]),
            Field::cm("more", "Extra Width in the Gathers", 4.0, 0.0, 12.0).with("form", 0),
            Field::cm("pinch", "Shorten the Wrapped Edge by", 1.0, 0.0, 4.0).with("form", 0),
            Field::cm("facing", "Facing Width", 3.0, 0.0, 10.0).with("form", 0),
            Field::count("pleats", "Number of Pleats", 2.0, 0.0, 2.0).with("form", 1),
            Field::cm("deep", "Pleat Depth at the Side", 6.0, 0.5, 16.0).with("form", 1),
        ],
    }
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let b = Bust::of(w)?;
    let mut out = if w.count("form") == 0 { wrapped(w, &b)? } else { super::aslant::run(w, &b)? };
    noted(&mut out, &b);
    Ok(out)
}

/// The points and the line of the seam of a wrapped front, on the common drawing.
struct Course {
    /// Where the wrapped edge begins on the shoulder.
    from: f64,
    edge: Line,
    /// The hem from the end of the edge to where the seam begins, and on to the centre.
    hem: [Line; 2],
    line: Line,
    corner: f64,
    side: f64,
}

fn course(w: &Work<'_>, b: &Bust<'_>, o: &super::bust::Open<'_>) -> Res<Course> {
    let [s0, _] = b.role(Role::Shoulder);
    let [h0, c0] = b.role(Role::Hem);
    let from = s0 + w.get("beside");
    if from > o.at - 0.5 {
        return Err("The edge has to begin between the neck and the dart in the shoulder".into());
    }
    let hem = o.arc(h0, c0)?;
    let (beyond, low, whole) = (w.get("beyond"), w.get("low"), long(&hem));
    if low > beyond - 0.5 || beyond > whole - 1.0 {
        return Err("The seam has to begin between the centre and the end of the wrapped edge".into());
    }
    let mirrored = |a: f64, z: f64| part(&hem, whole - z, whole - a).map(|l| l.turned(OVER)).unwrap_or_default();
    let hems = [mirrored(low, beyond), if low > 1e-6 { mirrored(0.0, low) } else { dot(end(&hem)) }];
    let x = end(&hem).x + w.get("corner");
    let under = hit(&hem, Point::new(x, b.tip.y), Vec2::new(0.0, 1.0)).and_then(|cm| at(&hem, cm)).ok_or(NO_ROOM)?;
    let corner = under - Vec2::new(0.0, w.get("high"));
    let side = up_side(o, w.get("side"))?;
    let (first, last) = (start(&backwards(&hems[1])), o.point(side)?);
    let first = if low > 1e-6 { end(&backwards(&hems[1])).lerp(first, 1.0) } else { first };
    let one = straight(first, corner);
    let edge = straight(o.point(from)?, start(&hems[0]));
    Ok(Course { from, edge, line: chain(&[&one, &straight(corner, last)]), corner: long(&one), side, hem: hems })
}

fn wrapped(w: &Work<'_>, b: &Bust<'_>) -> Res<Outcome> {
    let o = worn(b)?;
    let c = course(w, b, &o)?;
    let tip = b.tip;
    let whole = long(&c.line);
    let q = below(&c.line, tip);
    if at(&c.line, q).is_none_or(|p| p.y < tip.y + 0.5) {
        return Err("The seam has to run below the bust point. Set its corner or its end at the side lower".into());
    }
    let [n1, n2] = [c.corner + w.get("first"), whole - w.get("last")];
    if q < n1 + 0.2 || q > n2 - 0.2 {
        return Err("The bust point has to lie above the gathers. Let them begin nearer to the corner or end nearer to the side".into());
    }
    // The upper part turns about the bust point: near the neck to shorten the edge, beside it to close the dart.
    let foot = at(&c.edge, far_along(&c.edge, tip)).ok_or(NO_ROOM)?;
    if (tip - foot).x < 1.0 {
        return Err("The wrapped edge runs over the bust point. Let it begin nearer to the neck".into());
    }
    let near = wedge(foot, tip, end(&c.edge) - start(&c.edge), w.get("pinch")).ok_or(NO_ROOM)?;
    let outer = near * o.close();
    let (e, p) = ((n2 - 1.0).max(0.5 * (q + n2)), o.point(b.notch())?);
    let on = at(&c.line, e).ok_or(NO_ROOM)?;
    let last = outer * wedge(on, p, end(&c.line) - on, w.get("more")).ok_or("The piece can't be opened that far there")?;
    let sew = |x: f64, y: f64, by: Affine| part(&c.line, x, y).map(|l| l.turned(by)).ok_or(NO_ROOM);
    let gathers = bridged(&[sew(n1, q, Affine::IDENTITY)?, sew(q, e, outer)?, sew(e, n2, last)?], 7.0);
    let seam = chain(&[&sew(0.0, n1, Affine::IDENTITY)?, &gathers, &sew(n2, whole, last)?]);
    let edge = straight(near * start(&c.edge), end(&c.edge));
    let mut bits = o.bits(o.at, b.notch(), outer, Join::Kept)?;
    bits.extend(o.bits(b.notch(), c.side, last, Join::On)?);
    bits.push(Bit::new(backwards(&seam), Join::On));
    bits.push(Bit::new(backwards(&c.hem[0]), Join::On));
    bits.push(Bit::new(backwards(&edge), Join::On));
    bits.extend(o.bits(c.from, o.at, near, o.closed())?);
    let upper = outline(&bits, REACH);

    let t = dot(tip);
    let (lead, mid, tail) = (sew(0.0, q, Affine::IDENTITY)?, sew(q, e, Affine::IDENTITY)?, sew(e, whole, Affine::IDENTITY)?);
    let regions = [
        (region(&[&o.arc(c.from, o.at)?, &t, &dot(foot)]), near),
        (region(&[&backwards(&lead), &backwards(&c.hem[0]), &dot(foot), &t]), Affine::IDENTITY),
        (region(&[&o.arc(o.at, b.notch())?, &backwards(&mid), &t]), outer),
        (region(&[&o.arc(b.notch(), c.side)?, &backwards(&tail)]), last),
    ];
    let mut moves: Moves = vec![];
    for (l, by) in &regions {
        moves.extend(o.flat.refined(l, *by));
        moves.extend(o.flat.refined(&l.turned(OVER), *by * OVER));
    }
    let mut one = b.part("Vorderteil oben", &upper, &moves);

    let [h0, c0] = b.role(Role::Hem);
    let mut bits = o.bits(c.side, h0, Affine::IDENTITY, Join::On)?;
    bits.extend(o.bits(h0, c0, Affine::IDENTITY, Join::On)?);
    if w.get("low") > 1e-6 {
        bits.push(Bit::new(backwards(&c.hem[1]), Join::On));
    }
    bits.push(Bit::new(c.line.clone(), Join::On));
    let lower = outline(&bits, REACH);
    let moves: Moves = [Affine::IDENTITY, OVER].iter().flat_map(|m| o.flat.refined(&lower.turned(*m), *m)).collect();
    let mut two = b.part("Vorderteil unten", &lower, &moves);
    for (cm, by) in [(n1, Affine::IDENTITY), (n2, last)] {
        let p = at(&c.line, cm).ok_or(NO_ROOM)?;
        one.notches.push(b.point_on_page(by * p));
        two.notches.push(b.point_on_page(p));
    }
    (one.count, two.count) = (2, 2);
    let mut out = Outcome::default();
    out.say("Wrapped edge", long(&edge), Unit::Cm);
    out.say("Seam up to the first notch, on both parts", n1, Unit::Cm);
    out.say(GATHER_TO, n2 - n1, Unit::Cm);
    out.say(GATHER_FROM, long(&gathers), Unit::Cm);
    out.say("Seam behind the second notch, on both parts", whole - n2, Unit::Cm);
    let strip = if w.get("facing") > 0.0 { Some(faced(b, &one, &edge, w.get("facing"))?) } else { None };
    out.parts = vec![one, two];
    out.parts.extend(strip);
    out.notes.push(GATHER);
    out.notes.push("The front is cut twice, the second one turned over; both wrap at the centre");
    Ok(out)
}

/// The facing along the straight edge of `on`.
fn faced(b: &Bust<'_>, on: &Part, edge: &Line, wide: f64) -> Res<Part> {
    let mid = b.point_on_page(start(edge).midpoint(end(edge)));
    let piece = Piece { outline: on.outline.clone(), inner: vec![] };
    let all = seams(&piece.outline);
    let far = |i: &usize| all.get(*i).and_then(|s| crate::measure::seam_line(&piece.outline, s).nearest(mid)).map_or(f64::INFINITY, |n| n.distance);
    let seam = (0..all.len()).min_by(|x, y| far(x).total_cmp(&far(y))).ok_or(NO_ROOM)?;
    let made = crate::facing::facing(&piece, seam, wide).map_err(|e| e.to_string())?;
    let mut strip = Part::new("Beleg", made.piece.outline);
    strip.grain = Some((mid.lerp(crate::book::clicks::within(&strip.outline), 1.0), b.down()));
    strip.count = 2;
    let old = on.from.as_ref();
    strip.from = old.map(|(i, from)| (*i, made.segments.iter().map(|s| s.and_then(|s| from.get(s).copied().flatten())).collect()));
    Ok(strip)
}
