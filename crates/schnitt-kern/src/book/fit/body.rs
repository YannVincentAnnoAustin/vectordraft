//! Posture, shoulders and back.

use crate::book::{Kind, Outcome, Work};

mod posture;

const POSTURE: &str = "Posture";

pub(super) fn kinds() -> Vec<Kind> {
    vec![posture::kind()]
}

/// What a function of this file makes; none for one that is not here.
pub(super) fn run(w: &Work<'_>) -> Option<Result<Outcome, String>> {
    let made = match w.kind.key {
        posture::KEY => posture::run(w),
        _ => return None,
    };
    Some(made)
}
