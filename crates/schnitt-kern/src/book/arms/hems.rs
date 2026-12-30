//! Hems and cuffs that change the sleeve above them: darts, a pleat across, a flared cuff, ties, tabs and a point.

use super::{Kind, Outcome, Work};

mod blouse;
mod darts;
mod flared;
mod narrow;
mod tab;
mod ties;
mod turned;

/// Hems of sleeves, and the cuffs that go with them.
const CHAPTER: &str = "Hems and Cuffs of Sleeves";

pub(super) fn kinds() -> Vec<Kind> {
    vec![darts::kind(), blouse::kind(), flared::kind(), ties::kind(), tab::kind(), narrow::kind(), turned::kind()]
}

/// What a function of this file makes; none for one that is not here.
pub(super) fn run(w: &Work<'_>) -> Option<Result<Outcome, String>> {
    let made = match w.kind.key {
        darts::KEY => darts::run(w),
        blouse::KEY => blouse::run(w),
        flared::KEY => flared::run(w),
        ties::KEY => ties::run(w),
        tab::KEY => tab::run(w),
        narrow::KEY => narrow::run(w),
        turned::KEY => turned::run(w),
        _ => return None,
    };
    Some(made)
}
