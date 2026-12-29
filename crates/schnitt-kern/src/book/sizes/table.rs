//! Sizes by a table: each point of a shirt, a waistcoat or a jacket moves by a step of its own.

use crate::book::{Kind, Outcome, Work};

pub(super) fn kinds() -> Vec<Kind> {
    vec![]
}

/// What a function of this file makes; none for one that is not here.
pub(super) fn run(_: &Work<'_>) -> Option<Result<Outcome, String>> {
    None
}
