//! Waistbands of two kinds in one: a band with a tie band above it, and a band that is plain in the middle and elastic at
//! the sides.

use kurbo::{Affine, Point, Vec2};

use super::{BACK, Drawn, FRONT, Field, Kind, Leg, Look, NARROW, Outcome, Part, Res, Run, WAIST, Work};
use super::{across, change, clipped, cm, cut_from, drawn, fold, kind, leg, line, on_leg, said, strip};
use crate::lay_on::run::at;
use crate::shape::Line;
use crate::trousers::run::unit;
use crate::trousers::strip::{Strip, below, closings, cut_strip, over};
use crate::trousers::waist::above;

const DOWN: Vec2 = Vec2::new(0.0, 1.0);

pub(super) fn kinds() -> Vec<Kind> {
    vec![
        kind(
            WAIST,
            "doubleBand",
            "Band with a Tie Band Above It",
            "A shaped band sits below the waist, and long loops above it carry a tie band that lies on the waistline.",
            vec![FRONT, BACK],
            vec![
                Field::cm("band", "Height of the Band", 4.5, 2.0, 10.0),
                Field::cm("gap", "Gap Under the Tie Band", 1.5, 0.0, 5.0),
                Field::cm("tie", "Width of the Tie Band", 3.5, 1.5, 8.0),
                Field::cm("under", "Underlap at the Centre Front", 3.0, 0.0, 6.0),
                Field::cm("ring", "Tie Band Beyond the Centre, for the Ring", 3.0, 0.0, 10.0),
                Field::cm("bow", "Tie Band Beyond the Centre, to Tie", 40.0, 0.0, 120.0),
                Field::cm("loop", "Width of the Loops", 2.5, 1.0, 5.0),
            ],
        ),
        kind(
            WAIST,
            "sideElastic",
            "Band with Elastic at the Sides",
            "The band is cut on at the centre front and sewn on at the centre back, and between them runs a gathered casing with elastic.",
            vec![FRONT, BACK],
            vec![
                Field::cm("band", "Height of the Band", 5.0, 2.0, 10.0),
                Field::cm("elastic", "Height of the Elastic", 3.5, 1.0, 10.0),
                Field::cm("beside", "Elastic Begins Beside the Back Dart", 2.5, 0.5, 8.0),
                Field::number("full", "Casing as Long as the Elastic Times", crate::book::Unit::Factor, 2.0, 1.2, 3.0),
                Field::cm("facing", "Height of the Facing", 3.0, 0.0, 6.0),
            ],
        ),
    ]
}

fn two_legs(w: &Work<'_>) -> Res<[(usize, Leg); 2]> {
    let both = [leg(w, 0).map_err(said)?, leg(w, 1).map_err(said)?];
    if both[0].0 == both[1].0 {
        return Err(crate::trousers::TrouserError::OnePiece.to_string());
    }
    Ok(both)
}

