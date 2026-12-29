//! Pockets for tops and coats: one that stands out by darts at its corners, and a slit with raised ends.

use kurbo::{Affine, Point, Vec2};

use super::cloth::{FACING, facing, no_room, strip};
use crate::book::darts::shared::Res;
use crate::book::details::draw::{STITCH, button, cut, drawn, kind, rect, rounded};
use crate::book::details::pockets::across;
use crate::book::{Ask, Drawn, Field, Kind, Look, Outcome, Part, Pick, Unit, Work};
use crate::lay_on::run::{chain, close, end, long, start, straight};
use crate::made::curve::solved;
use crate::shape::{Line, SAME, backwards};
use crate::skirts::bow;
use crate::split::crossings;

const DOWN: Vec2 = Vec2::new(0.0, 1.0);
/// From the upper edge of the pocket up to the seam of its flap (cm).
const ABOVE: f64 = 0.5;
/// How far down the pocket and its flap are widest, as a share of the height.
const WIDEST: f64 = 0.7;
/// How much of the tab lies on the flap; the rest hangs below it.
const ON_FLAP: f64 = 0.5;
const TIGHT: &str = "These measures don't fit together: make the pocket larger or open it less";

fn place(first: &'static str) -> Vec<Ask> {
    vec![
        Ask::one(Pick::Place, first),
        Ask::maybe(Pick::Seam, "Seam that the pocket lies across, if there is one"),
        Ask::maybe(Pick::Seam, "The same seam on the other piece"),
    ]
}

pub fn puff_kind() -> Kind {
    let flap = |f: Field| f.with("puffFlap", 1);
    kind(
        ("puffPocket", "Bouncy Patch Pocket"),
        super::POCKETS,
        "A patch pocket that is opened like a fan towards its corners and taken in there with darts, so that it stands out; with a flap and a tab.",
        place("Middle of the upper edge of the pocket"),
        vec![
            Field::cm("puffTop", "Width at the Top", 14.0, 6.0, 40.0),
            Field::cm("puffHigh", "Height", 22.5, 8.0, 60.0),
            Field::cm("puffOut", "Wider Farther Down, on Each Side, by", 1.5, 0.0, 8.0),
            Field::cm("roundFrom", "Lower Corners Round from beside the Middle", 3.5, 0.5, 15.0),
            Field::cm("puffOpen", "Each Corner Opens by", 6.0, 0.5, 12.0),
            Field::cm("puffDart", "Length of the Darts at the Corners", 5.0, 1.0, 20.0),
            facing(3.0),
            Field::number("tilt", "Turned by", Unit::Degrees, 0.0, -90.0, 90.0),
            Field::tick("puffFlap", "Flap", true),
            flap(Field::cm("flapMore", "Flap Wider than the Pocket by", 0.5, 0.0, 5.0)),
            flap(Field::cm("flapHigh", "Height of the Flap", 17.0, 4.0, 40.0)),
            flap(Field::cm("flapOpen", "Each Corner of the Flap Opens by", 4.0, 0.5, 10.0)),
            flap(Field::cm("flapDart", "Length of the Darts in the Flap", 7.0, 1.0, 20.0)),
            flap(Field::cm("tabLong", "Length of the Tab with Its Point, 0 for None", 8.0, 0.0, 20.0)),
            flap(Field::cm("tabWide", "Width of the Tab", 3.0, 1.0, 8.0)),
        ],
    )
}

pub fn welt_kind() -> Kind {
    kind(
        ("weltU", "Welt Pocket with Raised Ends"),
        super::POCKETS,
        "A slit with two lips whose ends turn up and run out to points; it can lie across a seam.",
        place("Middle of the lower line of the pocket"),
        vec![
            Field::cm("weltWide", "Width from End to End", 11.1, 5.0, 30.0),
            Field::cm("weltRise", "The Ends Go Up by", 4.1, 1.0, 15.0),
            Field::cm("lips", "Both Lips Together", 0.4, 0.2, 2.0),
            Field::cm("bagDeep", "Depth of the Large Pocket Bag", 15.0, 6.0, 40.0),
            Field::number("tilt", "Turned by", Unit::Degrees, 0.0, -90.0, 90.0),
        ],
    )
}

