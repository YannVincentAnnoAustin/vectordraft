//! Culottes from a skirt: flared, from a skirt cut in a circle, and with pleats. The crotch itself is that of
//! [`crate::made`]; here the skirt is changed as well. And the band with points turned down.

use std::f64::consts::FRAC_PI_2;

use kurbo::{Affine, Point, Vec2};

use super::draw::{Made, Piece, above_hem, both, drawn, pleat_lines, say, told};
use super::edges::{Edges, at_x};
use super::{BACK, FRONT, HIP};
use crate::book::{Field, Kind, Look, NO_ROOM, Outcome, Part, Unit, Work};
use crate::made::culottes::crotch;
use crate::made::curve::{along, arc, bent, chain, closed, part, straight};
use crate::measure::length;
use crate::pleats::{Hand, Kind as Lay, Pleat, Taper};
use crate::shape::{Line, backwards};
use crate::skirts::{self, Half, Opening, Read, Role, first, last};
use crate::split::crossings;

const NAMES: [&str; 2] = ["Hosenrock vorne", "Hosenrock hinten"];
const CENTRES: [&str; 2] = ["Vordere Mitte", "Hintere Mitte"];

/// The measures of the crotch, for skirts that need more or less of it.
fn legs(ease: f64, front: f64, back: f64) -> Vec<Field> {
    vec![
        Field::cm("hip", "Hip", 100.0, 50.0, 220.0),
        Field::cm("rise", "Body Rise, from the Waist to the Seat", 26.5, 15.0, 50.0),
        Field::cm("ease", "Ease on the Rise", ease, 0.0, 6.0),
        Field::cm("front", "Crotch in Front: an Eighth of the Hip and", front, -5.0, 6.0),
        Field::cm("back", "Crotch at the Back: an Eighth of the Hip and", back, -3.0, 8.0),
    ]
}

pub(super) fn kinds() -> Vec<Kind> {
    let kind = |key, label, about, fields| Kind { key, label, chapter: "Culottes", about, asks: vec![FRONT, BACK], fields };
    let flared = vec![
        Field::choice("how", "How Wide", &[("close", "Close the Front Darts Fully"), ("measure", "By a Measure")]),
        Field::cm("open", "Each Cut Opens at the Hem by", 3.5, 0.5, 30.0).with("how", 1),
        Field::cm("above", "Cuts End Above the Hip", 4.5, 0.0, 10.0).with("how", 0),
        HIP,
    ];
    let bell = vec![
        Field::cm("open", "Leg and Skirt Open at the Hem by", 3.5, 0.0, 12.0),
        Field::choice("grain", "Grain Line", &[("centre", "Along the Centre"), ("middle", "Through the Middle of the Piece")]),
    ];
    let pleats = vec![
        Field::cm("middle", "Pleat at the Centre, Cloth in Each Half", 16.0, 6.0, 24.0),
        Field::choice("count", "More Pleats in Each Piece", &[("two", "Two Pleats"), ("one", "One Pleat"), ("none", "None")]),
        Field::cm("first", "First Pleat from the Centre", 11.0, 5.0, 25.0),
        Field::cm("apart", "Second Pleat from the First", 5.0, 2.0, 12.0).with("count", 0),
        Field::cm("depth", "Depth of Each Pleat", 9.0, 3.0, 20.0),
        Field::choice("toward", "Pleats Are Laid", &[("centre", "Toward the Centre"), ("side", "Toward the Side")]),
        Field::cm("flare", "Each Pleat Edge Wider at the Hem by", 0.75, 0.0, 2.0),
        Field::cm("side", "Hem Wider at Each Side Seam by", 2.5, 0.0, 10.0),
        HIP,
    ];
    vec![
        kind(
            "culottesFlared",
            "Flared Culottes",
            "The skirt is cut open from the hem while its darts close, and gets the crotch of culottes.",
            [flared, legs(0.0, -2.0, 2.5)].concat(),
        ),
        kind(
            "culottesBell",
            "Culottes from a Flared Skirt",
            "A skirt cut in a part of a circle gets the crotch of culottes, opened a little at the centre.",
            [bell, legs(1.5, -1.25, 3.25)].concat(),
        ),
        kind(
            "culottesPleats",
            "Culottes with Pleats",
            "An inverted pleat hides the crotch in front and behind, and more pleats beside it take in the darts.",
            [pleats, legs(1.0, -2.0, 2.5)].concat(),
        ),
        kind(
            "culottesBand",
            "Band with Turned-Down Points",
            "A straight waistband whose two points in front are cut on above it and turned down.",
            vec![
                Field::cm("high", "Finished Width", 4.0, 2.0, 10.0),
                Field::cm("point", "Length of the Points", 8.0, 1.0, 14.0),
                Field::cm("from", "Points from the Centre Front", 5.5, 1.0, 15.0),
                Field::cm("run", "Points Run Out from the Centre Front at", 14.0, 4.0, 40.0),
                Field::cm("lap", "Underlap at the Centre Back", 0.0, 0.0, 8.0),
            ],
        ),
    ]
}

