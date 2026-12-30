//! What does not sit on a shirt.

use crate::book::{Kind, Outcome, Work};

mod chest;
mod collar;

const SHIRTS: &str = "Shirts";

pub(super) fn kinds() -> Vec<Kind> {
    vec![chest::kind(), collar::kind()]
}

/// What a function of this file makes; none for one that is not here.
pub(super) fn run(w: &Work<'_>) -> Option<Result<Outcome, String>> {
    let made = match w.kind.key {
        chest::KEY => chest::run(w),
        collar::KEY => collar::run(w),
        _ => return None,
    };
    Some(made)
}