pub(super) fn double(w: &Work<'_>) -> Res<Outcome> {
    let legs = two_legs(w)?;
    let [band, gap, tie, wide] = ["band", "gap", "tie", "loop"].map(|k| w.get(k));
    let from = 0.5 * tie + gap;
    let mut out = Outcome::default();
    let mut waist = 0.0;
    let mut now = vec![];
    for (i, (piece, before)) in legs.iter().enumerate() {
        let mut leg = before.clone();
        waist += leg.waist_width();
        let (cut, _) = cut_strip(&mut leg, from, from + band).map_err(said)?;
        clipped(&mut leg);
        let (c0, c1) = (cut.top.end(), cut.low.end());
        let mut centre = Run::straight([c0, c1], before.centre.first());
        let middle = line([c0, c1]);
        let under = w.get("under");
        if i == 0 && under > 0.05 {
            let v = unit(c1 - c0);
            let out = under * Vec2::new(v.y, -v.x);
            centre = Run::straight([c0, c0 + out, c1 + out, c1], None);
        }
        let side = before.side.part(before.side.length() - from - band, before.side.length() - from);
        let ring = cut.ring(centre, &side);
        let home = before.home();
        let mut p = cut_from(*piece, before, if i == 0 { "Bund vorne" } else { "Bund hinten" }, ring, if i == 0 { 4 } else { 2 });
        let drawn_as = if i == 0 { drawn(middle, "Vordere Mitte", Look::Plain) } else { fold(c0, c1) };
        p.lines = on_leg(before, [drawn_as]);
        p.fold = i == 1;
        p.grain = Some((p.grain.map_or(home * c0, |g| g.0), unit(home * c1 - home * c0)));
        // A loop sits on the middle dart, or at the crease.
        let place = match cut.joints.get(cut.joints.len() / 2) {
            Some(j) => cut.low.far(*j),
            None => across(&cut.low, Point::ORIGIN, DOWN).map_or(0.5 * cut.low.length(), |p| cut.low.far(p.p)),
        };
        p.notches = [-0.5, 0.5].iter().filter_map(|k| at(&cut.low.line, place + k * wide)).map(|q| home * q).collect();
        now.push((cut.low.length(), leg.waist_width()));
        out.parts.push(p);
        out.changes.push(change(w, *piece, before, leg));
    }
    let long = 2.0 * waist;
    let (ring, bow) = (w.get("ring"), w.get("bow"));
    let whole = ring + long + bow;
    let point = if bow > tie + 4.0 { tie.min(4.0) } else { 0.0 };
    let edge = [(0.0, 0.0), (whole - point, 0.0), (whole, tie), (whole - point, 2.0 * tie), (0.0, 2.0 * tie)];
    let mut belt = Part::new("Bindeband", if point > 0.0 { Line::polygon(edge) } else { crate::book::details::draw::rect(whole, 2.0 * tie) });
    belt.count = 1;
    belt.grain = Some((Point::new(ring + 0.5 * long, tie), Vec2::new(1.0, 0.0)));
    let level = |x: f64, name: &'static str| drawn(line([Point::new(x, 0.0), Point::new(x, 2.0 * tie)]), name, Look::Plain);
    belt.lines =
        vec![fold(Point::new(0.0, tie), Point::new(whole, tie)), level(ring + 0.5 * long, "Hintere Mitte"), level(ring + long, "Vordere Mitte")];
    if ring > 0.05 {
        belt.lines.push(level(ring, "Vordere Mitte"));
    }
    out.parts.push(belt);
    let high = band + gap + tie;
    let mut hoop = strip("Gürtelschlaufe", wide, 2.0 * high, 4, DOWN);
    hoop.lines.push(fold(Point::new(0.0, high), Point::new(wide, high)));
    out.parts.push(hoop);
    for ((cut, left), [a, b]) in
        now.iter().zip([["Lower edge of the band, front", "Trousers under it, front"], ["Lower edge of the band, back", "Trousers under it, back"]])
    {
        cm(&mut out, a, *cut);
        cm(&mut out, b, *left);
    }
    cm(&mut out, "Tie band around the waist", long);
    cm(&mut out, "Length of a finished loop", high);
    out.notes.push("Cut the underlap off again on the side that lies on top");
    Ok(out)
}

/// The edges of a band above the waist of `leg` over the seams `from` to `to`, and how each closes on the next one to
/// the centre.
struct Above {
    tops: Vec<Run>,
    lows: Vec<Run>,
    by: Vec<Affine>,
}

fn over_waist(leg: &mut Leg, up: f64) -> Above {
    let waist = leg.parts_of_waist();
    let (tops, darts) = above(leg, &waist, up, 0.0, 0.0, false);
    let mut by = Affine::IDENTITY;
    let mut all = vec![by];
    for (a, d, b) in darts.iter().rev() {
        by *= over([d.a, *a], [d.b, *b]);
        all.push(by);
    }
    all.reverse();
    Above { tops, lows: waist.seams, by: all }
}

