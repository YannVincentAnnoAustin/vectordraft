//! Lapels that [`crate::collar`] does not have, and more shapes for the ones it has.

use crate::book::{Entry, Field, Kind, Outcome, Unit, Work};

mod applied;
mod double;
mod drawn;
mod edges;
mod mock;
mod whole;

pub(super) fn kinds() -> Vec<Kind> {
    [double::kinds(), edges::kinds(), applied::kinds(), mock::kinds()].into_iter().flatten().collect()
}

/// What a function of this file makes; none for one that is not here.
pub(super) fn run(w: &Work<'_>) -> Option<Result<Outcome, String>> {
    Some(match w.kind.key {
        "lapel" if w.count(CUT) > 0 => whole::lapel(w),
        "doubleLapel" if w.count("style") == 1 => double::tucked(w),
        "doubleLapel" => double::two(w),
        "standingLapel" => edges::standing(w),
        "openFlap" => edges::flap(w),
        "notchedEdge" => edges::notched(w),
        "appliedLapel" => applied::run(w),
        "mockLapel" => mock::run(w),
        _ => return None,
    })
}

const CHAPTER: &str = "Collars with Lapels";
const CUT: &str = "cut";

const CUTS: &[(&str, &str)] = &[
    ("plain", "Simple"),
    ("womenLong", "Women, Long and Falling"),
    ("womenShort", "Women, Short and Broad"),
    ("womenPeaked", "Women, Pointing Up"),
    ("menTwo", "Men, Two Buttons"),
    ("menThree", "Men, Three Buttons"),
    ("menPeaked", "Men, Double-Breasted, Pointing Up"),
    ("large", "Large Collar, Worn Up or Down"),
    ("shirt", "Shirt with a Short Lapel"),
];

/// The fields that every lapel drawn by its measures has; `gorge` and the ones beside it are asked for elsewhere.
fn drawn_fields() -> [Field; 7] {
    [
        Field::cm("down", "Width Measured Below the Collar's Seam", 4.0, 0.0, 20.0),
        Field::cm("rise", "Lapel's Corner Points Up by", 0.0, 0.0, 15.0),
        Field::number("angle", "Angle Between Lapel and Collar", Unit::Degrees, 50.0, 0.0, 120.0),
        Field::cm("bow", "Curve of the Lapel's Edge", 1.0, 0.0, 4.0),
        Field::cm("soft", "Round the Corner of the Neck by", 0.0, 0.0, 8.0),
        Field::cm("shorter", "Collar's Seam Shorter than the Neck by", 0.0, 0.0, 2.0),
        Field::cm("lowerBack", "Lower the Neck Behind by", 0.5, 0.0, 20.0),
    ]
}

