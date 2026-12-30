//! Darts taken out of a piece or led on to a pocket, and yokes that lie loose on it.

use super::{MOVES, PIECES, YOKES};
use crate::book::{Ask, Field, Kind, Outcome, Pick, Unit, Work};

pub(super) mod aside;
mod blade;
mod bowed;
mod drawn;
mod flat;
mod pocket;

const BUST: &[(&str, &str)] = &[("gone", "Goes Away"), ("smaller", "Gets Smaller")];
const BESIDE: &[(&str, &str)] = &[("third", "A Third of the Width"), ("half", "Half the Width"), ("centre", "The Centre")];
const BELOW: &[(&str, &str)] = &[("whole", "Stays Whole"), ("cut", "Ends at the Yoke")];
const BEGINS: &[(&str, &str)] = &[("centre", "At the Centre"), ("neck", "At the Neck")];

pub(super) fn kinds() -> Vec<Kind> {
    let kind = |(key, label), chapter, about, asks, fields| Kind { key, label, chapter, about, asks, fields };
    vec![
        kind(
            ("noBustDart", "Jacket without a Bust Dart"),
            MOVES,
            "The bust dart of a loose jacket goes to the armhole, the shoulder and the hem; the back is opened to match.",
            vec![Ask::one(Pick::Edge, "Bust dart at the shoulder of the front"), Ask::maybe(Pick::Piece, "Back")],
            vec![
                Field::cm("arm", "Open at the Armhole", 1.5, 0.0, 4.0),
                Field::choice("dart", "Bust Dart", BUST),
                Field::cm("stay", "Stays in the Shoulder as Width", 0.5, 0.0, 1.5).with("dart", 0),
                Field::cm("hem", "Open at the Hem", 1.0, 0.0, 10.0).with("dart", 1),
                Field::number("side", "Of the Hem Taken Off at the Side Again", Unit::Percent, 60.0, 0.0, 100.0),
                Field::cm("blade", "Open the Back over the Shoulder Blades by", 1.25, 0.0, 4.0),
            ],
        ),
        kind(
            ("noBladeDart", "Back without a Shoulder Dart"),
            MOVES,
            "The shoulder dart goes into a curved centre seam and into a shoulder that is eased in; the rest is taken off at the armhole.",
            vec![Ask::one(Pick::Edge, "Dart at the shoulder of the back"), Ask::maybe(Pick::Seam, "Shoulder of the front")],
            vec![
                Field::cm("centre", "At the Centre Back", 0.6, 0.0, 1.5),
                Field::cm("ease", "Eased in at the Shoulder, or Its Width", 1.0, 0.0, 3.0),
            ],
        ),
        kind(
            ("pocketDart", "Waist Dart Down to the Pocket"),
            MOVES,
            "The bust dart goes into the waist dart, which ends in the pocket slit; below the pocket there is no dart any more.",
            vec![Ask::one(Pick::Edge, "Bust dart at the shoulder of the front")],
            vec![
                Field::cm("depth", "Pocket below the Waist by", 6.0, 2.0, 14.0),
                Field::cm("fall", "Pocket Lower at the Side by", 3.0, -5.0, 8.0),
                Field::cm("short", "Dart Ends before the Bust by", 1.5, 0.0, 6.0),
            ],
        ),
        kind(
            ("diamondDart", "Diamond Dart at the Waist"),
            MOVES,
            "A dart with two tips is drawn at the waist, upright beside the centre.",
            vec![Ask::one(Pick::Piece, "Front or back"), Ask::maybe(Pick::Edge, "Waist at the side seam")],
            vec![
                Field::choice("place", "From the Centre", BESIDE),
                Field::cm("more", "And This Much Farther", 2.0, -20.0, 40.0),
                Field::cm("wide", "Width", 2.0, 0.3, 6.0),
                Field::cm("up", "Upward", 15.0, 3.0, 30.0),
                Field::cm("down", "Downward", 15.0, 3.0, 30.0),
            ],
        ),
        kind(
            ("bowedSeam", "Bow the Seam of the Back"),
            PIECES,
            "The seam between back and side piece runs in a bow over the back; the side piece gets the rest and is turned until both seams are equally long.",
            vec![Ask::one(Pick::Seam, "Seam of the back, at the waist"), Ask::one(Pick::Seam, "Seam of the side piece")],
            vec![
                Field::cm("inward", "Farther In at the Waist by", 3.5, 0.5, 15.0),
                Field::cm("atHem", "Farther In at the Hem by", 3.5, 0.5, 15.0),
                Field::cm("bow", "Bow above the Waist", 2.5, 0.0, 6.0),
                Field::cm("bowUp", "Deepest above the Middle by", 2.0, 0.0, 8.0),
                Field::cm("flare", "Side Piece Wider at the Hem by", 0.8, 0.0, 5.0),
            ],
        ),
        kind(
            ("looseYoke", "Loose or Pointed Yoke"),
            YOKES,
            "A yoke straight or bowed to the armhole: as a second layer that is only sewn in above, while the piece stays whole, or cut off.",
            vec![Ask::one(Pick::Piece, "Front or back"), Ask::maybe(Pick::Line, "Lower edge of the yoke, if you have drawn it")],
            vec![
                Field::choice("begin", "Lower Edge Begins", BEGINS),
                Field::cm("deep", "Depth at the Centre", 15.0, 3.0, 45.0).with("begin", 0),
                Field::cm("bow", "Bowed Up by", 1.0, -6.0, 6.0).with("begin", 0),
                Field::cm("beside", "At the Neck, beside the Centre by", 6.0, 1.0, 12.0).with("begin", 1),
                Field::cm("down", "Straight Down by", 12.5, 2.0, 40.0).with("begin", 1),
                Field::cm("over", "At the Armhole, above the Notch by", 2.0, -6.0, 14.0),
                Field::cm("lower", "Take Off the Yoke at the End of the Shoulder", 0.0, 0.0, 3.0),
                Field::cm("higher", "Take Off the Yoke below at the Armhole", 0.0, 0.0, 3.0),
                Field::tick("fold", "Centre on the Fold", true).with("begin", 0),
                Field::choice("below", "The Piece below", BELOW),
            ],
        ),
    ]
}

/// What a function of this file makes; none for one that is not here.
pub(super) fn run(w: &Work<'_>) -> Option<Result<Outcome, String>> {
    Some(match w.kind.key {
        "noBustDart" => flat::without(w),
        "noBladeDart" => blade::without(w),
        "pocketDart" => pocket::down(w),
        "diamondDart" => drawn::diamond(w),
        "looseYoke" => drawn::yoke(w),
        "bowedSeam" => bowed::seam(w),
        _ => return None,
    })
}
