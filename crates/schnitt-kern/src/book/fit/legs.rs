//! Trousers for the way somebody stands.

use crate::book::{Ask, Kind, Outcome, Pick, Work};

mod calves;
mod feet;
mod hip;

const TROUSERS: &str = "Trousers";
const FRONT_LEG: Ask = Ask::one(Pick::Seam, "Inner leg seam of the front");
const BACK_LEG: Ask = Ask::one(Pick::Seam, "Inner leg seam of the back");
const TOO_SHORT: &str = "The leg is too short for that";

pub(super) fn kinds() -> Vec<Kind> {
    vec![hip::kind(), calves::kind(), feet::kind()]
}

/// What a function of this file makes; none for one that is not here.
pub(super) fn run(w: &Work<'_>) -> Option<Result<Outcome, String>> {
    let made = match w.kind.key {
        hip::KEY => hip::run(w),
        calves::KEY => calves::run(w),
        feet::KEY => feet::run(w),
        _ => return None,
    };
    Some(made)
}
