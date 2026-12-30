//! Jackets and waistcoats.

mod arms;
pub(super) mod body;
mod divided;
mod hole;

use crate::book::{Kind, Outcome, Work};

pub(super) fn kinds() -> Vec<Kind> {
    vec![arms::sleeveless(), arms::no_pad(), divided::no_side_panel()]
}

/// What a function of this file makes; none for one that is not here.
pub(super) fn run(w: &Work<'_>) -> Option<Result<Outcome, String>> {
    Some(match w.kind.key {
        "sleeveless" => arms::run_sleeveless(w),
        "noPad" => arms::run_no_pad(w),
        "noSidePanel" => divided::run(w),
        _ => return None,
    })
}
