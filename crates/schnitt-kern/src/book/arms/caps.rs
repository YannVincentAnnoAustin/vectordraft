//! Shaped caps: deep folds, pleats across the sleeve, a square top, a cut-out at the shoulder.

use super::{Kind, Outcome, Work};

mod boxed;
mod cones;
mod cutout;
mod strap;
mod tab;
mod vees;

/// Sleeves whose cap is made up of more than a curve.
const CHAPTER: &str = "Shaped Caps";

pub(super) fn kinds() -> Vec<Kind> {
    vec![cones::kind(), vees::kind(), boxed::kind(), cutout::kind(), tab::kind(), strap::kind()]
}

/// What a function of this file makes; none for one that is not here.
pub(super) fn run(w: &Work<'_>) -> Option<Result<Outcome, String>> {
    let made = match w.kind.key {
        cones::KEY => cones::run(w),
        vees::KEY => vees::run(w),
        boxed::KEY => boxed::run(w),
        cutout::KEY => cutout::run(w),
        tab::KEY => tab::run(w),
        strap::KEY => strap::run(w),
        _ => return None,
    };
    Some(made)
}