/// From the drawing of a pocket to the place that was clicked, upright as the grain is, and turned.
fn place_of(w: &Work<'_>) -> Res<Affine> {
    let (t, given) = w.taken(0).ok_or_else(no_room)?;
    let up = given.up.filter(|u| u.is_finite() && u.hypot() > 1e-9).unwrap_or(-DOWN);
    Ok(Affine::translate(t.at.to_vec2()) * Affine::rotate(up.atan2() + std::f64::consts::FRAC_PI_2 + w.get("tilt").to_radians()))
}

fn mirrored(line: &Line) -> Line {
    backwards(&line.turned(Affine::FLIP_X))
}

/// The right half of a rounded shape from its upper corner over its widest place to the middle of its lower edge.
fn half(top: f64, wide: f64, high: f64, from: f64) -> [Line; 3] {
    let (k, w, b) = (Point::new(top, 0.0), Point::new(wide, WIDEST * high), Point::new(from, high));
    [bow_side(k, w), bow(w, DOWN, b, Vec2::new(-1.0, 0.0)), straight(b, Point::new(0.0, high))]
}

/// The side from the upper corner down: straight at first, upright at the widest place.
fn bow_side(k: Point, w: Point) -> Line {
    if (w.x - k.x).abs() < SAME { straight(k, w) } else { crate::lay_on::run::curve(k, w - k + Vec2::new(0.6 * (w.x - k.x), 0.0), w, DOWN) }
}

/// Where the line from `p` on through the piece meets `line`.
fn met(line: &Line, a: Point, b: Point) -> Option<[Line; 2]> {
    let q = crossings(line, &straight(a, b)).into_iter().next()?;
    crate::lay_on::run::cut(line, crate::lay_on::run::far_along(line, q))
}

/// The turn about `p` that takes `q` as far as `wide`, against the clock when `left` is set.
fn opened(p: Point, q: Point, wide: f64, left: bool) -> Res<Affine> {
    let r = p.distance(q);
    if wide > 0.9 * r {
        return Err(TIGHT.into());
    }
    let angle = 2.0 * (0.5 * wide / r).asin();
    Ok(Affine::rotate_about(if left { -angle } else { angle }, p))
}

/// The tip of a dart whose mouth lies between two points, towards `to`.
fn tip(a: Point, b: Point, to: Point, deep: f64) -> Res<Point> {
    let m = a.midpoint(b);
    if deep > 0.85 * m.distance(to) { Err("The darts are too long for this pocket".into()) } else { Ok(m + (to - m).normalize() * deep) }
}

struct Pocket {
    outline: Line,
    upper: Line,
    /// From the right end of the upper edge down, and from its left end.
    sides: [Line; 2],
    /// As it is sewn on.
    sewn: Line,
}

fn pocket(w: &Work<'_>) -> Res<Pocket> {
    let (top, high) = (0.5 * w.get("puffTop"), w.get("puffHigh"));
    let wide = top + w.get("puffOut");
    let from = w.get("roundFrom");
    if from > wide - 1.0 {
        return Err("The corners must begin to be round within the width of the pocket".into());
    }
    let [side, round, low] = half(top, wide, high, from);
    let sewn = chain(&[&side, &round, &low]);
    let [upper, lower] = crate::lay_on::run::cut(&round, 0.5 * long(&round)).ok_or(TIGHT)?;
    let (a, c) = (Point::ZERO, end(&upper));
    let by = opened(a, c, w.get("puffOpen"), true)?;
    let t = tip(c, by * c, a, w.get("puffDart"))?;
    let turned = chain(&[&side, &upper]).turned(by);
    let right = chain(&[&turned, &straight(by * c, t), &straight(t, c), &chain(&[&lower, &low])]);
    // The upper edge sinks to a flat arc as long as it was.
    let (p, q) = (start(&right), start(&right).to_vec2());
    let left = Point::new(-q.x, q.y);
    let arc = |angle: f64| bow(left, Vec2::new(angle.cos(), angle.sin()), p, Vec2::new(angle.cos(), -angle.sin()));
    let angle = solved(0.0, 1.4, |x| long(&arc(x)) - 2.0 * top).ok_or(TIGHT)?;
    let edge = arc(angle);
    let outline = close(&[&edge, &right, &mirrored(&right)]);
    let flat = straight(Point::new(-top, 0.0), Point::new(top, 0.0));
    let left_side = turned.turned(Affine::FLIP_X);
    Ok(Pocket { outline, upper: edge, sides: [turned, left_side], sewn: close(&[&flat, &sewn, &mirrored(&sewn)]) })
}

