//! Fronts: gathers at the bust, wraps, insets and drapes.

use crate::book::{Kind, Outcome, Work};

mod bust;
mod cuts;
mod gather;

const BUST: &str = "Gathers and Pleats at the Bust";
const FRONT: &str = "Front, half, with open darts";

pub(super) fn kinds() -> Vec<Kind> {
    vec![gather::kind()]
}

/// What a function of this file makes; none for one that is not here.
pub(super) fn run(w: &Work<'_>) -> Option<Result<Outcome, String>> {
    Some(match w.kind.key {
        "bustGathers" => gather::run(w),
        _ => return None,
    })
}
