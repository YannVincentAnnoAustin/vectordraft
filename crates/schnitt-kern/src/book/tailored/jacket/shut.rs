//! The dart of a waistcoat that is closed without a new one, and the pleated band below its edge.

use kurbo::{Affine, Point, Vec2};

use super::body::{at as torso_at, mouth};
use crate::book::darts::shared::Res;
use crate::book::details::draw::{drawn, rect};
use crate::book::shape::star::blended;
use crate::book::shape::torso::{Role, level};
use crate::book::{Ask, Field, Kind, Look, NO_ROOM, Outcome, Part, Pick, Unit, Work};
use crate::bridge::stretched;
use crate::closed::open_darts;
use crate::lay_on::run::{chain, close, cut, end, far_along, long, part, pulled, pulled_at_start, solve, start, straight};
use crate::over::over;
use crate::shape::{Line, SAME, backwards};

pub fn two_points() -> Kind {
    Kind {
        key: "dartByTwoPoints",
        label: "Close the Dart Between Two Fixed Points",
        chapter: "Waistcoats",
        about: "Turns what lies on both sides of a dart about one point on the front edge and one at the side until the dart is closed.",
        asks: vec![
            Ask::one(Pick::Place, "Dart that is open at the lower edge"),
            Ask::maybe(Pick::Edge, "Fixed point on the front edge"),
            Ask::maybe(Pick::Edge, "Fixed point at the side"),
        ],
        fields: vec![Field::tick("smooth", "Even Out the Edges", true)],
    }
}

pub fn pleated_band() -> Kind {
    Kind {
        key: "pleatedBand",
        label: "Band with Pleats Along It",
        chapter: "Waistcoats",
        about: "Makes a high band for the lower edge of a waistcoat or a jacket, with pleats that run around the body.",
        asks: vec![Ask::some(Pick::Seam, "Lower edges, from the centre of the front to the centre of the back", 1)],
        fields: vec![
            Field::cm("bandHigh", "Height When Finished", 9.0, 3.0, 30.0),
            Field::count("bandFolds", "How Many Pleats", 2.0, 1.0, 6.0),
            Field::cm("foldDeep", "Depth of a Pleat", 3.0, 0.5, 8.0),
        ],
    }
}

pub fn run_band(w: &Work<'_>) -> Res<Outcome> {
    let (high, count, deep) = (w.get("bandHigh"), w.count("bandFolds").max(1), w.get("foldDeep"));
    let mut met: Vec<(usize, usize)> = vec![];
    let mut lengths = vec![];
    for t in w.all(0) {
        let given = w.input.pieces.get(t.piece).filter(|g| g.piece.outline.closed).ok_or("Click a seam of a closed piece")?;
        let outline = &given.piece.outline;
        let own = over(outline, t.seam);
        let seams = own.as_ref().map_or_else(|| vec![t.seam], |o| o.seams.clone());
        if seams.iter().any(|s| met.contains(&(t.piece, *s))) {
            continue;
        }
        let one = crate::measure::seams(outline).get(t.seam).map(|s| s.length).ok_or(NO_ROOM)?;
        lengths.push((t.piece, own.map_or(one, |o| long(&o.line))));
        met.extend(seams.into_iter().map(|s| (t.piece, s)));
    }
    let whole: f64 = lengths.iter().map(|l| l.1).sum();
    if whole < 10.0 {
        return Err("These edges are too short for a band: click the lower edges of the front and of the back".into());
    }
    let each = high / (count + 1) as f64;
    if deep > each + 1e-9 {
        return Err("The pleats would lie over each other: make them flatter, take fewer or make the band higher".into());
    }
    let cut_high = high + 2.0 * deep * count as f64;
    let mut p = Part::new("Faltenbund", rect(whole, cut_high));
    p.fold = true;
    p.grain = Some((Point::new(0.5 * whole, 0.5 * cut_high), Vec2::new(1.0, 0.0)));
    let line = |y: f64, name, look| drawn(straight(Point::new(0.0, y), Point::new(whole, y)), name, look);
    for k in 0..count {
        let y = each * (k + 1) as f64 + 2.0 * deep * k as f64;
        p.lines.extend([
            line(y, "Faltenbruch", Look::Fold),
            line(y + deep, "Faltenbruch innen", Look::Help),
            line(y + 2.0 * deep, "Faltenlinie", Look::Plain),
        ]);
        let x = 0.25 * whole;
        p.lines.push(drawn(straight(Point::new(x, y + 2.0 * deep), Point::new(x, y)), "Faltenrichtung", Look::Arrow));
    }
    p.lines.push(drawn(straight(Point::new(whole, 0.0), Point::new(whole, cut_high)), "Stoffbruch", Look::Fold));
    let mut at = 0.0;
    for (own, next) in lengths.iter().zip(lengths.iter().skip(1)) {
        at += own.1;
        if own.0 == next.0 {
            continue;
        }
        p.notches.extend([Point::new(at, 0.0), Point::new(at, cut_high)]);
    }
    // Below the pieces.
    let low = |f: fn(f64, f64) -> f64, from: f64, y: bool| {
        w.input.pieces.iter().flat_map(|g| &g.piece.outline.nodes).map(|n| if y { n.p.y } else { n.p.x }).fold(from, f)
    };
    let p = p.turned(Affine::translate((low(f64::min, f64::MAX, false), low(f64::max, f64::MIN, true) + 5.0)));
    let mut out = Outcome { parts: vec![p], ..Outcome::default() };
    out.say("Lower edges with their darts closed, half", whole, Unit::Cm);
    out.say("Band when finished, half", whole, Unit::Cm);
    out.say("Height to cut", cut_high, Unit::Cm);
    out.notes.push("The centre of the back is on the fold; the notches are for the side seams");
    out.notes.push("Lay the pleats first, press them and only then sew the band on");
    Ok(out)
}

