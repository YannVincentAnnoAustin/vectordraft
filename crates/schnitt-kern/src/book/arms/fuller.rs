//! Sleeves that are opened: at the cap for gathers there, at the hem for a wide or a bell-shaped one, or at
//! both. An elbow dart is closed for the width at the cap first.

use kurbo::{Point, Vec2};

use super::laid::sewn;
use super::set_in::{Arm, dart_in, eased};
use super::walk::along;
use crate::book::{Kind, NO_ROOM, Outcome, Unit, Work};
use crate::cut::Amount;
use crate::lay_on::run::{arrives, at, chain, cut, end, hit, leaves, long, start};
use crate::shape::backwards;
use crate::spread::Opening;

const LEFT_OUT: &str = "The elbow dart was left out: its width goes into the hem";
const CLOSED: &str = "The elbow dart was closed: its width goes into the cap";
const PART: &str = "Only a part of the elbow dart was needed for the cap: the rest of it is still at the hem";

/// The two kinds that are gathered at the cap can be gathered at its top alone.
const GATHER: &[(&str, &str)] = &[("all", "Along the Whole Cap"), ("top", "Only at the Top")];

/// The kinds made here, with the cuts, the width at cap and hem, how far the cap goes up and the hem down.
const KINDS: [(&str, &str, &str, [f64; 5]); 4] = [
    (
        "clubSleeve",
        "Sleeve with Gathers at the Cap",
        "The sleeve is opened at the cap for gathers and stays narrow at the hem.",
        [1.0, 8.0, 0.0, 4.0, 0.0],
    ),
    ("puffSleeve", "Puff Sleeve", "The sleeve is opened at the cap and at the hem, and gathered at both.", [3.0, 18.0, 18.0, 3.0, 2.5]),
    ("bishopSleeve", "Sleeve Gathered into a Cuff", "The sleeve is opened at the hem; the cap stays as long as it is.", [3.0, 0.0, 18.0, 0.0, 1.5]),
    ("bellSleeve", "Bell Sleeve", "The hem is opened so far that it falls in folds; the cap stays as long as it is.", [4.0, 0.0, 26.0, 0.0, 0.0]),
];

pub fn kinds() -> Vec<Kind> {
    use crate::book::Field as F;
    let one = |(key, label, about, [count, cap, hem, raise, drop]): (_, _, _, [f64; 5])| {
        let cuts = F::count("cuts", "Number of Cuts", count, 1.0, 12.0);
        let mut fields = vec![F::cm("cap", "Widen the Cap by", cap, 0.0, 60.0), F::cm("hem", "Widen the Hem by", hem, 0.0, 120.0)];
        if cap > 0.0 {
            fields.extend([
                F::choice("gather", "Gathers at the Cap", GATHER),
                cuts.with("gather", 0),
                F::count("cutsTop", "Number of Cuts at the Top", 3.0, 2.0, 8.0).with("gather", 1),
                F::cm("apart", "Cuts Lie Apart by", 5.0, 1.0, 10.0).with("gather", 1),
            ]);
        } else {
            fields.push(cuts);
        }
        fields.extend([F::cm("raise", "Raise the Cap by", raise, 0.0, 12.0), F::cm("drop", "Lower the Hem in the Middle by", drop, 0.0, 8.0)]);
        Kind { key, label, chapter: super::plain::FULLER, about, asks: super::plain::asks(), fields }
    };
    KINDS.into_iter().map(one).collect()
}

pub fn has(key: &str) -> bool {
    KINDS.iter().any(|k| k.0 == key)
}