pub(super) fn run(w: &Work<'_>) -> Made {
    match w.kind.key {
        "culottesFlared" => flared(w),
        "culottesBell" => bell(w),
        "culottesPleats" => pleated(w),
        _ => band(w),
    }
}

fn pair(w: &Work<'_>) -> Result<[(usize, Read); 2], String> {
    let [a, b] = both(w)?;
    Ok([a.ok_or(NO_ROOM)?, b.ok_or(NO_ROOM)?])
}

/// What the inner leg needs: how deep the crotch is, how wide in front and behind, and how long the legs are.
struct Legs {
    deep: f64,
    wide: [f64; 2],
    long: f64,
}

impl Legs {
    fn of(w: &Work<'_>, front: &Half) -> Result<Self, String> {
        let deep = w.get("rise") + w.get("ease");
        let eighth = w.get("hip") / 8.0;
        let long = length(&front.centre) - deep;
        if long < 1.0 {
            return Err("The skirt ends above the crotch".into());
        }
        Ok(Self { deep, wide: [eighth + w.get("front"), eighth + w.get("back")], long })
    }

    /// The hem from the centre to the inner leg, that leg up to the crotch, the crotch itself, and the rest of
    /// the centre. The leg swings away from the skirt by `open` at the hem.
    fn on(&self, half: &Half, i: usize, open: f64) -> Result<[Line; 4], String> {
        let wide = self.wide.get(i).copied().unwrap_or(0.0);
        let (top, low) = (half.top(), first(&half.centre));
        let corner = top + Vec2::new(0.0, self.deep);
        if wide < 1.0 || self.deep - wide < 1.0 || low.y < corner.y + 0.5 {
            return Err(NO_ROOM.into());
        }
        let mut curve = crotch(corner, wide, 0.5 * i as f64);
        let (inner, upper) = (first(&curve), last(&curve));
        let far = low.distance(upper);
        let angle = 2.0 * (0.5 * open / far).min(0.9).asin();
        let by = Affine::rotate_about(angle, upper);
        // The crotch still goes over into the centre without a corner.
        curve.nodes.iter_mut().take(1).for_each(|n| *n = n.turned(by));
        let foot = inner + Vec2::new(0.0, self.long);
        let hem = Line::polyline([by * low, by * foot]);
        let hem = if open > 1e-6 { chain(&[arc(upper, far, FRAC_PI_2, FRAC_PI_2 + angle), hem]) } else { hem };
        Ok([hem, straight(by * foot, by * inner), curve, straight(upper, top)])
    }
}

/// `half` with its leg on, and what is said of it.
fn with_leg(half: &Half, legs: &Legs, i: usize, open: f64, out: &mut Outcome) -> Result<Half, String> {
    let [hem, inner, curve, rest] = legs.on(half, i, open)?;
    tell(out, i, &inner, &curve, &rest);
    Ok(Half { hem: chain(&[half.hem.clone(), hem]), centre: chain(&[inner, curve, rest]), ..half.clone() })
}

fn tell(out: &mut Outcome, i: usize, inner: &Line, curve: &Line, rest: &Line) {
    let [a, b] = if i == 0 { ["Inner leg, front", "Crotch seam, front"] } else { ["Inner leg, back", "Crotch seam, back"] };
    out.say(a, length(inner), Unit::Cm);
    out.say(b, length(curve) + length(rest), Unit::Cm);
}

/// The lines on a leg: the centre of the skirt it was made from.
fn centre(half: &Half, i: usize) -> crate::book::Drawn {
    let name = CENTRES.get(i).copied().unwrap_or("Mitte");
    drawn(straight(half.top(), first(&half.centre)), name, Look::Plain)
}

