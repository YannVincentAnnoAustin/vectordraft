//! Longer jackets, and hems that get wider at every seam.

use kurbo::Vec2;

use super::super::legs::{Hem, Hung, Leg, hem_between};
use super::{LENGTH, kind};
use crate::book::darts::shared::Res;
use crate::book::{Ask, Field, Kind, NO_ROOM, Outcome, Pick, Unit, Work};
use crate::lay_on::run::{arrives, at, end, long, start, straight};
use crate::shape::{Line, SAME};

const FROM: &[(&str, &str)] = &[("waist", "At the Waist"), ("hip", "Below the Waist"), ("above", "Above the Hem")];

pub fn kinds() -> Vec<Kind> {
    vec![
        kind(
            ("longer", "Longer or Shorter Jacket"),
            LENGTH,
            "All seams are led on by the same length; the front gets a little longer and its centre leans out below the hip, so that the edges don't gape.",
            vec![Ask::one(Pick::Seam, "Hem of the front"), Ask::some(Pick::Seam, "Hems of the other pieces", 0)],
            vec![
                Field::cm("by", "Longer by", 8.0, -30.0, 80.0),
                Field::cm("more", "Centre Front Longer Still by", 0.5, 0.0, 4.0),
                Field::cm("lean", "Centre Front Out at the Hip by", 0.7, 0.0, 3.0),
                Field::cm("hip", "Hip above the Old Hem", 0.0, 0.0, 60.0),
            ],
        ),
        kind(
            ("flareSeams", "Flared Hem at Every Seam"),
            LENGTH,
            "Every seam you click runs straight out to a wider hem from the waist or from the hip, and the hem becomes a curve.",
            vec![Ask::some(Pick::Seam, "Seams that get wider at the hem", 1), Ask::maybe(Pick::Edge, "Waist at one of these seams")],
            vec![
                Field::cm("by", "Wider at the Hem of Each Edge", 5.0, 0.5, 25.0),
                Field::choice("from", "Begins", FROM),
                Field::cm("hip", "Below the Waist by", 20.0, 1.0, 40.0).with("from", 1),
                Field::cm("above", "Above the Hem by", 40.0, 5.0, 120.0).with("from", 2),
            ],
        ),
    ]
}

/// A seam with the lower end it gets.
struct New<'a> {
    leg: &'a Leg,
    line: Line,
    /// Its hem is square to it.
    square: bool,
}

/// The hems at `legs` as they are now, each once.
fn hems<'a>(legs: &[New<'a>]) -> Vec<(&'a Hem, Line)> {
    let mut out: Vec<(&Hem, Line)> = vec![];
    for l in legs {
        if out.iter().any(|o| o.0.same(&l.leg.hem)) {
            continue;
        }
        let place = |before: bool| {
            let l = legs.iter().find(|o| o.leg.hem.same(&l.leg.hem) && o.leg.before_hem() == before)?;
            Some((end(&l.line), Some(arrives(&l.line)).filter(|_| l.square)))
        };
        out.push((&l.leg.hem, hem_between(&l.leg.hem.line, place(true), place(false))));
    }
    out
}

