//! The waist of trousers: lower, higher, without darts, with a yoke or with pleats.

use kurbo::Point;

use super::super::{Change, Drawn, Field, Inner, Kind, Look, Outcome, Part, Unit, Work};
use super::{BACK, FRONT, Made, both, change, drawn, kind, leg, pair, percent};
use crate::pleats::{self, Hand, Pleat, lay};
use crate::shape::Piece;
use crate::trousers::legs::Pair;
use crate::trousers::waist::{Lowered, raised};
use crate::trousers::yoke::{Cut, yoke};
use crate::trousers::{Leg, TrouserError};

const CHAPTER: &str = "Waist and Waistband";
/// The hem of the crease is looked for so near to the edge (cm).
const REACH: f64 = 0.05;

pub(super) fn kinds() -> Vec<Kind> {
    let of = |key, label, about, asks, fields| kind(CHAPTER, key, label, about, asks, fields);
    vec![
        of(
            "hipster",
            "Hip Trousers",
            "The waist is cut lower; what is left of the dart in front goes into the centre and the side.",
            vec![FRONT, BACK],
            vec![
                Field::cm("lower", "Lower the Waist by", 4.0, 0.5, 14.0),
                percent("centre", "Taken Off at the Centre Front", 50.0),
                Field::tick("back", "Take In the Back as Well and Make Its Dart Smaller", true),
            ],
        ),
        of(
            "noDart",
            "Front without a Dart",
            "The dart in front goes; its width is taken off at the centre, which gets slanted, and at the side.",
            vec![FRONT, BACK],
            vec![
                Field::choice("how", "Seams", &[("top", "Move Only Their Upper Ends"), ("knee", "Turn as a Whole from the Knee")]),
                percent("centre", "Taken Off at the Centre Front", 60.0).with("how", 0),
                Field::tick("back", "Take In the Back as Well and Make Its Dart Smaller", false).with("how", 0),
            ],
        ),
        of(
            "highWaist",
            "High Waist Cut in One",
            "The waistband is cut on above the waist; the darts go on into it.",
            vec![FRONT, BACK],
            vec![
                Field::cm("up", "Height of the Band", 5.0, 1.0, 18.0),
                Field::cm("out", "Wider at the Side by", 0.25, 0.0, 3.0),
                Field::cm("narrower", "Darts Narrower at the Top by", 0.5, 0.0, 3.0),
            ],
        ),
        of(
            "yoke",
            "Yoke Behind",
            "A yoke as on jeans: its dart is closed, and what is left of it below is taken off at the side.",
            vec![BACK],
            vec![
                Field::cm("side", "Height at the Side", 4.0, 1.0, 15.0),
                Field::cm("centre", "Height at the Centre Back", 7.0, 1.0, 20.0),
                Field::cm("bow", "Lower Edge Curved Up by", 0.0, 0.0, 4.0),
                percent("share", "Rest of the Dart Taken Off at the Centre", 0.0),
            ],
        ),
        of(
            "pleats",
            "Pleats at the Front Waist",
            "The front is opened along the crease and beside it for pleats; the dart becomes one of them.",
            vec![FRONT],
            vec![
                Field::count("count", "Pleats", 2.0, 1.0, 4.0),
                Field::cm("deep", "Pleat at the Crease", 4.0, 0.5, 12.0),
                Field::cm("next", "The Other Pleats", 2.5, 0.5, 12.0),
                Field::cm("space", "Space between Them", 3.0, 1.0, 8.0),
                Field::tick("dart", "The Dart Becomes a Pleat", true),
                Field::choice("hem", "Below", &[("narrow", "Running Out to the Hem"), ("parallel", "As Wide Down to the Hem")]),
                Field::choice("way", "Pleats Lie to", &[("side", "The Side"), ("centre", "The Centre")]),
                Field::cm("beside", "First Pleat Beside the Crease by", 0.0, 0.0, 12.0),
                Field::cm("stitched", "Stitched Down for", 0.0, 0.0, 60.0),
            ],
        ),
    ]
}

pub(super) fn run(w: &Work<'_>) -> Made {
    let made = match w.kind.key {
        "hipster" => lowered(w, w.get("lower")),
        "noDart" if w.count("how") == 1 => from_knee(w),
        "noDart" => lowered(w, 0.0),
        "highWaist" => high(w),
        "yoke" => with_yoke(w),
        "pleats" => pleated(w),
        _ => return None,
    };
    Some(made)
}