fn flared(w: &Work<'_>) -> Made {
    let all = pair(w)?;
    let up = |h: &Half| above_hem(h, w);
    let mut opening = if w.count("how") == 0 { Opening::Closed(w.get("above")) } else { Opening::Cm(w.get("open")) };
    let legs = Legs::of(w, &all[0].1.half)?;
    let mut out = Outcome::default();
    let mut halves = vec![];
    let mut open = 0.0;
    for (i, (read, name)) in all.iter().zip(NAMES).enumerate() {
        let made = skirts::flared(&read.1.half, 1, up(&read.1.half), &opening, true).map_err(told)?;
        // The back opens as far as the front does.
        open = made.open;
        opening = Opening::Cm(open);
        let half = with_leg(&made.half, &legs, i, 0.0, &mut out)?;
        let mut piece = Piece { new: &[Role::Centre], count: 2, kept: false, ..Piece::new(name, read) };
        let on = read.1.carried(&half.outline(), &made.moves);
        piece.lines.extend(on.into_iter().map(|(l, _, _)| drawn(l, "Hilfslinie", Look::Plain)));
        piece.lines.push(centre(&made.half, i));
        piece.notches.push(made.half.top() + Vec2::new(0.0, legs.deep - legs.wide[i.min(1)]));
        out.parts.push(piece.part(&half));
        halves.push(half);
    }
    say(&mut out, halves.first(), halves.last(), up);
    out.say("Each cut opens at the hem by", open, Unit::Cm);
    Ok(out)
}

fn bell(w: &Work<'_>) -> Made {
    let all = pair(w)?;
    let legs = Legs::of(w, &all[0].1.half)?;
    let mut out = Outcome::default();
    let mut halves = vec![];
    for (i, (read, name)) in all.iter().zip(NAMES).enumerate() {
        let old = &read.1.half;
        let half = with_leg(old, &legs, i, w.get("open"), &mut out)?;
        let mut piece = Piece { new: &[Role::Centre], count: 2, ..Piece::new(name, read) };
        if w.on("grain") {
            // From the middle of the waist to the middle of the skirt's hem.
            let at = |l: &Line| along(l, 0.5 * length(l));
            piece.grain = (at(&old.hem) - at(&old.level())).normalize();
        }
        piece.lines.push(centre(old, i));
        piece.notches.push(old.top() + Vec2::new(0.0, legs.deep - legs.wide[i.min(1)]));
        out.parts.push(piece.part(&half));
        halves.push(half);
    }
    say(&mut out, halves.first(), halves.last(), |h| 0.6 * length(&h.side));
    out.says.retain(|s| !s.label.starts_with("Hip"));
    Ok(out)
}

/// The mirror image in the upright at `x`.
fn mirror(x: f64) -> Affine {
    Affine::new([-1.0, 0.0, 0.0, 1.0, 2.0 * x, 0.0])
}

fn pleated(w: &Work<'_>) -> Made {
    let all = pair(w)?;
    let legs = Legs::of(w, &all[0].1.half)?;
    let mut out = Outcome::default();
    let (mut waist, mut before) = (0.0, 0.0);
    let mut sides = vec![];
    for (i, (read, name)) in all.iter().zip(NAMES).enumerate() {
        let (part, laid, side) = pleated_one(w, read, name, i, &legs, &mut out)?;
        out.parts.push(part);
        waist += 2.0 * laid;
        before += 2.0 * read.1.half.sewn();
        sides.push(side);
    }
    out.say("Waist before", before, Unit::Cm);
    out.say("Waist with the pleats laid", waist, Unit::Cm);
    for (label, s) in ["Side seam, front", "Side seam, back"].into_iter().zip(&sides) {
        out.say(label, *s, Unit::Cm);
    }
    out.say("Cloth in the pleat at the centre, both halves", 2.0 * w.get("middle"), Unit::Cm);
    if matches!(sides.as_slice(), [a, b] if (a - b).abs() > 0.05) {
        out.notes.push("The side seams of front and back are not as long as each other");
    }
    if w.count("count") < 2 && w.on("toward") && 0.5 * (w.get("middle") + w.get("depth")) > w.get("first") {
        out.notes.push("The cloth of the pleats lies on top of each other; check that it is not too thick");
    }
    Ok(out)
}

