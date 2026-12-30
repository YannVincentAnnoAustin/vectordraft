//! One front with more room, and a buttoned strip set into the front.

use kurbo::{Point, Vec2};

use super::{FIGURE, FRONT, Field, Kind, Look, NARROW, Outcome, Part, Res, Run, SEAMS, Work};
use super::{at_crease, change, clipped, closed, cm, drawn, fold, kind, leg, on_leg, said, strip, whole_leg};
use crate::book::Change;
use crate::book::details::draw::{button, spaced};
use crate::lay_on::run::pulled;

const DOWN: Vec2 = Vec2::new(0.0, 1.0);

pub(super) fn kinds() -> Vec<Kind> {
    vec![
        kind(
            FIGURE,
            "roomierFront",
            "One Front with More Room",
            "The front of one leg gets more room at the centre and the crotch, and the front of the other leg stays as it is.",
            vec![FRONT],
            vec![
                Field::cm("atWaist", "More at the Waist", 0.5, 0.0, 3.0),
                Field::cm("atHip", "More at the Hip", 1.0, 0.0, 4.0),
                Field::cm("atCrotch", "More at the Crotch", 1.5, 0.0, 5.0),
            ],
        ),
        kind(
            SEAMS,
            "buttonStrip",
            "Buttoned Strip in the Front",
            "Beside the crease a narrow opening is cut from the waist down, and a strip with buttons is set in, which also takes in the dart.",
            vec![FRONT],
            vec![
                Field::cm("wide", "Width of the Strip", 3.0, 1.5, 6.0),
                Field::cm("deep", "Length of the Strip", 14.4, 5.0, 24.0),
                Field::cm("beside", "Beside the Crease", 0.4, 0.0, 6.0),
                Field::count("buttons", "Buttons", 3.0, 0.0, 8.0),
            ],
        ),
    ]
}

pub(super) fn roomier(w: &Work<'_>) -> Res<Outcome> {
    let (piece, before) = leg(w, 0).map_err(said)?;
    let mut more = before.clone();
    let (at_waist, at_hip, at_crotch) = (w.get("atWaist"), w.get("atHip"), w.get("atCrotch"));
    if at_waist + at_hip + at_crotch < 0.05 {
        return Err("Say how much room there is to be".into());
    }
    let (top, seat, tip) = (before.centre.start().y, before.seat(), before.crotch());
    let low = before.knee().unwrap_or(0.5 * (tip.y + before.hem_height()));
    let share = |y: f64, from: f64, to: f64| ((y - from) / (to - from).max(1e-6)).clamp(0.0, 1.0);
    let centre = |p: Point| {
        let x =
            if p.y < seat { at_waist + (at_hip - at_waist) * share(p.y, top, seat) } else { at_hip + (at_crotch - at_hip) * share(p.y, seat, tip.y) };
        Vec2::new(x, 0.0)
    };
    // The inner seam runs into the old one at the knee, and it stays as long: the back is sewn to it.
    let at_knee = before.inseam.at_height(low).ok_or(NARROW)?;
    let (upper, lower) = before.inseam.split(&at_knee);
    let inner = |p: Point| Vec2::new(at_crotch * (1.0 - share(p.y, tip.y, low)).powi(2), 0.0);
    let upper = upper.bent_by(inner).back().with_length(upper.length()).ok_or(NARROW)?.back();
    more.centre = before.centre.bent_by(centre);
    more.centre.line = pulled(&more.centre.line, upper.start() - more.centre.end());
    more.inseam = upper.then(lower);
    let mut waist = more.parts_of_waist();
    let end = more.centre.start();
    if let Some(last) = waist.seams.last_mut() {
        *last = last.fitted(last.start(), end);
    }
    let legs = more.dart_legs();
    more.waist = waist.edge(legs);
    more.fit_lines();
    if crate::shape::crosses_itself(&more.outline()) {
        return Err(NARROW.into());
    }
    let mut part = whole_leg(piece, &more, "Vorderhose links, weiter", 1);
    let old = before.centre.clone().then(before.inseam.split(&at_knee).0);
    part.lines.extend(on_leg(&before, [drawn(old.line, "Kante der anderen Vorderhose", Look::Help)]));
    let mut out = Outcome { parts: vec![part], ..Outcome::default() };
    cm(&mut out, "Inner seam before", before.inseam.length());
    cm(&mut out, "Inner seam of the roomier front", more.inseam.length());
    cm(&mut out, "Centre seam before", before.centre.length());
    cm(&mut out, "Centre seam of the roomier front", more.centre.length());
    cm(&mut out, "Waist added", waist.length() - before.waist_width());
    out.notes.push("Cut both fronts by the roomier one and trim one of them back to the dashed line");
    out.notes.push("Cut the front that was clicked only once then");
    Ok(out)
}

pub(super) fn buttons(w: &Work<'_>) -> Res<Outcome> {
    let (piece, mut front) = leg(w, 0).map_err(said)?;
    let before = front.clone();
    let whole = front.waist_width();
    let (wide, deep, beside) = (w.get("wide"), w.get("deep"), w.get("beside"));
    let ([left, right], dart) = at_crease(&mut front, 3.0)?;
    // With a dart there, the opening is wider at the waist by that dart.
    let (left, right) = if dart.is_some() || beside < 0.01 {
        (left, right)
    } else {
        let long = left.length();
        let (a, b) = left.split_along(long - beside);
        (a, b.then(right))
    };
    let long = left.length();
    if long < wide + 1.0 {
        return Err(NARROW.into());
    }
    if dart.is_some_and(|d| d.tip.distance(d.b) > deep) {
        return Err("The strip must be longer than the dart".into());
    }
    let left = left.split_along(long - wide).0;
    let (p, q) = (left.end(), right.start());
    let foot = |from: Point, x: f64| {
        let over = x - from.x;
        (over.abs() < 0.5 * deep).then(|| Point::new(x, from.y + (deep * deep - over * over).sqrt()))
    };
    let (low_p, low_q) = (foot(p, -beside - wide).ok_or(NARROW)?, foot(q, -beside).ok_or(NARROW)?);
    let edges = [Run::straight([p, low_p], None), Run::straight([low_q, q], None)];
    let long = edges.iter().map(Run::length).fold(0.0, f64::max);
    let sewn = closed(&left) + wide + closed(&right);
    let [down, up] = edges;
    front.waist = left.then(down).then(Run::straight([low_p, low_q], None)).then(up).then(right);
    clipped(&mut front);
    if crate::shape::crosses_itself(&front.outline()) {
        return Err(NARROW.into());
    }
    let mut set_in = strip("Knopfleiste", 2.0 * wide, deep, 2, DOWN);
    set_in.lines.push(fold(Point::new(wide, 0.0), Point::new(wide, deep)));
    let places = spaced(0.5 * wide, deep - 0.8 * wide, w.count("buttons"));
    set_in.lines.extend(places.iter().flat_map(|y| button(Point::new(0.5 * wide, *y), DOWN)));
    let under: Part = strip("Untertritt Knopfleiste", wide, deep, 2, DOWN);
    let mut c: Change = change(w, piece, &before, front);
    c.notches = [low_p, low_q].map(|p| before.home() * p).to_vec();
    let mut out = Outcome { changes: vec![c], parts: vec![set_in, under], ..Outcome::default() };
    cm(&mut out, "Waist before, front", whole);
    cm(&mut out, "Waist with the strip in place", sewn);
    cm(&mut out, "Edge of the opening", long);
    cm(&mut out, "Length of the strip", deep);
    out.notes.push("Sew the buttons on through all layers: the trousers open with a zip in the side seam");
    Ok(out)
}
