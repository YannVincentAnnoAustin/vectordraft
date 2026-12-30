//! Pleats, tucks and gathers, from [`crate::pleats`].

pub(super) mod common;
mod darts;
mod edges;
mod lines;
mod skirts;

use super::{Ask, Field, Group, Kind, NO_ROOM, Outcome, Pick, Unit, Work};

pub(super) fn group() -> Group {
    let mut kinds = lines::kinds();
    kinds.extend(edges::kinds());
    kinds.extend(darts::kinds());
    kinds.extend(skirts::kinds());
    Group { key: "pleats", label: "Pleats, Tucks and Gathers", kinds, run }
}

const PLEATS: &str = "Pleats";
const TUCKS: &str = "Tucks and Gathers";
const DARTS: &str = "Darts into Pleats";
const SKIRTS: &str = "Pleated Skirts";

/// The ways a pleat is laid, in the order the choice has them.
const WAYS: &[(&str, &str)] = &[("oneWay", "One-Way Pleat"), ("inverted", "Inverted Pleat"), ("box", "Box Pleat")];
/// A side as it is seen on the screen.
const SIDES: &[(&str, &str)] = &[("left", "Left or Up"), ("right", "Right or Down")];

const WAY: Field = Field::choice("way", "Kind of Pleat", WAYS);
/// Where the arrow of a one-way pleat points.
const TOWARD: Field = Field::choice("toward", "Fold Is Laid Toward", SIDES).with("way", 0);

const fn depth(start: f64) -> Field {
    Field::cm("depth", "Depth at the First Click", start, 0.0, 60.0)
}

const fn depth_end(start: f64) -> Field {
    Field::cm("depthEnd", "Depth at the Second Click", start, 0.0, 60.0)
}

const fn stitched(start: f64) -> Field {
    Field::cm("stitched", "Stitched Down From the Start", start, 0.0, 60.0)
}

fn run(w: &Work<'_>) -> Result<Outcome, String> {
    match w.kind.key {
        "pleat" | "row" | "between" | "waistPleats" | "tuck" | "tucks" | "gather" | "belowDart" => lines::run(w),
        "centre" | "seamPleat" | "scissor" | "folds" => edges::run(w),
        "dartPleat" | "dartShare" => darts::run(w),
        "skirt" | "kilt" => skirts::run(w),
        _ => Err(NO_ROOM.into()),
    }
}