/// One piece with its pleats, how long its waist is with them laid, and its side seam.
fn pleated_one(w: &Work<'_>, read: &(usize, Read), name: &str, i: usize, legs: &Legs, out: &mut Outcome) -> Result<(Part, f64, f64), String> {
    let old = &read.1.half;
    let up = above_hem(old, w);
    let half = old.filled().with_side_out(up, w.get("side")).map_err(told)?;
    let level = half.level();
    let count = [2, 1, 0].get(w.count("count")).copied().unwrap_or(2);
    let middle = w.get("middle");
    let (top, low) = (half.top(), first(&half.centre));
    let lines = (0..count).map(|k| upright(&half, w.get("first") + k as f64 * w.get("apart"))).collect::<Result<Vec<_>, _>>()?;
    // What the darts took in goes into the pleats, or without any at the side.
    let half = if count == 0 { skirts::smoothed_away(old).and_then(|h| h.with_side_out(up, w.get("side"))).map_err(told)? } else { half };
    let mut edges = Edges::of(&read.1, &half);
    for l in [&half.level(), &half.side, &half.hem, &half.centre] {
        edges.old(l, Affine::IDENTITY);
    }
    let plain = edges.closed()?;
    let mut made = None;
    if count > 0 {
        let deep = if i == 0 { 9.0 } else { 13.5 };
        // Each pleat takes the same: as much as leaves the waist as long as it was.
        let mut taken = old.taken() / count as f64;
        for _ in 0..12 {
            let pleats: Vec<Pleat> = lines.iter().map(|l| pleat(w, *l, taken, deep)).collect();
            let mut edges = Edges::of(&read.1, &half);
            for l in [&level, &half.side, &half.hem, &half.centre] {
                edges.old(l, Affine::IDENTITY);
            }
            let laid = edges.closed()?.laid(&pleats, vec![], top + Vec2::new(0.5, 5.0))?;
            let off = laid.seen(|e| e == 0) - old.sewn();
            made = Some(laid);
            if off.abs() < 1e-5 {
                break;
            }
            taken = (taken + off / count as f64).max(0.0);
        }
    }
    let made = made.unwrap_or(plain);
    // From the waist's end at the centre all the way round to the hem's: the skirt without its centre.
    let n = made.outline.nodes.len();
    let near = |p: Point| (0..n).min_by(|a, b| at(&made.outline, *a).distance(p).total_cmp(&at(&made.outline, *b).distance(p))).unwrap_or(0);
    let (a, b) = (near(top), near(low));
    let count_on = (b + n - a) % n;
    let mut nodes: Vec<_> = (0..=count_on).filter_map(|k| made.outline.nodes.get((a + k) % n).copied()).collect();
    nodes.first_mut().into_iter().for_each(|k| k.h_in = k.p);
    nodes.last_mut().into_iter().for_each(|k| k.h_out = k.p);
    let round = Line { nodes, closed: false };
    let round_from: Vec<Option<usize>> = (0..count_on).map(|k| made.from.get((a + k) % n).copied().flatten()).collect();

    // The pleat at the centre: under the skirt its cloth has the skirt's own edges, once back and once forth.
    let half_way = 0.5 * middle;
    let no_room = || "The pleat at the centre is too deep for the first pleat beside it".to_owned();
    let upper = part(&round, 0.0, at_x(&round, half_way).ok_or_else(no_room)?);
    let hem = backwards(&round);
    let lower = part(&hem, 0.0, at_x(&hem, half_way).ok_or_else(no_room)?);
    let clear = made.pleats.iter().flat_map(|l| &l.marks).flat_map(|(_, l)| &l.nodes).all(|k| k.p.x > half_way + 0.2);
    if !clear {
        return Err(no_room());
    }
    let (back, over) = (mirror(half_way), Affine::translate((middle, 0.0)));
    let [leg_hem, inner, curve, rest] = legs.on(&half, i, 0.0)?;
    tell(out, i, &inner, &curve, &rest);
    let mut edges = Edges::of(&read.1, &half);
    edges.old(&upper, Affine::IDENTITY);
    edges.old(&backwards(&upper), back);
    edges.carried(&round, &round_from, over);
    edges.old(&lower, back);
    edges.old(&backwards(&lower), Affine::IDENTITY);
    [leg_hem, inner, chain(&[curve, rest])].into_iter().for_each(|l| edges.fresh(l));
    let made_up = edges.closed()?;

    let mut part = Part::new(name, made_up.outline.clone()).upright();
    let ends = |x: f64, from: &Line, to: &Line| straight(back * last(from), back * last(to)).turned(Affine::translate((x - half_way, 0.0)));
    let edge = |x: f64| straight(Point::new(x, top.y), Point::new(x, low.y));
    part.lines = pleat_lines(&made.pleats).into_iter().map(|d| crate::book::Drawn { line: d.line.turned(over), ..d }).collect();
    part.lines.push(drawn(edge(middle), "Faltenbruch", Look::Fold));
    part.lines.push(drawn(ends(half_way, &upper, &lower), "Faltenbruch innen", Look::Help));
    part.lines.push(drawn(edge(0.0), CENTRES.get(i).copied().unwrap_or("Mitte"), Look::Plain));
    let y = top.y + 8.0;
    part.lines.push(drawn(straight(Point::new(middle, y), Point::new(0.0, y)), "Faltenrichtung", Look::Arrow));
    let marks = made.pleats.iter().flat_map(|l| l.notches.iter().map(|p| over * *p));
    part.notches = marks.chain([over * top, over * low, top + Vec2::new(0.0, legs.deep - legs.wide[i.min(1)])]).collect();
    part.grain = Some((Point::new(middle + 2.0, 0.5 * (top.y + low.y)), Vec2::new(0.0, 1.0)));
    (part.count, part.from) = (2, Some((read.0, made_up.from)));
    let waist = made.seen(|e| e == 0);
    Ok((part.turned(read.1.to), waist, length(&half.side)))
}

