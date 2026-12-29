//! A cuff whose upper edge goes on as two ties.

use kurbo::{Point, Vec2};

use super::CHAPTER;
use crate::book::arms::fitting::HEM;
use crate::book::arms::fitting::read::{Res, drawn, finished, on, whole};
use crate::book::arms::swapped;
use crate::book::{Ask, Field, Kind, Look, Outcome, Part, Pick, Unit, Work};
use crate::lay_on::run::{long, straight};
use crate::shape::Line;

pub const KEY: &str = "tieCuff";

pub fn kind() -> Kind {
    Kind {
        key: KEY,
        label: "Cuff with Ties",
        chapter: CHAPTER,
        about: "The upper edge of the cuff goes on at both ends as a band to tie; the sleeve is gathered into it.",
        asks: vec![Ask::maybe(Pick::Seam, HEM)],
        fields: vec![
            Field::cm("tieCuffLong", "Length of the Cuff", 20.0, 12.0, 50.0),
            Field::cm("tieCuffHigh", "Height of the Cuff", 6.0, 3.0, 15.0),
            Field::cm("tie", "Ties Longer than the Cuff, at Each End", 14.0, 3.0, 80.0),
            Field::cm("tieWide", "Width of the Ties", 2.5, 1.0, 10.0),
            Field::cm("tieSlant", "Ends of the Ties Slanted by", 1.5, 0.0, 8.0),
            Field::cm("inTop", "Cuff in at the Top, Each End", 1.0, 0.0, 5.0),
            Field::cm("inLow", "Cuff in at the Bottom, Each End", 1.8, 0.0, 6.0),
            Field::cm("loose", "Ties Are Loose from the Middle on by", 6.0, 1.0, 24.0),
            Field::cm("tieSlit", "Length of the Slit in the Sleeve", 12.0, 0.0, 25.0),
            swapped(),
        ],
    }
}

/// A band around the middle, with these half widths above and below.
fn band(top: f64, low: f64, from: f64, to: f64) -> Line {
    Line::polygon([(-top, from), (top, from), (low, to), (-low, to)])
}

fn put(name: &str, outline: Line, count: usize, notches: Vec<Point>) -> Part {
    let mut part = Part::new(name, outline);
    part.notches = notches;
    part.count = count;
    part.grain = Some((crate::book::clicks::within(&part.outline), Vec2::new(1.0, 0.0)));
    part
}

pub fn run(w: &Work<'_>) -> Res<Outcome> {
    let half = 0.5 * w.get("tieCuffLong");
    let (high, tie, wide, slant) = (w.get("tieCuffHigh"), w.get("tie"), w.get("tieWide"), w.get("tieSlant"));
    let (top, low, loose) = (half - w.get("inTop"), half - w.get("inLow"), w.get("loose"));
    if wide > high - 1.0 {
        return Err("The ties must be narrower than the cuff".into());
    }
    if loose > top - 0.5 {
        return Err("The ties must come loose before the end of the cuff: make that distance smaller".into());
    }
    // How wide half the cuff is at the lower edge of the ties.
    let between = top + (low - top) * wide / high;
    let far = half + tie;
    let mark = |x: f64, y: f64| [Point::new(-x, y), Point::new(x, y)];
    let both = |a: [Point; 2], b: [Point; 2]| a.into_iter().chain(b).collect::<Vec<_>>();
    let mut out = Outcome::default();
    let mut ties = put("Bindeband", band(far, far - slant, 0.0, wide), 2, both(mark(loose, 0.0), mark(loose, wide)));
    ties.lines = [-top, top]
        .into_iter()
        .zip([-between, between])
        .map(|(a, b)| drawn(Line::polyline([(a, 0.0), (b, wide)]), "Manschettenende", Look::Help))
        .collect();
    out.parts.push(ties);
    out.parts.push(put("Manschette oben", band(top, between, 0.0, wide), 2, both(mark(loose, 0.0), mark(loose, wide))));
    out.parts.push(put("Manschette unten", band(between, low, wide, high), 4, mark(loose, wide).to_vec()));
    let under = Line::polygon([(loose, 0.0), (far, 0.0), (far - slant, wide), (loose, wide)]);
    out.parts.push(put("Bindeband Unterseite", under, 4, vec![]));
    out.say("Upper edge of the cuff", 2.0 * top, Unit::Cm);
    out.say("Seam in the cuff, below the ties", 2.0 * between, Unit::Cm);
    out.say("A tie is loose for", far - loose, Unit::Cm);
    if w.taken(0).is_some() {
        let mut arm = whole(w, 0, &mut out)?;
        let hem = arm.now.hem.clone();
        let wide = long(&hem);
        if wide < 2.0 * top {
            return Err("The hem is narrower than the cuff: make the cuff shorter".into());
        }
        out.say("Hem of the sleeve", wide, Unit::Cm);
        out.say("Gather the hem by", wide - 2.0 * top, Unit::Cm);
        let slit = w.get("tieSlit");
        let foot = on(&hem, wide / 3.0)?;
        let mut change = finished(&mut arm)?;
        if slit > 0.0 {
            let up = arm.up();
            if !crate::shape::inside(&arm.now.outline().to_path(), foot + up * (slit + 1.0)) {
                return Err("The slit is too long for this sleeve".into());
            }
            change.lines.push(drawn(straight(foot, foot + up * slit), "Schlitz", Look::Cut));
        }
        out.changes.push(change);
        out.notes.push("Shorten the sleeve by a third of the height of the cuff, and bind the slit with bias tape");
    }
    out.notes.push("Sew each tie end to its underside from the notch on; between the notches the band is part of the cuff");
    Ok(out)
}
