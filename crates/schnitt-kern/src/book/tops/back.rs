//! Open backs, peplums, seams that overlap, and pleats over a whole piece.

use crate::book::{Kind, Outcome, Work};

mod arch;
mod band;
mod cloth;
mod diamonds;
mod open;
mod over;
mod peplum;
mod pocket;
mod slant;
mod smock;

const BACKS: &str = "Open Backs";
const PEPLUMS: &str = "Peplums and Skirts";
const POCKETS: &str = "Pockets on Tops and Coats";
const OVERLAID: &str = "Laid Over and Pleated";

pub(super) fn kinds() -> Vec<Kind> {
    vec![
        open::kind_of(),
        over::kind_of(),
        band::kind_of(),
        peplum::kind_of(),
        slant::kind_of(),
        diamonds::kind_of(),
        smock::kind_of(),
        pocket::puff_kind(),
        pocket::welt_kind(),
    ]
}

/// What a function of this file makes; none for one that is not here.
pub(super) fn run(w: &Work<'_>) -> Option<Result<Outcome, String>> {
    match w.kind.key {
        "openBack" => Some(open::run(w)),
        "overlapSeam" => Some(over::run(w)),
        "armholeBand" => Some(band::run(w)),
        "diamondPleats" => Some(diamonds::run(w)),
        "smocking" => Some(smock::run(w)),
        "puffPocket" => Some(pocket::puff(w)),
        "weltU" => Some(pocket::welt(w)),
        "slantSkirt" => Some(slant::run(w)),
        "peplum" => Some(peplum::run(w)),
        _ => None,
    }
}
