//! Posture, shoulders and back.

use crate::book::{Kind, Outcome, Work};

mod balance;
mod blades;
mod posture;
mod shoulders;
mod sleeve;
mod yoke;

const POSTURE: &str = "Posture";
const BACK: &str = "Shoulders and Back";

pub(super) fn kinds() -> Vec<Kind> {
    vec![balance::kind(), posture::kind(), sleeve::kind(), blades::kind(), yoke::kind(), shoulders::kind()]
}

/// What a function of this file makes; none for one that is not here.
pub(super) fn run(w: &Work<'_>) -> Option<Result<Outcome, String>> {
    let made = match w.kind.key {
        balance::KEY => balance::run(w),
        posture::KEY => posture::run(w),
        sleeve::KEY => sleeve::run(w),
        blades::KEY => blades::run(w),
        yoke::KEY => yoke::run(w),
        shoulders::KEY => shoulders::run(w),
        _ => return None,
    };
    Some(made)
}
