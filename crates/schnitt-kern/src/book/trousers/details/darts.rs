//! Pockets that run across the darts of the back.

use kurbo::{Point, Vec2};

use super::{BACK, Drawn, Field, Kind, Look, NARROW, Outcome, POCKETS, Part, Res, Work, cm, drawn, fold, kind, leg, line, on_leg, said};
use crate::book::Change;
use crate::book::details::draw::{cut, on_piece, rect, rounded};
use crate::shape::Line;
use crate::trousers::run::unit;
use crate::trousers::strip::closings;

const UPRIGHT: Vec2 = Vec2::new(0.0, 1.0);

pub(super) fn kinds() -> Vec<Kind> {
    let both = |on| Field::tick("both", "On Both Sides", on);
    vec![
        kind(
            POCKETS,
            "dartPocket",
            "Welt Pocket Across the Darts",
            "A pocket with two narrow welts lies straight across the back once the darts are sewn, with its welts, facing and bag.",
            vec![BACK],
            vec![
                Field::cm("deep", "Below the Waist", 6.0, 2.0, 16.0),
                Field::cm("opening", "Opening", 12.0, 5.0, 20.0),
                Field::cm("aside", "Moved Towards the Side by", 0.0, -8.0, 8.0),
                Field::cm("welt", "Width of Each Welt", 0.5, 0.3, 2.0),
                Field::cm("facing", "Height of the Facing", 3.5, 1.5, 8.0),
                Field::cm("bag", "Depth of the Bag", 12.5, 5.0, 25.0),
                Field::cm("round", "Round Corners of the Bag", 2.5, 0.0, 5.0),
                both(true),
            ],
        ),
        kind(
            POCKETS,
            "bentWelt",
            "Bent Welt Pocket at the Point of a Dart",
            "The opening starts at the point of the dart and bends there, so that it is straight once the dart is sewn.",
            vec![BACK],
            vec![
                Field::count("dart", "Dart, Counted from the Centre", 1.0, 1.0, 4.0),
                Field::cm("opening", "Opening", 14.0, 6.0, 20.0),
                Field::cm("welt", "Width of the Welt", 3.0, 1.0, 6.0),
                Field::cm("notch", "Depth of the Notch in the Welt", 1.0, 0.0, 2.5),
                Field::cm("bag", "Depth of the Bag Below the Welt", 12.0, 5.0, 25.0),
                Field::cm("round", "Round Corners of the Bag", 3.0, 0.0, 6.0),
                both(false),
            ],
        ),
    ]
}

/// A bag of a pocket: a rectangle with its lower corners rounded off.
pub(super) fn bag(name: &str, wide: f64, high: f64, round: f64, count: usize) -> Res<Part> {
    let line = rect(wide, high);
    let from = vec![None; line.segments()];
    let line = if round > 0.05 { rounded((line, from), &[Point::new(0.0, high), Point::new(wide, high)], round)?.0 } else { line };
    Ok(cut(Part::new(name, line), count, UPRIGHT))
}

