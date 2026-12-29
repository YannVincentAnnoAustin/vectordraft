//! Finished sleeves fitted: less ease, even seams, a deeper armhole with two seams, and the hem fitted to its cuff.

use super::{Kind, Outcome, Work};

mod cuffed;
mod ease;
mod level;
pub(super) mod read;
mod side;

pub(super) use cuffed::{DARTED, HEM};

pub(super) fn kinds() -> Vec<Kind> {
    vec![ease::kind(), level::kind(), cuffed::kind(), side::kind()]
}

/// What a function of this file makes; none for one that is not here.
pub(super) fn run(w: &Work<'_>) -> Option<Result<Outcome, String>> {
    let made = match w.kind.key {
        ease::KEY => ease::run(w),
        level::KEY => level::run(w),
        cuffed::KEY => cuffed::run(w),
        side::KEY => side::run(w),
        _ => return None,
    };
    Some(made)
}