pub fn run(w: &Work<'_>, arm: &mut Arm, armholes: Option<f64>) -> Result<Outcome, String> {
    let mut out = Outcome::default();
    let (cap, hem) = (w.get("cap"), w.get("hem"));
    let (raise, drop) = (w.get("raise"), w.get("drop"));
    let before = (arm.cap_length(), sewn(&arm.now.hem));
    let mut open = cap;
    let mut turned = false;
    let top = if w.kind.field("gather").is_some() && w.count("gather") == 1 { Some(Top::of(w, arm, cap, hem)?) } else { None };
    if let Some(tip) = arm.dart().filter(|_| cap > 0.0 && top.is_none()) {
        let was = arm.across();
        let wide = arm.turn_dart(tip, arm.top, Amount::Cm(cap))?;
        arm.level(was);
        Arm::fill(&mut arm.now.cap);
        open = (cap - wide).max(0.0);
        turned = true;
        out.notes.push(if arm.dart().is_some() { PART } else { CLOSED });
    }
    if dart_in(&arm.now.hem).is_some() && (hem > 0.0 || drop > 0.0 || top.is_some()) {
        Arm::fill(&mut arm.now.hem);
        out.notes.push(LEFT_OUT);
    }
    // What the filled darts leave is a new outline.
    if open < 0.01 {
        open = 0.0;
    }
    if let Some(top) = top.as_ref().filter(|_| open > 0.0 || hem > 0.0) {
        arm.open(&top.cuts)?;
    } else if open > 0.0 || hem > 0.0 {
        let lines = lines(arm, w.count("cuts").max(1), open, hem).ok_or(NO_ROOM)?;
        arm.open(&lines)?;
    }
    if let Some(top) = &top {
        top.drawn(arm, raise)?;
    } else if cap > 0.0 || raise > 0.0 {
        arm.new_cap(raise)?;
    } else {
        arm.smooth_cap(before.0);
    }
    if dart_in(&arm.now.hem).is_none() && (cap > 0.0 || hem > 0.0 || drop > 0.0 || turned) {
        arm.new_hem(drop);
    }
    arm.sound()?;
    let now = (arm.cap_length(), sewn(&arm.now.hem));
    out.say("Cap before", before.0, Unit::Cm);
    out.say("Cap of the sleeve", now.0, Unit::Cm);
    match armholes {
        Some(hole) => out.say("Gathers at the cap", now.0 - hole, Unit::Cm),
        None => out.say("Cap longer by", now.0 - before.0, Unit::Cm),
    }
    out.say("Hem before", before.1, Unit::Cm);
    out.say("Hem", now.1, Unit::Cm);
    arm.seams_said(&mut out);
    let mut change = arm.change();
    if let Some(top) = &top {
        let [from, to, shoulder] = top.on(arm).ok_or(NO_ROOM)?;
        out.say("Gather between the new notches", to - from, Unit::Cm);
        out.say("Gathered to", top.rest[1], Unit::Cm);
        out.notes.push("Gather the cap only between the two new notches; beside them it is set in as it is. The notch between them meets the shoulder seam");
        change.notches = [from, shoulder, to].into_iter().filter_map(|cm| at(&arm.now.cap, cm)).collect();
    } else if cap > 0.0 {
        change.notches = marks(w, arm);
    }
    out.changes.push(change);
    Ok(out)
}

/// Cuts beside each other at the top of the cap, down along the sleeve.
struct Top {
    cuts: Vec<Opening>,
    /// The cap from the front notch to the first cut, between the outer ones, and on to the back notch.
    rest: [f64; 3],
    /// Where the top was, as a part of the way from the back notch to the front one.
    shoulder: f64,
}

impl Top {
    fn of(w: &Work<'_>, arm: &Arm, cap: f64, hem: f64) -> Result<Self, String> {
        const BESIDE: &str = "The cuts reach beyond the notches on the cap: take fewer of them, or bring them closer together";
        let edge = &arm.now.cap;
        let n = w.count("cutsTop").max(2);
        let down = (arm.middle - arm.top).normalize();
        let across = Vec2::new(-down.y, down.x);
        let across = if across.dot(arm.to_back()) < 0.0 { -across } else { across };
        let (a, b) = (along(edge, arm.notches[0]).ok_or(NO_ROOM)?, along(edge, arm.notches[1]).ok_or(NO_ROOM)?);
        let mut places = vec![];
        let mut cuts = vec![];
        for k in 0..n {
            let p = arm.top + across * ((k as f64 - 0.5 * (n - 1) as f64) * w.get("apart"));
            let (from, to) = (hit(edge, p - down, down).ok_or(BESIDE)?, hit(&arm.now.hem, p, down).ok_or(NO_ROOM)?);
            if from < a + 0.5 || from > b - 0.5 {
                return Err(BESIDE.into());
            }
            places.push(from);
            let (start, end) = (at(edge, from).ok_or(NO_ROOM)?, at(&arm.now.hem, to).ok_or(NO_ROOM)?);
            cuts.push(Opening { start, end, at_start: cap / n as f64, at_end: hem / n as f64 });
        }
        let (Some(first), Some(last)) = (places.first(), places.last()) else { return Err(NO_ROOM.into()) };
        let top = along(edge, arm.top).ok_or(NO_ROOM)?;
        Ok(Self { cuts, rest: [first - a, last - first, b - last], shoulder: (b - top) / (b - a) })
    }