/// A facing `high` along the waist over the first `count` seams, of which the last one ends at `x` if that is given.
fn facing(leg: &mut Leg, high: f64, count: usize, x: Option<f64>) -> Res<Run> {
    let waist = leg.parts_of_waist();
    let mut lows = below(leg, &waist, high);
    let mut tops = waist.seams.clone();
    let mut darts = waist.darts.clone();
    tops.truncate(count);
    lows.truncate(count);
    darts.truncate(count.saturating_sub(1));
    if let Some(x) = x {
        for all in [&mut tops, &mut lows] {
            let r = all.last_mut().ok_or(NARROW)?;
            *r = r.split(&across(r, Point::new(x, 0.0), DOWN).ok_or(NARROW)?).0;
        }
    }
    let made = Strip::new(&tops, &lows, closings(&darts)).map_err(said)?;
    let long = leg.side.length();
    let end = Run::straight([made.top.end(), made.low.end()], None);
    Ok(made.ring(end, &leg.side.part(long - high, long)))
}

pub(super) fn elastic(w: &Work<'_>) -> Res<Outcome> {
    let [(front_piece, was_front), (back_piece, was_back)] = two_legs(w)?;
    let (mut front, mut back) = (was_front.clone(), was_back.clone());
    let [up, high, beside, high_facing] = ["band", "elastic", "beside", "facing"].map(|k| w.get(k));
    if high > up {
        return Err("The elastic can't be higher than the band".into());
    }
    // In front the band stays on between the centre and the dart next to the crease.
    let legs = front.dart_legs();
    let over_front = over_waist(&mut front, up);
    let darts = front.darts();
    let far = |i: usize| darts.get(i).map_or(f64::INFINITY, |d| d.a.midpoint(d.b).x.abs());
    let near = (0..darts.len()).min_by(|a, b| far(*a).total_cmp(&far(*b))).filter(|i| far(*i) < 6.0);
    let mut parts = vec![];
    let split = |r: &Run| across(r, Point::ORIGIN, DOWN).map(|p| r.split(&p));
    let (mut lows, mut tops) = (over_front.lows.clone(), over_front.tops.clone());
    let kept = match near {
        Some(k) => k + 1,
        None => {
            // Without a dart there it is divided at the crease.
            let k = lows.iter().position(|r| split(r).is_some()).ok_or(NARROW)?;
            for all in [&mut lows, &mut tops] {
                let (a, b) = all.get(k).and_then(split).ok_or(NARROW)?;
                all.splice(k..=k, [a, b]);
            }
            k + 1
        }
    };
    let side_front: f64 = tops.iter().take(kept).map(Run::length).sum();
    let sewn_front: f64 = lows.iter().take(kept).map(Run::length).sum();
    let mut waist = Run::default();
    let mut dart = darts.iter();
    let seams = lows.len();
    let mut edges = lows.iter().zip(&tops).enumerate();
    edges.try_for_each(|(i, (low, top))| {
        let own = if i < kept { low } else { top };
        let from = waist.end();
        if i == kept && near.is_none() {
            waist = std::mem::take(&mut waist).then(Run::straight([from, own.start()], None));
        } else if i > 0 {
            let d = dart.next()?;
            let way = if i == kept {
                vec![from, d.tip, d.b, own.start()]
            } else if i > kept {
                vec![from, d.a, d.tip, d.b, own.start()]
            } else {
                vec![from, d.tip, d.b]
            };
            waist = std::mem::take(&mut waist).then(Run::straight(way, legs));
        }
        waist = std::mem::take(&mut waist).then(own.clone());
        Some(())
    });
    let (Some(first_low), Some(first_top), Some(centre)) = (lows.get(kept), tops.get(kept), tops.last()) else { return Err(NARROW.into()) };
    let c = front.centre.start();
    let on_centre = Run::straight([centre.end(), c], front.centre.first());
    let marks = [first_low.start(), first_low.start() + high * unit(first_top.start() - first_low.start())];
    let by = over_front.by.get(over_front.by.len().saturating_sub(seams - kept)..).unwrap_or(&[]).to_vec();
    let on = Strip::new(tops.get(kept..).unwrap_or(&[]), lows.get(kept..).unwrap_or(&[]), by).map_err(said)?;
    let ring = on.ring(on_centre.clone(), &Run::straight([first_low.start(), first_top.start()], None));
    parts.push(cut_from(front_piece, &was_front, "Beleg Bund vorne", ring, 2));
    // Behind it is a piece of its own, up to a little beyond the outermost dart.
    let over_back = over_waist(&mut back, up);
    let (mut back_lows, mut back_tops) = (over_back.lows.clone(), over_back.tops.clone());
    let alone = back_lows.len() == 1;
    let outer = back_lows.first().ok_or(NARROW)?;
    let place = if alone { 0.5 * outer.length() } else { outer.length() - beside };
    if place < 1.0 {
        return Err(NARROW.into());
    }
    let x = outer.split_along(place).0.end().x;
    let split = |r: &Run| across(r, Point::new(x, 0.0), DOWN).map(|p| r.split(&p));
    let cut_off = |all: &mut Vec<Run>| -> Res<f64> {
        let r = all.first_mut().ok_or(NARROW)?;
        let (a, b) = split(r).ok_or(NARROW)?;
        *r = b;
        Ok(a.length())
    };
    let sewn_back = cut_off(&mut back_lows)?;
    let side_back = cut_off(&mut back_tops)?;
    let made = Strip::new(&back_tops, &back_lows, over_back.by).map_err(said)?;
    let edge = Run::straight([back_lows.first().map(Run::start).unwrap_or_default(), back_tops.first().map(Run::start).unwrap_or_default()], None);
    let sewn_on = made.low.length();
    let mark = made.outer() * (edge.start() + high * unit(edge.end() - edge.start()));
    let ring = made.ring(Run::straight([made.top.end(), made.low.end()], back.centre.first()), &edge);
    let mut p = cut_from(back_piece, &was_back, "Bund hinten Mitte", ring, 4);
    p.notches = std::iter::once(&mark).chain(&made.joints).map(|q| was_back.home() * *q).collect();
    p.lines = on_leg(&was_back, [drawn(line([made.top.end(), made.low.end()]), "Hintere Mitte", Look::Plain)]);
    parts.push(p);
    let long = side_front + side_back;
    parts.push(strip("Gummiband Bund", long, high, 2, Vec2::new(1.0, 0.0)));
    let full = w.get("full") * long;
    let mut casing = strip("Gummibund", full, 2.0 * high, 2, DOWN);
    casing.lines.push(fold(Point::new(0.0, high), Point::new(full, high)));
    parts.push(casing);
    if high_facing > 0.05 {
        let ring = facing(&mut front, high_facing, kept, near.is_none().then_some(0.0))?;
        parts.push(cut_from(front_piece, &was_front, "Beleg Vorderhose Seite", ring, 2));
        let ring = facing(&mut back, high_facing, 1, Some(x))?;
        parts.push(cut_from(back_piece, &was_back, "Beleg Hinterhose Seite", ring, 2));
    }
    front.waist = waist;
    front.centre = on_centre.then(front.centre.clone());
    if crate::shape::crosses_itself(&front.outline()) {
        return Err(NARROW.into());
    }
    let mut c = change(w, front_piece, &was_front, front.clone());
    let upper = lows.iter().skip(kept).map(|r| drawn(r.line.clone(), "Taille", Look::Plain));
    let lines: Vec<Drawn> = upper.collect();
    c.lines = on_leg(&was_front, lines);
    c.notches = vec![was_front.home() * marks[1]];
    let place = was_back.home() * outer_point(&was_back, x);
    let behind = crate::book::Change { piece: back_piece, notches: vec![place], ..Default::default() };
    let mut out = Outcome { changes: vec![c, behind], parts, ..Outcome::default() };
    cm(&mut out, "Elastic, each side", long);
    cm(&mut out, "Casing, each side", full);
    cm(&mut out, "Edge of the trousers the casing is sewn to", sewn_front + sewn_back);
    cm(&mut out, "Lower edge of the back band", sewn_on);
    cm(&mut out, "Edge of the back it is sewn to", back_lows.iter().map(Run::length).sum());
    out.notes.push("Gather the casing onto the edge of the trousers and pull the elastic in");
    out.notes.push("Pleats in the front and the back give the width the elastic lets out");
    Ok(out)
}

/// The place on the waist of `leg` above `x`.
fn outer_point(leg: &Leg, x: f64) -> Point {
    across(&leg.waist, Point::new(x, 0.0), DOWN).map_or(leg.side.end(), |p| p.p)
}
