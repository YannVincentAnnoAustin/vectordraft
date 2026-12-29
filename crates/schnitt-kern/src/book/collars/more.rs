//! Collars and hoods that [`crate::collar`] does not have.

use crate::book::{Kind, Outcome, Work};

mod bands;
pub(super) mod common;
pub(super) mod folded;
mod forms;
pub(super) mod fronts;
mod hoods;
mod shirts;
mod stands;

pub(super) use forms::with_forms;

pub(super) fn kinds() -> Vec<Kind> {
    [folded::kinds(), shirts::kinds(), stands::kinds(), hoods::kinds(), fronts::kinds(), bands::kinds()].into_iter().flatten().collect()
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
        "hoodDart" => hoods::with_dart(w),
        "hoodSide" => hoods::with_side_seam(w),
        "flounceCollar" => fronts::flounce(w),
        "yokeCollar" => fronts::yoke(w),
        "shortStand" => bands::short_stand(w),
        "tongueStand" => bands::tongue(w),
        "shirtStand" if w.count("form") > 0 => shirts::formed(w),
        "standStraight" if w.count("form") > 0 => forms::dipped_stand(w),
        "cutOnFront" if w.count("behind") == 1 => forms::own_back(w),
        "shawl" if w.on("under") || w.on("second") => forms::shawl(w),
        _ => return None,
    })
}
