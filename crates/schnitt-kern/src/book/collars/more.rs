//! Collars and hoods that [`crate::collar`] does not have.

use crate::book::{Kind, Outcome, Work};

mod common;
mod folded;
mod shirts;
mod stands;

pub(super) fn kinds() -> Vec<Kind> {
    [folded::kinds(), shirts::kinds(), stands::kinds()].into_iter().flatten().collect()
}

/// What a function of this file makes; none for one that is not here.
pub(super) fn run(w: &Work<'_>) -> Option<Result<Outcome, String>> {
    Some(match w.kind.key {
        "slipOn" => folded::slip_on(w),
        "spade" => folded::spade(w),
        "wideShawl" => folded::wide_shawl(w),
        "doubleCollar" => shirts::double(w),
        "foldedPoints" => shirts::folded_points(w),
        "plastron" => shirts::plastron(w),
        "standOnFront" => stands::on_front(w),
        "splitStand" => stands::split(w),
        _ => return None,
    })
}