    /// The opened cap drawn anew over a top that lies `raise` above it, from the outer cuts or, where it is too flat
    /// there for a round top, from farther down.
    fn drawn(&self, arm: &mut Arm, raise: f64) -> Result<(), String> {
        let edge = arm.now.cap.clone();
        let place = |i: usize| arm.notches.get(i).and_then(|p| along(&edge, *p)).ok_or(NO_ROOM);
        let (a, b) = (place(0)?, place(1)?);
        let (from, to) = (a + self.rest[0], b - self.rest[2]);
        let (up, across) = (arm.up(), arm.to_back());
        let on = |cm: f64| at(&edge, cm).ok_or(NO_ROOM);
        let half = on(0.5 * (from + to))?;
        let height = |p: Point| (p - half).dot(up);
        let high = (0..=60).filter_map(|k| at(&edge, from + (to - from) * f64::from(k) / 60.0)).map(height).fold(0.0, f64::max);
        let top = half + up * (high + raise);
        // From `first` out, and as far down as `last`: a line that rises more steeply than the way to the top.
        let round = |first: f64, last: f64| {
            let found = (0..=24).map(|k| first + (last - first) * f64::from(k) / 24.0).find(|cm| {
                let Some((p, way)) = at(&edge, *cm).zip(at(&edge, cm + 0.05)).map(|(p, q)| (p, q - p)) else { return false };
                let (rise, run) = (way.dot(up).abs(), way.dot(across).abs());
                let (high, far) = (height(top) - height(p), (top - p).dot(across).abs());
                // The two directions meet well before the top.
                high > 0.0 && run * high < 0.6 * rise * far
            });
            found.unwrap_or(last)
        };
        let [low_f, _] = cut(&edge, round(from, a)).ok_or(NO_ROOM)?;
        let [_, low_b] = cut(&edge, round(to, b)).ok_or(NO_ROOM)?;
        let first = eased(end(&low_f), arrives(&low_f), top, across);
        let last = backwards(&eased(start(&low_b), -leaves(&low_b), top, -across));
        arm.now.cap = chain(&[&low_f, &first, &last, &low_b]);
        arm.top = top;
        Ok(())
    }

    /// Where the gathers begin and end on the new cap, and where the shoulder seam meets it.
    fn on(&self, arm: &Arm) -> Option<[f64; 3]> {
        let (a, b) = (along(&arm.now.cap, arm.notches[0])?, along(&arm.now.cap, arm.notches[1])?);
        let (from, to) = (a + self.rest[0], b - self.rest[2]);
        (from < to).then_some([from, to, b - self.shoulder * (b - a)])
    }
}

/// `count` lines from the cap between the notches down to the hem.
fn lines(arm: &Arm, count: usize, cap: f64, hem: f64) -> Option<Vec<Opening>> {
    let edge = &arm.now.cap;
    let (a, b) = (along(edge, arm.notches[0])?, along(edge, arm.notches[1])?);
    let low = long(&arm.now.hem);
    let n = count as f64;
    let line = |k: usize| {
        let t = (k as f64 + 0.5) / n;
        // The hem runs from the back to the front.
        Some(Opening { start: at(edge, a + t * (b - a))?, end: at(&arm.now.hem, (1.0 - t) * low)?, at_start: cap / n, at_end: hem / n })
    };
    (0..count).map(line).collect()
}

/// New notches where the gathers begin and end, and at the top, unless the sleeve has them already.
fn marks(w: &Work<'_>, arm: &Arm) -> Vec<Point> {
    let known = w.taken(0).map_or(0, |(_, g)| g.notches.len());
    if known > 0 { vec![] } else { vec![arm.notches[0], arm.top, arm.notches[1]] }
}