fn waists(out: &mut Outcome, before: [f64; 2], now: [f64; 2]) {
    out.say("Waist before, front", before[0], Unit::Cm);
    out.say("Waist before, back", before[1], Unit::Cm);
    out.say("Upper edge, front", now[0], Unit::Cm);
    out.say("Upper edge, back", now[1], Unit::Cm);
}

fn lowered(w: &Work<'_>, by: f64) -> Result<Outcome, TrouserError> {
    let (pieces, before) = pair(w)?;
    if by <= 0.0 && before.front.darts().is_empty() {
        return Err(TrouserError::NoDart);
    }
    let how = Lowered { by, at_centre: w.get("centre") / 100.0, back: w.on("back") };
    let old = [before.front.waist_width(), before.back.waist_width()];
    let (now, _) = before.clone().lowered(how)?;
    let new = [now.front.waist_width(), now.back.waist_width()];
    let mut out = both(w, pieces, &before, now);
    waists(&mut out, old, new);
    if by > 0.0 {
        out.notes.push("Compare the new upper edge with the body at that height");
    }
    Ok(out)
}

/// The front's dart goes into all the long seams, turned about the knee, and a quarter of it into the back.
fn from_knee(w: &Work<'_>) -> Result<Outcome, TrouserError> {
    let (pieces, before) = pair(w)?;
    let now = before.clone().dart_into_seams()?;
    let [old, new] = [&before, &now].map(|p| [p.front.waist_width(), p.back.waist_width()]);
    let hip = |p: &Pair| p.wide(Leg::seat);
    let hips = [hip(&before), hip(&now)];
    let mut out = both(w, pieces, &before, now);
    waists(&mut out, old, new);
    out.say("Hip before, front and back", hips[0], Unit::Cm);
    out.say("Hip, front and back", hips[1], Unit::Cm);
    out.notes.push("The hip gets narrower too: compare it with the body and its ease");
    Ok(out)
}

fn high(w: &Work<'_>) -> Result<Outcome, TrouserError> {
    let (pieces, before) = pair(w)?;
    let mut now = before.clone();
    let (up, wide, narrow) = (w.get("up"), w.get("out"), w.get("narrower"));
    if wide > 0.5 * up {
        return Err(TrouserError::NoRoom);
    }
    let old = [before.front.waist_width(), before.back.waist_width()];
    let (front, one) = raised(&mut now.front, up, wide, narrow, false)?;
    let (back, two) = raised(&mut now.back, up, wide, narrow, true)?;
    let lines = [drawn(&now.front, front, "Taille", Look::Plain), drawn(&now.back, back, "Taille", Look::Plain)];
    let mut out = both(w, pieces, &before, now);
    out.changes.iter_mut().zip(lines).for_each(|(c, l)| c.lines = l);
    waists(&mut out, old, [one, two]);
    out.notes.push("The band needs a facing: cut it from the upper edge with the darts closed");
    Ok(out)
}

fn with_yoke(w: &Work<'_>) -> Result<Outcome, TrouserError> {
    let (piece, before) = leg(w, 0)?;
    let mut now = before.clone();
    let made = yoke(&mut now, Cut { side: w.get("side"), centre: w.get("centre"), bow: w.get("bow"), at_centre: w.get("share") / 100.0 })?;
    let (outline, from) = made.on_page(&before);
    let mut out = Outcome::default();
    out.say("Lower edge of the yoke", made.seam[0], Unit::Cm);
    out.say("Edge of the back it is sewn to", made.seam[1], Unit::Cm);
    out.say("Waist before, back", before.waist_width(), Unit::Cm);
    out.say("Upper edge of the yoke", made.waist, Unit::Cm);
    out.say("Side seam before", before.side.length(), Unit::Cm);
    out.say("Side seam of back and yoke", now.side.length() + w.get("side"), Unit::Cm);
    out.say("Taken off at the side", made.taken[0], Unit::Cm);
    if made.taken[1] != 0.0 {
        out.say("Taken off at the centre", made.taken[1], Unit::Cm);
    }
    if !before.darts().is_empty() {
        out.notes.push("The dart is closed in the yoke: even out its two long edges");
    }
    let mut p = Part::new("Sattel hinten", outline);
    let middle = super::super::clicks::within(&p.outline);
    p.grain = Some((middle, before.home() * Point::new(0.0, 1.0) - before.home() * Point::ZERO));
    (p.count, p.from) = (2, Some((piece, from)));
    out.changes = vec![change(w, piece, &before, now)];
    out.parts = vec![p];
    Ok(out)
}