fn at(line: &Line, i: usize) -> Point {
    line.nodes.get(i).map_or(Point::ORIGIN, |n| n.p)
}

/// The upright through the skirt at `x`, from the waist to the hem.
fn upright(half: &Half, x: f64) -> Result<[Point; 2], String> {
    let line = straight(Point::new(x, -100.0), Point::new(x, 400.0));
    let on = |l: &Line| crossings(l, &line).into_iter().next().ok_or("The pleats reach beyond the side seam");
    Ok([on(&half.level())?, on(&half.hem)?])
}

fn pleat(w: &Work<'_>, [top, low]: [Point; 2], taken: f64, deep: f64) -> Pleat {
    // The fold points to the centre when the cloth lies under the part beside it.
    let beyond = if w.on("toward") { -50.0 } else { 50.0 };
    let under = Hand::of(top, low, top + Vec2::new(beyond, 10.0));
    let mut p = Pleat::new(top, low, Lay::OneWay { under }, [w.get("depth"); 2]);
    if taken > 1e-4 {
        p.taper[0] = Taper { narrower: taken, over: deep };
    }
    let flare = 2.0 * w.get("flare");
    if flare > 1e-4 {
        p.taper[1] = Taper { narrower: -flare, over: (top.distance(low) - deep - 3.0).max(1.0) };
    }
    p
}

fn band(w: &Work<'_>) -> Made {
    let [front, back] = pair(w)?;
    let (a, b) = (front.1.half.sewn(), back.1.half.sewn());
    let long = a + b;
    let (high, up, from, run, lap) = (w.get("high"), w.get("point"), w.get("from"), w.get("run"), w.get("lap"));
    if run < from + 1.0 || run > long - 1.0 {
        return Err("The points must run out behind their tips and before the centre back".into());
    }
    let p = Point::new;
    let tip = p(from, -high - up);
    let foot = p(run, -high);
    let slope = bent(foot, Vec2::new(-0.45 * (run - from), 0.0), tip, 0.35 * (tip - p(from + 0.6 * (run - from), -high)));
    let mut parts = vec![straight(p(0.0, 0.0), p(long, 0.0))];
    if lap > 0.05 {
        parts.push(straight(p(long, 0.0), p(long + lap, 0.0)));
    }
    parts.push(straight(p(long + lap, 0.0), p(long + lap, -high)));
    parts.push(straight(p(long + lap, -high), foot));
    parts.extend([slope, straight(tip, p(0.0, -high)), straight(p(0.0, -high), p(0.0, 0.0))]);
    let mut part = Part::new("Bund mit Spitzen", closed(&parts));
    part.lines = vec![drawn(straight(p(0.0, -high), foot), "Umbruch", Look::Fold), drawn(straight(p(a, 0.0), p(a, -high)), "Seitennaht", Look::Help)];
    part.notches = vec![p(a, 0.0), p(long, 0.0)];
    part.grain = Some((p(0.5 * long, -0.5 * high), Vec2::new(1.0, 0.0)));
    (part.count, part.fold) = (2, true);
    let sewn = parts.first().map_or(0.0, length);
    let mut out = Outcome { parts: vec![part], ..Outcome::default() };
    out.say("Waist, all round", 2.0 * long, Unit::Cm);
    out.say("Sewn edge of the band, all round", 2.0 * sewn, Unit::Cm);
    out.notes.push("The fold at the centre front is the short upright edge beside the points");
    Ok(out)
}