pub fn run_two(w: &Work<'_>) -> Res<Outcome> {
    let (taken, given) = w.taken(0).ok_or(NO_ROOM)?;
    let t = torso_at(w, taken, given, None)?;
    let p = t.to * taken.at;
    let near = |d: &crate::closed::OpenDart| {
        let ends = mouth(&t.run(Role::Hem), d.tip).unwrap_or(d.ends);
        let area = Line::polygon([ends[0], d.tip, ends[1]]);
        if crate::shape::inside(&area.to_path(), p) { 0.0 } else { area.nearest(p).map_or(f64::MAX, |n| n.distance) }
    };
    let d = t.darts(Role::Hem).into_iter().min_by(|a, b| near(a).total_cmp(&near(b))).filter(|d| near(d) < 2.0);
    let d = d.ok_or("Click a dart that is open at the lower edge of half a front or back")?;
    let (hem, centre, side) = (t.run(Role::Hem), t.run(Role::Centre), t.run(Role::Side));
    let fixed = |i: usize, on: &Line, own: Option<Point>, wrong: &str| -> Res<f64> {
        let place = match w.taken(i) {
            Some((c, _)) if c.piece != t.base.index => None,
            Some((c, _)) => on.nearest(t.to * c.at).filter(|n| n.distance < 1.0).map(|n| n.p),
            None => own,
        };
        Ok(far_along(on, place.ok_or(wrong)?))
    };
    let wrong_centre = "Click the fixed point on the front edge of the same piece, above the end of the dart";
    let at_centre = fixed(1, &centre, level(&centre, d.tip.y), wrong_centre)?;
    let at_side = fixed(2, &side, Some(start(&side)), "Click the fixed point on the side seam of the same piece")?;
    if at_centre < 3.0 || at_side > long(&side) - 3.0 {
        return Err("The fixed points lie too close to the lower edge".into());
    }
    let [low, high] = cut(&centre, at_centre).ok_or(NO_ROOM)?;
    let [upper, lower] = cut(&side, at_side).ok_or(NO_ROOM)?;
    let (a, b) = (end(&low), start(&lower));
    let mouth = mouth(&hem, d.tip).ok_or(NO_ROOM)?;
    let (u, v) = (mouth[0] - d.tip, mouth[1] - d.tip);
    let whole = u.cross(v).atan2(u.dot(v));
    // The part at the side turns by `x` + all of the dart, the part at the centre by `x`, until the legs lie on each other.
    let ways = |x: f64| [Affine::rotate_about(x + whole, b), Affine::rotate_about(x, a)];
    let off = |x: f64| {
        let [m, n] = ways(x);
        let way = (n * mouth[1] - n * d.tip).normalize();
        Some(way.cross(m * d.tip - n * d.tip))
    };
    let half = whole.abs();
    let x =
        solve(off, -0.5 * whole, 0.1 * half, [-1.5 * half, 1.5 * half]).ok_or("The dart cannot be closed about these two points: choose others")?;
    let [m, n] = ways(x);
    let cm = |p: Point| far_along(&hem, p);
    let outer = cut(&hem, cm(mouth[0])).ok_or(NO_ROOM)?[0].clone();
    let inner = cut(&hem, cm(mouth[1])).ok_or(NO_ROOM)?[1].clone();
    let even = w.on("smooth");
    let kept = |l: Line, want: f64| if (long(&l) - want).abs() > SAME { stretched(&l, want) } else { l };
    // Both outer edges keep their lengths, by their lower ends.
    let new_low = low.turned(n);
    let new_centre = if even && long(&high) > 1.0 { blended(&new_low, &high) } else { chain(&[&new_low, &high]) };
    let new_centre = backwards(&kept(backwards(&new_centre), long(&centre)));
    let new_lower = lower.turned(m);
    let new_side = if long(&upper) < SAME {
        new_lower
    } else if even {
        blended(&upper, &new_lower)
    } else {
        chain(&[&upper, &new_lower])
    };
    let new_side = kept(new_side, long(&side));
    let (o, i) = (outer.turned(m), inner.turned(n));
    // Halfway between the two ends of the legs.
    let join = end(&o).midpoint(start(&i));
    let o = pulled(&pulled_at_start(&o, end(&new_side) - start(&o)), join - end(&o));
    let i = pulled(&pulled_at_start(&i, join - start(&i)), start(&new_centre) - end(&i));
    let new_hem = if even { blended(&o, &i) } else { chain(&[&o, &i]) };
    let new = t.with(&[(Role::Side, new_side.clone()), (Role::Hem, new_hem.clone()), (Role::Centre, new_centre.clone())]);
    let (leg_out, leg_in) = (part(&hem, cm(mouth[0]), cm(d.tip)).ok_or(NO_ROOM)?, part(&hem, cm(d.tip), cm(mouth[1])).ok_or(NO_ROOM)?);
    let at_side = close(&[&lower, &outer, &leg_out, &straight(d.tip, b)]);
    let at_centre = close(&[&leg_in, &inner, &low, &straight(a, d.tip)]);
    let rest = close(&[&t.run(Role::Neck), &t.run(Role::Shoulder), &t.run(Role::Armhole), &upper, &straight(b, d.tip), &straight(d.tip, a), &high]);
    let change = t.moved(&new, &[(rest, Affine::IDENTITY), (at_side, m), (at_centre, n)]);
    if change.outline.as_ref().is_some_and(|o| open_darts(o).len() >= open_darts(&t.line).len()) {
        return Err(NO_ROOM.into());
    }
    let mut out = Outcome { changes: vec![change], ..Outcome::default() };
    out.say("Front edge before", long(&centre), Unit::Cm);
    out.say("Front edge after", long(&new_centre), Unit::Cm);
    out.say("Side seam before", long(&side), Unit::Cm);
    out.say("Side seam after", long(&new_side), Unit::Cm);
    out.say("Lower edge before, without the dart", long(&outer) + long(&inner), Unit::Cm);
    out.say("Lower edge after", long(&new_hem), Unit::Cm);
    out.say("Cloth lost at the end of the dart", d.tip.distance((m * d.tip).midpoint(n * d.tip)), Unit::Cm);
    if (long(&leg_out) - mouth[0].distance(d.tip)).abs() > 1e-3 {
        out.notes.push("The dart is wider at the waist than its straight sides: cut the piece at the waist first to close all of it");
    }
    out.notes.push("The dart is gone, and with it a little of the shape over the chest: this is for a small dart only");
    Ok(out)
}