pub(super) fn closed(w: &Work<'_>) -> Res<Outcome> {
    let (piece, mut back) = leg(w, 0).map_err(said)?;
    let waist = back.parts_of_waist();
    if waist.darts.is_empty() {
        return Err(crate::trousers::TrouserError::NoDart.to_string());
    }
    let (deep, opening) = (w.get("deep"), w.get("opening"));
    let by = closings(&waist.darts);
    // The closed darts, as lines from the waist to their points.
    let sewn: Vec<[Point; 2]> = waist.darts.iter().zip(&by).map(|(d, m)| [*m * d.a, *m * d.tip]).collect();
    let (Some(first), Some(last)) = (sewn.first(), sewn.last()) else { return Err(NARROW.into()) };
    let middle = first[0].midpoint(last[0]);
    let tops: Vec<Point> = waist.seams.iter().zip(&by).flat_map(|(r, m)| [*m * r.start(), *m * r.end()]).collect();
    let (Some(from), Some(to)) = (tops.first(), tops.last()) else { return Err(NARROW.into()) };
    // Level with the waist where the pocket is.
    let along = match (sewn.len(), waist.seams.get(sewn.len() / 2), by.get(sewn.len() / 2)) {
        (n, Some(r), Some(m)) if n % 2 == 0 => unit(*m * r.end() - *m * r.start()),
        _ => unit(*to - *from),
    };
    let down = Vec2::new(-along.y, along.x);
    let centre = middle + deep * down - w.get("aside") * along;
    let [a, b] = [-0.5, 0.5].map(|k| centre + k * opening * along);
    let mut cuts = vec![0.0];
    for [top, tip] in &sewn {
        let way = *tip - *top;
        let across = way.cross(along);
        if across.abs() < 1e-6 {
            return Err(NARROW.into());
        }
        let k = (a - *top).cross(along) / across;
        let far = (*top + k * way - a).dot(along);
        if k > 0.97 && far > 0.0 && far < opening {
            return Err("The pocket must lie above the points of the darts".into());
        }
        cuts.push(far.clamp(0.0, opening));
    }
    cuts.push(opening);
    let mut lines: Vec<Drawn> = vec![];
    let mut long = 0.0;
    let outline = back.outline();
    for (ends, m) in cuts.windows(2).zip(&by) {
        let [p, q] = [ends.first(), ends.last()].map(|x| a + x.copied().unwrap_or_default() * along);
        if p.distance(q) < 0.02 {
            continue;
        }
        let part = line([p, q]).turned(m.inverse());
        if !on_piece(&outline, &part) {
            return Err(NARROW.into());
        }
        long += p.distance(q);
        for (end, at) in [(p, a), (q, b)] {
            if end.distance(at) < 1e-6 {
                let bar = line([at - w.get("welt") * down, at + w.get("welt") * down]).turned(m.inverse());
                lines.push(drawn(bar, "Tascheneingriff", Look::Plain));
            }
        }
        lines.push(drawn(part, "Tascheneingriff", Look::Cut));
    }
    let count = if w.on("both") { 2 } else { 1 };
    let welt = w.get("welt");
    let mut strip = cut(Part::new("Paspel Gesäßtasche", rect(opening, 4.0 * welt)), count, UPRIGHT);
    let level = |y: f64| [Point::new(0.0, y), Point::new(opening, y)];
    let [one, two, three] = [1.0, 2.0, 3.0].map(|k| level(k * welt));
    strip.lines = vec![fold(one[0], one[1]), drawn(line(two), "Einschnitt", Look::Cut), fold(three[0], three[1])];
    let facing = w.get("facing");
    let mut under = bag("Taschenbeutel unten Gesäßtasche", opening, w.get("bag"), w.get("round"), count)?;
    if facing > w.get("bag") - w.get("round") - 0.5 {
        return Err("The bag must be deeper than its facing".into());
    }
    under.lines.push(drawn(line(level(facing)), "Ansatz Besatz", Look::Help));
    let changes = vec![Change { piece, lines: on_leg(&back, lines), ..Change::default() }];
    let parts = vec![
        strip,
        cut(Part::new("Besatz Gesäßtasche", rect(opening, facing)), count, UPRIGHT),
        bag("Taschenbeutel oben Gesäßtasche", opening, w.get("bag") - 2.0 * welt, w.get("round"), count)?,
        under,
    ];
    let mut out = Outcome { changes, parts, ..Outcome::default() };
    cm(&mut out, "Opening once the darts are sewn", long);
    cm(&mut out, "Length of the welts", opening);
    out.notes.push("Sew the darts first: below the opening their width lies as a fold");
    Ok(out)
}

pub(super) fn bent(w: &Work<'_>) -> Res<Outcome> {
    let (piece, mut back) = leg(w, 0).map_err(said)?;
    let waist = back.parts_of_waist();
    let nth = w.count("dart").max(1);
    let dart = waist.darts.len().checked_sub(nth).and_then(|i| waist.darts.get(i)).ok_or("This piece has fewer darts")?;
    let (opening, welt, notch) = (w.get("opening"), w.get("welt"), w.get("notch"));
    let tip = dart.tip;
    // The opening runs square to each leg of the dart, and the welt lies half above it and half below.
    let (u, v) = (unit(dart.a - tip), unit(dart.b - tip));
    let (left, right) = (0.5 * opening * Vec2::new(u.y, -u.x), 0.5 * opening * Vec2::new(-v.y, v.x));
    let mid = [tip + left, tip, tip + right];
    let above = |way: Vec2, out: Vec2| [tip + 0.5 * welt * way, tip + out + 0.5 * welt * way];
    let below = 0.5 * welt / (0.5 * (1.0 + u.dot(v))).max(0.1) * 0.5 * (u + v);
    let low = [tip + left - 0.5 * welt * u, tip - below, tip + right - 0.5 * welt * v];
    let (up_left, up_right) = (above(u, left), above(v, right));
    let outline = back.outline();
    let sides = [line([up_left[0], up_left[1], low[0], low[1], low[2], up_right[1], up_right[0]])];
    if sides.iter().any(|l| !on_piece(&outline, l)) {
        return Err(NARROW.into());
    }
    let count = if w.on("both") { 2 } else { 1 };
    let half = 0.5 * opening;
    let shape = if notch > 0.05 {
        if notch > welt - 0.3 {
            return Err("The notch is too deep for this welt".into());
        }
        Line::polygon([(0.0, 0.0), (half - notch, 0.0), (half, notch), (half + notch, 0.0), (opening, 0.0), (opening, welt), (0.0, welt)])
    } else {
        rect(opening, welt)
    };
    let mut out = Outcome::default();
    let [around] = sides;
    let lines = [drawn(around, "Leiste", Look::Plain), drawn(line(mid), "Tascheneingriff", Look::Cut)];
    out.changes = vec![Change { piece, lines: on_leg(&back, lines), ..Change::default() }];
    out.parts = vec![
        cut(Part::new("Leiste Gesäßtasche", shape), count, UPRIGHT),
        bag("Taschenbeutel oben Gesäßtasche", opening, w.get("bag"), w.get("round"), count)?,
        bag("Taschenbeutel unten Gesäßtasche", opening, w.get("bag") + welt, w.get("round"), count)?,
    ];
    cm(&mut out, "Opening once the darts are sewn", mid[0].distance(tip) + tip.distance(mid[2]));
    cm(&mut out, "Length of the welt", opening);
    out.notes.push("Sew the dart first: then the opening is straight. The notch in the welt lets it lie flat over the point");
    Ok(out)
}
