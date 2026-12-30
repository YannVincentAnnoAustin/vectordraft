//! Shirts.

mod half;
mod loose;
mod placket;
mod slip;
mod yokes;

use crate::book::{Kind, Outcome, Work};

pub(super) fn kinds() -> Vec<Kind> {
    vec![yokes::kind(), loose::zip_yoke(), loose::crossed_yoke(), placket::kind(), slip::kind()]
}

/// What a function of this file makes; none for one that is not here.
pub(super) fn run(w: &Work<'_>) -> Option<Result<Outcome, String>> {
    Some(match w.kind.key {
        "cornerYoke" => yokes::run(w),
        "zipYoke" => loose::run_zip(w),
        "crossedYoke" => loose::run_crossed(w),
        "pleatPlacket" => placket::run(w),
        "slipShirt" => slip::run(w),
        _ => return None,
    })
}