/// Where a pleat starts at the waist and where it ends, in the frame of the leg.
fn course(leg: &Leg, x: f64) -> Option<(Point, Point)> {
    let up = kurbo::Line::new((x, -500.0), (x, leg.crotch().y));
    let top = leg.waist.line.iter_segments().flat_map(|s| crate::meet::hits(&s, up)).map(|h| h.on_line).reduce(f64::min)?;
    let share = x / leg.waist.start().x.min(-1.0);
    let low = leg.hem.line.nearest(Point::new(share * 0.8 * leg.hem.end().x, leg.hem_height()))?;
    Some((up.p0.lerp(up.p1, top), low.p))
}

fn pleated(w: &Work<'_>) -> Result<Outcome, TrouserError> {
    let (piece, mut before) = leg(w, 0)?;
    before.cut_darts();
    let count = w.count("count");
    let found = before.darts().pop();
    let lines = count - usize::from(w.on("dart") && found.is_some() && count > 1);
    // On the side of the crease they lie one beside the other, and the dart comes after them.
    let step = w.get("space");
    let beside = w.get("beside");
    // Pleats that are moved off the crease leave a dart that stays a dart where it is.
    if beside < 0.05 || w.on("dart") {
        before.dart_aside(-beside - step * lines as f64).map_err(|_| TrouserError::PleatRoom)?;
    }
    let dart = before.darts().pop().filter(|_| lines < count);
    let (home, given) = (before.home(), before.write());
    let page = Piece { outline: given.outline, inner: given.inner.iter().map(|i| i.line.clone()).collect() };
    let parallel = w.count("hem") == 1;
    let to_side = w.count("way") == 0;
    let kind = pleats::Kind::OneWay { under: if to_side == (home.determinant() < 0.0) { Hand::Right } else { Hand::Left } };
    let mut pleats = vec![];
    for k in 0..lines {
        let (top, low) = course(&before, -beside - step * k as f64).ok_or(TrouserError::PleatRoom)?;
        let deep = if k == 0 { w.get("deep") } else { w.get("next") };
        pleats.push(Pleat::new(home * top, home * low, kind, [deep, if parallel { deep } else { 0.0 }]));
    }
    pleats.extend(dart.map(|d| Pleat::of_dart(home * d.a.midpoint(d.b), kind)));
    pleats.iter_mut().for_each(|p| p.stitched = w.get("stitched"));
    let hold = home * Point::new(before.centre.start().x - 1.0, before.seat());
    let made = lay(&page, &pleats, Some(hold), REACH).map_err(|_| TrouserError::PleatRoom)?;
    let opened: f64 = pleats.iter().map(|p| p.depth[1]).sum();
    let cloth: f64 = made.pleats.iter().map(|p| p.width[0]).sum();
    let waist = before.waist_width();
    let mut out = Outcome::default();
    out.say("Waist before, front", waist, Unit::Cm);
    out.say("Width in the pleats", cloth, Unit::Cm);
    out.say("Upper edge before the pleats are laid", waist + cloth, Unit::Cm);
    out.say("Leg at the hem, front", before.hem_width() + opened, Unit::Cm);
    let mut c = Change { piece, outline: Some(made.outline), ..Change::default() };
    c.segments = made.from.iter().map(|s| given.segments.get(*s).copied().flatten()).collect();
    let inner = |i: crate::spread::SpreadLine| given.inner.get(i.from).map(|o| Inner { line: i.line, from: o.from, divided: i.divided || o.divided });
    c.inner = Some(made.inner.into_iter().filter_map(inner).collect());
    c.moved = made.parts.iter().map(|(l, by)| (l.turned(*by), *by)).collect();
    for p in made.pleats {
        c.lines.extend(p.marks.into_iter().map(|(mark, line)| match mark {
            pleats::Mark::Stitch => Drawn { line, name: "Steppnaht", look: Look::Help },
            _ => Drawn { line, name: "Falte", look: Look::Fold },
        }));
        c.lines.extend(p.arrows.into_iter().map(|line| Drawn { line, name: "Faltenrichtung", look: Look::Arrow }));
        c.notches.extend(p.notches);
    }
    out.changes = vec![c];
    if beside < 0.05 {
        out.notes.push("The new crease and the grain lie in the middle of the opened width at the crease");
    }
    out.notes.push("Lay the pleats before you cut the upper edge");
    Ok(out)
}