/// `kind` with the choice of shapes this file has for it. The first one leaves it as it is.
pub(super) fn with_cuts(mut kind: Kind) -> Kind {
    let mut set: Vec<(&str, &'static [f64])> = vec![];
    let (all, label) = match kind.key {
        "lapel" => {
            set.extend::<[(&str, &'static [f64]); 14]>([
                ("begin", &[18.0, 34.0, 20.0, 33.0, 34.0, 24.0, 34.0, 31.0, 18.0]),
                ("overlap", &[2.0, 7.0, 2.0, 6.0, 1.3, 1.5, 6.5, 5.8, 1.5]),
                ("wider", &[1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.8, 0.0]),
                ("fall", &[4.0, 4.0, 4.0, 4.0, 3.8, 3.8, 3.8, 7.0, 5.0]),
                ("spring", &[0.5, 0.0, 0.8, 0.8, -0.1, 0.2, 0.0, -3.0, -0.5]),
                ("width", &[7.0, 6.0, 10.0, 8.0, 8.5, 8.0, 10.0, 12.7, 4.5]),
                ("gorge", &[5.0, 6.0, 5.5, 9.0, 5.5, 5.5, 6.5, 10.7, 8.9]),
                ("notch", &[3.5, 2.5, 4.5, 4.5, 4.0, 3.8, 5.0, 9.3, 3.5]),
                ("front", &[3.5, 3.0, 4.0, 4.5, 3.7, 3.5, 4.5, 8.5, 6.0]),
                ("facingWidth", &[7.0, 8.0, 7.0, 7.0, 7.0, 7.0, 9.0, 9.0, 4.5]),
                ("facingShoulder", &[3.0, 3.0, 3.0, 2.0, 3.0, 3.0, 3.0, 3.0, 3.0]),
                ("stand", &[2.0; 9]),
                ("roll", &[0.5, 0.3, 0.3, 0.3, 0.5, 0.5, 0.5, 0.5, 0.3]),
                ("round", &[0.0; 9]),
            ]);
            // What the other shapes are drawn from is asked after the lapel's width.
            let [down, rise, angle, bow, soft, shorter, lower] = drawn_fields();
            let more = [
                down.starting(CUT, &[4.0, 4.0, 4.0, 3.0, 4.5, 4.5, 4.5, 3.3, 3.1]),
                rise.starting(CUT, &[0.0, 0.0, 0.0, 3.0, 0.0, 0.0, 3.0, 0.3, 0.0]),
                angle.starting(CUT, &[50.0, 50.0, 50.0, 25.0, 62.0, 66.0, 10.0, 32.0, 40.0]),
                bow.starting(CUT, &[1.0, 1.0, 1.0, 1.0, 0.5, 0.5, 0.8, 0.8, 0.0]),
                soft.starting(CUT, &[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 4.0, 4.0]),
                shorter.starting(CUT, &[0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 0.0, 0.0]),
                lower.starting(CUT, &[0.5, 0.5, 0.0, 0.5, 0.0, 0.0, 0.0, 0.5, 0.0]),
            ];
            let at = kind.fields.iter().position(|f| f.key == "gorge").map_or(0, |i| i + 1);
            kind.fields.splice(at..at, more.map(|f| f.with(CUT, Field::NOT_FIRST)));
            // Here the corner points up when it is raised.
            kind.fields.iter_mut().filter(|f| f.key == "peaked").for_each(|f| f.with = Some((CUT, 0)));
            (CUTS, "Shape")
        }
        "wideLapel" => {
            set.extend::<[(&str, &'static [f64]); 14]>([
                ("begin", &[26.0, 30.0]),
                ("overlap", &[6.0, 10.0]),
                ("hollow", &[0.5, 0.0]),
                ("stand", &[2.0, 2.5]),
                ("fall", &[7.0, 9.0]),
                ("wide", &[8.0, 10.0]),
                ("lap", &[0.7, -0.7]),
                ("gorge", &[10.0, 6.0]),
                ("width", &[11.5, 11.3]),
                ("down", &[4.0, 0.0]),
                ("notch", &[5.0, 2.0]),
                ("front", &[5.0, 2.0]),
                ("angle", &[50.0, 15.0]),
                ("lowerBack", &[0.5, 0.5]),
            ]);
            (WIDE, "Shape")
        }
        "hollowLapel" => {
            set.extend::<[(&str, &'static [f64]); 14]>([
                ("begin", &[24.0, 38.0]),
                ("wider", &[1.5, 2.0]),
                ("lowerBack", &[0.7, 1.0]),
                ("fall", &[8.0, 6.0]),
                ("wide", &[9.0, 8.0]),
                ("width", &[9.0, 8.0]),
                ("notch", &[4.0, 5.0]),
                ("front", &[7.0, 5.0]),
                ("gorge", &[14.0, 14.0]),
                ("down", &[3.0, 1.5]),
                ("hollow", &[2.5, 1.0]),
                ("stand", &[2.0, 2.0]),
                ("lap", &[0.7, 0.7]),
                ("overlap", &[2.0, 2.0]),
            ]);
            (HOLLOW, "Shape")
        }
        _ => return kind,
    };
    for (key, starts) in set {
        kind.fields.iter_mut().filter(|f| f.key == key).for_each(|f| f.starts = Some((CUT, starts)));
    }
    kind.fields.insert(0, Field::choice(CUT, label, all));
    kind
}

const WIDE: &[(&str, &str)] = &[("usual", "Usual"), ("wrap", "Wrapped Far Over")];
const HOLLOW: &[(&str, &str)] = &[("usual", "Usual"), ("low", "Low, Narrower Lapel")];

/// `f` for the lower of two layers: another key, name and start value.
fn below(f: Field, key: &'static str, label: &'static str, start: f64) -> Field {
    let entry = match f.entry {
        Entry::Number { unit, least, most, .. } => Entry::Number { unit, start, least, most },
        other => other,
    };
    Field { key, label, entry, ..f }
}
