//! A narrow cuff for the leg: elastic over a part of it, a tab and press studs that make it narrower.

use kurbo::{Point, Vec2};

use super::super::tube::{Tube, halved};
use super::super::{BACK, FRONT};
use super::CHAPTER;
use crate::book::darts::shared::{Res, replaced_segments};
use crate::book::details::draw::{cut, drawn, drill, fold, rect};
use crate::book::{Change, Field, Kind, Look, Outcome, Part, Unit, Work};
use crate::lay_on::run::{close, end, long, straight};
use crate::shape::{Line, backwards};

pub const KEY: &str = "tabCuff";

/// The stud of the tab is this far from its end (cm).
const STUD: f64 = 1.5;

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Leg Cuff with Elastic and Tab",
        chapter: CHAPTER,
        about: "A narrow cuff as long as the hem, with elastic at the inner leg, and a tab with press studs to close it tighter.",
        asks: vec![FRONT, BACK],
        fields: vec![
            Field::cm("cuffHigh", "Height of the Cuff", 3.0, 1.5, 10.0),
            Field::tick("shorter", "Shorten the Legs by It", true),
            Field::cm("elastic", "Elastic Reaches onto the Back by", 7.0, 0.0, 25.0),
            Field::count("studs", "Press Studs on the Cuff", 3.0, 1.0, 6.0),
            Field::cm("studApart", "Distance between the Studs", 4.0, 1.5, 10.0),
        ],
    }
}

/// The leg without the lowest `high` of both its seams, and its new hem.
fn shortened(t: &Tube<'_>, high: f64) -> Res<(Change, f64)> {
    let above = |l: &Line| halved(l, long(l) - high).map(|h| h[0].clone()).map_err(|_| "The leg is too short for this cuff".to_owned());
    let (side, inseam) = (above(&t.side)?, above(&t.inseam)?);
    let hem = straight(end(&inseam), end(&side));
    let made = t.page(&close(&[&t.top, &inseam, &hem, &backwards(&side)]));
    let old = &t.base.given.piece.outline;
    let outline = if (made.signed_area() > 0.0) == (old.signed_area() > 0.0) { made } else { backwards(&made) };
    let change = Change {
        piece: t.piece,
        segments: replaced_segments(&outline, old),
        inner: Some(t.base.inner(&outline)),
        outline: Some(outline),
        ..Change::default()
    };
    Ok((change, long(&hem)))
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let (front, back) = (Tube::of(w, 0)?, Tube::of(w, 1)?);
    if front.piece == back.piece {
        return Err("Front and back must be two pieces".into());
    }
    let high = w.get("cuffHigh");
    let mut out = Outcome::default();
    let mut hems = [long(&front.hem), long(&back.hem)];
    if w.on("shorter") {
        for (t, hem) in [&front, &back].into_iter().zip(&mut hems) {
            let (change, now) = shortened(t, high)?;
            *hem = now;
            out.changes.push(change);
        }
    }
    let [f, b] = hems;
    let (whole, half, elastic) = (f + b, 0.5 * f, w.get("elastic"));
    let studs: Vec<f64> = (1..=w.count("studs")).map(|k| whole + STUD - w.get("studApart") * k as f64).collect();
    if elastic > b - 1.0 || studs.last().is_none_or(|x| *x < f + elastic + 0.5) {
        return Err("The studs would lie on the elastic: make it shorter, or take fewer studs".into());
    }
    let p = Point::new;
    let along = Vec2::new(1.0, 0.0);
    let line = |x: f64, name, look| drawn(Line::polyline([p(x, 0.0), p(x, high)]), name, look);
    let mut cuff = Part::new("Beinbündchen", rect(whole, 2.0 * high));
    cuff.lines = vec![
        fold(p(0.0, high), p(whole, high)),
        line(half, "Gummiband", Look::Help),
        line(f, "Innenbeinnaht", Look::Plain),
        line(f + elastic, "Gummiband", Look::Help),
        drawn(Line::polyline([p(half, 0.5 * high), p(f + elastic, 0.5 * high)]), "Gummiband", Look::Arrow),
    ];
    cuff.lines.extend(studs.iter().flat_map(|x| drill(p(*x, 0.5 * high), 0.9, "Druckknopf")));
    cuff.notches = vec![p(half, 0.0), p(f, 0.0), p(f + elastic, 0.0)];
    let mut tab = Part::new("Riegel", rect(half, 2.0 * high));
    tab.lines = vec![fold(p(0.0, high), p(half, high))];
    tab.lines.extend(drill(p(STUD, 0.5 * high), 0.9, "Druckknopf"));
    let at = front.to.inverse() * Point::ZERO;
    let put = |part: Part, x: f64| cut(part, 2, along).turned(kurbo::Affine::translate((at.x + x, at.y + 8.0)));
    out.parts = vec![put(cuff, 0.0), put(tab, whole + 4.0)];
    out.say("Hem of the front", f, Unit::Cm);
    out.say("Hem of the back", b, Unit::Cm);
    out.say("Length of the cuff", whole, Unit::Cm);
    out.say("Length of the part with elastic", half + elastic, Unit::Cm);
    out.say("Length of the tab", half, Unit::Cm);
    out.notes.push("The cuff begins at the side seam with the front; sew the tab into it where the elastic begins");
    Ok(out)
}
