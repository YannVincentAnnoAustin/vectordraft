//! Fronts: gathers at the bust, wraps, insets and drapes.

use crate::book::{Kind, Outcome, Work};

pub(super) fn kinds() -> Vec<Kind> {
    vec![]
}

/// What a function of this file makes; none for one that is not here.
pub(super) fn run(_: &Work<'_>) -> Option<Result<Outcome, String>> {
    None
}