struct Flap {
    outline: Line,
    sewn: Line,
    /// The middle of its lower edge once the darts are open.
    low: Point,
}

fn flap(w: &Work<'_>) -> Res<Flap> {
    let (top, high) = (0.5 * (w.get("puffTop") + w.get("flapMore")), w.get("flapHigh"));
    let wide = top + w.get("puffOut");
    let [side, round, _] = half(top, wide, high, 0.0);
    let whole = chain(&[&side, &round]);
    // Cut from the lower edge, a little beside its middle, up to the corner.
    let beside = 1.0_f64.min(0.2 * top);
    let [outer, _] = met(&whole, Point::new(beside, 0.6 * high), Point::new(beside, 1.2 * high)).ok_or(TIGHT)?;
    let (k, p) = (start(&side), end(&outer));
    let by = opened(p, k, w.get("flapOpen"), false)?;
    let t = tip(k, by * k, p, w.get("flapDart"))?;
    let turned = outer.turned(by);
    // The lower edge runs smoothly over the middle.
    let [kept, _] = crate::lay_on::run::cut(&turned, 0.8 * long(&turned)).ok_or(TIGHT)?;
    let q = end(&kept);
    let v = crate::lay_on::run::arrives(&kept);
    let into = Vec2::new(-1.0, 0.0);
    // As low as the arc through both ends goes.
    let angle = v.cross(into).atan2(v.dot(into)).abs().max(1e-3);
    let low = Point::new(0.0, q.y + q.x * (0.5 * angle).tan());
    let right = chain(&[&straight(k, t), &straight(t, by * k), &kept, &bow(q, v, low, into)]);
    let edge = straight(Point::new(-k.x, k.y), k);
    Ok(Flap { outline: close(&[&edge, &right, &mirrored(&right)]), sewn: close(&[&edge, &whole, &mirrored(&whole)]), low })
}

pub fn puff(w: &Work<'_>) -> Res<Outcome> {
    let on = place_of(w)?;
    let made = pocket(w)?;
    let mut out = Outcome::default();
    out.say("Upper edge of the pocket", long(&made.upper), Unit::Cm);
    let mut marks = vec![drawn(made.sewn.clone(), "Ansatzlinie", Look::Plain)];
    let mut bag = Part::new("Aufgesetzte Tasche", made.outline.clone());
    let mut parts = vec![];
    let wide = w.get("facing");
    if wide > SAME {
        let (outline, inner) = strip(&backwards(&made.upper), wide, &made.sides[0], Some(&made.sides[1]))?;
        bag.lines.push(drawn(inner, STITCH, Look::Help));
        parts.push(cut(Part::new(FACING, outline), 2, DOWN));
    }
    if w.on("puffFlap") {
        let flap = flap(w)?;
        let up = Affine::translate((0.0, -ABOVE));
        marks.push(drawn(flap.sewn.turned(up), "Klappe", Look::Help));
        out.say("Upper edge of the flap with its darts sewn", w.get("puffTop") + w.get("flapMore"), Unit::Cm);
        let mut lid = Part::new("Klappe", flap.outline);
        let (tab, half) = (w.get("tabLong"), 0.5 * w.get("tabWide"));
        if tab > SAME {
            let point = (0.25 * tab).min(tab - 0.2);
            let shape = Line::polygon([(-half, 0.0), (half, 0.0), (half, tab - point), (0.0, tab), (-half, tab - point)]);
            let above = ON_FLAP * tab;
            // The part of it that lies on the flap is sewn on.
            let edge = Line::polyline([(-half, flap.low.y), (-half, flap.low.y - above), (half, flap.low.y - above), (half, flap.low.y)]);
            lid.lines.extend(crate::book::darts::shared::on_cloth(&edge, &lid.outline).into_iter().map(|l| drawn(l, "Riegel", Look::Plain)));
            let hole = Point::new(0.0, tab - point - 0.3);
            let mut strap = Part::new("Riegel", shape);
            strap.lines.push(crate::book::details::draw::hole(hole, DOWN, 1.8));
            parts.push(cut(strap, 4, DOWN));
            let at = Point::new(0.0, w.get("flapHigh") - ABOVE - above + hole.y);
            if at.y < w.get("puffHigh") - 0.5 {
                bag.lines.extend(button(at, DOWN));
            } else {
                out.notes.push("The tab reaches below the pocket: make it or the flap shorter");
            }
        }
        parts.push(cut(lid, 4, DOWN));
    }
    parts.insert(0, cut(bag, 2, DOWN));
    out.parts = parts.into_iter().map(|p| p.turned(on)).collect();
    across(w, turned(marks, on), &mut out)?;
    out.notes.push("Sew the darts first: then pocket and flap have the marked shape again and stand out from the piece");
    Ok(out)
}

