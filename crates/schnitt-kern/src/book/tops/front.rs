//! Fronts: gathers at the bust, wraps, insets and drapes.

use crate::book::{Kind, Outcome, Work};

mod aslant;
mod bust;
mod cuts;
mod gather;
mod laid;
mod wrap;
mod yoke;

const BUST: &str = "Gathers and Pleats at the Bust";
const FRONT: &str = "Front, half, with open darts";

pub(super) fn kinds() -> Vec<Kind> {
    vec![gather::kind(), yoke::kind(), wrap::kind()]
}

/// What a function of this file makes; none for one that is not here.
pub(super) fn run(w: &Work<'_>) -> Option<Result<Outcome, String>> {
    Some(match w.kind.key {
        "bustGathers" => gather::run(w),
        "roundYoke" => yoke::run(w),
        "wrapFront" => wrap::run(w),
        _ => return None,
    })
}
