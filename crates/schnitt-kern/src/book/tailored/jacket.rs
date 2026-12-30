//! Jackets and waistcoats.

mod arms;
pub(super) mod body;
mod divided;
pub(super) mod edge;
mod hole;
mod shut;
mod slit;
mod wrap;

use crate::book::{Kind, Outcome, Work};

pub(super) fn kinds() -> Vec<Kind> {
    vec![
        arms::sleeveless(),
        arms::no_pad(),
        divided::no_side_panel(),
        slit::dart_square(),
        slit::slit_lower(),
        edge::point_edge(),
        edge::slanted_step(),
        wrap::kind(),
        shut::two_points(),
        shut::pleated_band(),
    ]
}

/// What a function of this file makes; none for one that is not here.
pub(super) fn run(w: &Work<'_>) -> Option<Result<Outcome, String>> {
    Some(match w.kind.key {
        "sleeveless" => arms::run_sleeveless(w),
        "noPad" => arms::run_no_pad(w),
        "noSidePanel" => divided::run(w),
        "dartSquare" => slit::run_square(w),
        "slitLower" => slit::run_lower(w),
        "pointEdge" => edge::run_point(w),
        "slantedStep" => edge::run_step(w),
        "wrapVest" => wrap::run(w),
        "dartByTwoPoints" => shut::run_two(w),
        "pleatedBand" => shut::run_band(w),
        _ => return None,
    })
}
