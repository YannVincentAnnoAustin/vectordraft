//! Open backs, peplums, seams that overlap, and pleats over a whole piece.

use crate::book::{Kind, Outcome, Work};

mod band;
mod cloth;
mod open;
mod over;

const BACKS: &str = "Open Backs";
const OVERLAID: &str = "Laid Over and Pleated";

pub(super) fn kinds() -> Vec<Kind> {
    vec![open::kind_of(), over::kind_of(), band::kind_of()]
}

/// What a function of this file makes; none for one that is not here.
pub(super) fn run(w: &Work<'_>) -> Option<Result<Outcome, String>> {
    match w.kind.key {
        "openBack" => Some(open::run(w)),
        "overlapSeam" => Some(over::run(w)),
        "armholeBand" => Some(band::run(w)),
        _ => None,
    }
}