pub fn flare(w: &Work<'_>) -> Res<Outcome> {
    let mut pieces: Vec<(Hung<'_>, Vec<Leg>)> = vec![];
    for t in w.all(0) {
        if !pieces.iter().any(|p| p.0.base.index == t.piece) {
            pieces.push((Hung::of(w, t.piece)?, vec![]));
        }
        let (hung, legs) = pieces.iter_mut().find(|p| p.0.base.index == t.piece).ok_or(NO_ROOM)?;
        let leg = hung.view.leg(hung.seam(t)?)?;
        if !legs.iter().any(|l| l.same(&leg)) {
            legs.push(leg);
        }
    }
    // Seams that are sewn together begin to change as far above the hem.
    let clicked = match w.taken(1) {
        None => None,
        Some((t, _)) => {
            let all = pieces.iter().filter(|p| p.0.base.index == t.piece).flat_map(|p| &p.1);
            let on = all.filter_map(|l| {
                l.line.nearest(t.at).filter(|n| n.distance < 1.0).map(|n| (n.distance, long(&l.line) - crate::lay_on::run::far_along(&l.line, n.p)))
            });
            Some(on.min_by(|a, b| a.0.total_cmp(&b.0)).ok_or("Click the waist on one of the seams that get wider")?.1)
        }
    };
    let found: Vec<Option<f64>> = pieces.iter().flat_map(|(_, legs)| legs.iter().map(|l| l.waist())).collect();
    let most = found.iter().flatten().copied().fold(0.0, f64::max);
    let mut each = found.into_iter();
    let mut out = Outcome::default();
    let by = w.get("by");
    let (mut inside, mut seams, mut hem) = (false, [0.0; 2], [0.0; 2]);
    for (hung, legs) in &pieces {
        let mut new = vec![];
        for l in legs {
            let own = each.next().flatten();
            let waist =
                || clicked.or(own).or(Some(most).filter(|m| *m > 0.0)).ok_or("These seams have no waist: click where it is, or measure from the hem");
            let cm = match w.count("from") {
                0 => waist()?,
                1 => waist()? - w.get("hip"),
                _ => w.get("above"),
            };
            let line = l.leaned(cm, by, true)?;
            inside |= cuts_in(l, &line, cm);
            seams = [seams[0] + long(&l.line), seams[1] + long(&line)];
            new.push(New { leg: l, line, square: true });
        }
        let hems = hems(&new);
        hem[0] += hems.iter().map(|h| long(&h.0.line)).sum::<f64>();
        hem[1] += hems.iter().map(|h| long(&h.1)).sum::<f64>();
        let legs: Vec<(&Leg, Line)> = new.into_iter().map(|n| (n.leg, n.line)).collect();
        out.changes.push(hung.change(&legs, &hems));
    }
    out.say("These seams before, all together", seams[0], Unit::Cm);
    out.say("These seams after, all together", seams[1], Unit::Cm);
    out.say("Hem of these pieces before", hem[0], Unit::Cm);
    out.say("Hem of these pieces after", hem[1], Unit::Cm);
    out.notes.push("Click both edges of every seam, so that both get as wide");
    if inside {
        out.notes.push("The new edge takes something off at the hip: begin below the waist, or make the hem wider");
    }
    out.notes.push("Let the pieces hang for a day before the hem is evened: slanted edges get longer");
    Ok(out)
}

/// Does the new edge run farther in than the old one?
fn cuts_in(l: &Leg, new: &Line, cm: f64) -> bool {
    let whole = long(&l.line);
    let off = |k: i32| {
        let s = whole - cm + cm * f64::from(k) / 12.0;
        at(&l.line, s).zip(at(new, s)).map_or(0.0, |(a, b)| (a - b).dot(l.out))
    };
    (1..12).map(off).fold(0.0, f64::max) > 0.3
}

/// The centre front from its top through a place farther out at the hip on to the hem, `more` longer than it was.
fn leaning(centre: &Leg, hip: f64, lean: f64, more: f64) -> Res<Line> {
    let (old, whole) = (&centre.line, long(&centre.line));
    let (top, foot) = (start(old), end(old));
    if whole - top.distance(foot) > 0.05 || lean < SAME {
        return centre.led(more);
    }
    let place = at(old, whole - hip).filter(|p| p.distance(top) > 10.0).ok_or("The hip lies too near to the top of the centre front")?;
    let v = foot - top;
    let out = Vec2::new(-v.y, v.x).normalize();
    let out = if out.dot(centre.out) < 0.0 { -out } else { out };
    let way = (place + out * lean - top).normalize();
    // As long as it would be straight down.
    Ok(straight(top, top + way * (whole + more)))
}

pub fn longer(w: &Work<'_>) -> Res<Outcome> {
    let by = w.get("by");
    let mut out = Outcome::default();
    let front = w.taken(0).ok_or(NO_ROOM)?.0;
    let mut done: Vec<(usize, Hem)> = vec![];
    let mut told = [[0.0; 2]; 2];
    for (k, t) in [front].into_iter().chain(w.all(1)).enumerate() {
        let hung = Hung::of(w, t.piece)?;
        let legs = hung.view.beside_hem(hung.seam(t)?)?;
        let [a, _] = &legs;
        if done.iter().any(|(p, h)| *p == t.piece && h.same(&a.hem)) {
            return Err("One of the hems was clicked twice".into());
        }
        if done.iter().any(|(p, _)| *p == t.piece) {
            return Err("Two hems of the same piece: click only one of each piece".into());
        }
        done.push((t.piece, a.hem.clone()));
        let mut new = vec![];
        for (i, l) in legs.iter().enumerate() {
            let centre = k == 0 && i == centre_of(&legs);
            let line = if centre { leaning(l, w.get("hip"), w.get("lean"), by + w.get("more"))? } else { l.led(by)? };
            if k == 0 {
                told[usize::from(centre)] = [long(&l.line), long(&line)];
            }
            new.push(New { leg: l, line, square: centre });
        }
        let hems = hems(&new);
        let legs: Vec<(&Leg, Line)> = new.into_iter().map(|n| (n.leg, n.line)).collect();
        out.changes.push(hung.change(&legs, &hems));
    }
    let [side, centre] = told;
    out.say("Centre front before", centre[0], Unit::Cm);
    out.say("Centre front after", centre[1], Unit::Cm);
    out.say("Side of the front before", side[0], Unit::Cm);
    out.say("Side of the front after", side[1], Unit::Cm);
    out.say("All other seams longer by", by, Unit::Cm);
    if done.len() < 2 {
        out.notes.push("Click the hems of the other pieces too, or their seams don't fit any more");
    }
    if w.get("lean") > SAME && by + w.get("hip") < 5.0 {
        out.notes.push("The centre front only has to lean out when the jacket ends more than 5 cm below the hip");
    }
    out.notes.push("Lengthen the facing and the lining as much");
    Ok(out)
}

/// Which of the two seams at the hem of the front is the centre: the straight one, or the longer of two.
fn centre_of(legs: &[Leg; 2]) -> usize {
    let bow = |l: &Leg| long(&l.line) - start(&l.line).distance(end(&l.line));
    let [a, b] = [&legs[0], &legs[1]];
    if (bow(a) < 0.02) == (bow(b) < 0.02) { usize::from(long(&b.line) > long(&a.line)) } else { usize::from(bow(b) < bow(a)) }
}