fn turned(lines: Vec<Drawn>, by: Affine) -> Vec<Drawn> {
    super::cloth::turned(lines, by)
}

/// The edge of a lip, `off` beside the slit: up to a point at both ends.
fn lip(wide: f64, rise: f64, off: f64) -> Line {
    let x = 0.5 * wide;
    // The points are drawn out over the upper half of the ends.
    let from = -0.45 * rise;
    let arm = bow_to_point(Point::new(x + off, from), Point::new(x, -rise));
    let right =
        chain(&[&straight(Point::new(0.0, off), Point::new(x + off, off)), &straight(Point::new(x + off, off), Point::new(x + off, from)), &arm]);
    chain(&[&mirrored(&right), &right])
}

fn bow_to_point(a: Point, b: Point) -> Line {
    crate::lay_on::run::curve(a, Vec2::new(0.0, -1.0), b, Vec2::new(2.0 * (b.x - a.x), b.y - a.y))
}

pub fn welt(w: &Work<'_>) -> Res<Outcome> {
    let on = place_of(w)?;
    let (wide, rise, lips, deep) = (w.get("weltWide"), w.get("weltRise"), w.get("lips"), w.get("bagDeep"));
    // How far the parts go on around the slit: beside it, above its points and below its line.
    let (beside, above, below) = (1.0, 0.9, 2.1);
    let slit = Line::polyline([(-0.5 * wide, -rise), (-0.5 * wide, 0.0), (0.5 * wide, 0.0), (0.5 * wide, -rise)]);
    let lines = || {
        vec![
            drawn(lip(wide, rise, 0.5 * lips), "Paspel", Look::Plain),
            drawn(slit.clone(), "Einschnitt", Look::Help),
            drawn(lip(wide, rise, -0.5 * lips), "Paspel", Look::Plain),
        ]
    };
    let small = deep - rise - above - below;
    if small < 3.0 {
        return Err("The pocket bag must be deeper than the ends go up".into());
    }
    let all = wide + 2.0 * beside;
    let at = Affine::translate((-0.5 * all, -rise - above));
    let mut welt = Part::new("Paspelbesatz", rect(all, rise + above + below).turned(at));
    welt.lines = lines();
    let bag = |name: &str, high: f64, shift: Affine| -> Res<Part> {
        let corners = [Point::new(all, high), Point::new(0.0, high)];
        let (outline, _) = rounded((rect(all, high), vec![None; 4]), &corners, 1.5)?;
        Ok(cut(Part::new(name, outline.turned(shift)), 2, DOWN))
    };
    let mut out = Outcome {
        parts: vec![
            cut(welt, 2, DOWN),
            bag("Taschenbeutel klein", small, Affine::translate((-0.5 * all, below)))?,
            bag("Taschenbeutel groß", deep, at)?,
        ],
        ..Outcome::default()
    };
    out.parts = out.parts.into_iter().map(|p| p.turned(on)).collect();
    out.say("Length of the slit", long(&slit), Unit::Cm);
    out.say("Width of the pocket bag", all, Unit::Cm);
    across(w, turned(lines(), on), &mut out)?;
    out.notes.push("Cut the slit open only up to its points, and clip it into the corners");
    if w.taken(1).is_some() {
        out.notes.push("Sew the seam across the pocket first, but leave the slit open in it");
    }
    Ok(out)
}
