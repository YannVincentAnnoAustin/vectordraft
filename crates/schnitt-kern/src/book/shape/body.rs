//! Necks, lengths and centres of the front and the back.

use crate::book::{Ask, Field, Kind, Outcome, Work};

mod fold;
mod hem;
pub(in crate::book) mod length;
mod neck;
mod seam;

const NECK: &str = "Neck";
const LENGTH: &str = "Length";
const CENTRE: &str = "Centre and Seams";

fn kind((key, label): (&'static str, &'static str), chapter: &'static str, about: &'static str, asks: Vec<Ask>, fields: Vec<Field>) -> Kind {
    Kind { key, label, chapter, about, asks, fields }
}

pub(super) fn kinds() -> Vec<Kind> {
    [neck::kinds(), length::kinds(), hem::kinds(), fold::kinds(), seam::kinds()].into_iter().flatten().collect()
}

/// What a function of this file makes; none for one that is not here.
pub(super) fn run(w: &Work<'_>) -> Option<Result<Outcome, String>> {
    let made = match w.kind.key {
        "neck" => neck::neck(w),
        "backLonger" => length::back(w),
        "frontShorter" => length::front(w),
        "centreSlant" => length::slant(w),
        "longer" => hem::longer(w),
        "flareSeams" => hem::flare(w),
        "noCentreSeam" => fold::fold(w),
        "backSeam" => seam::seam(w),
        _ => return None,
    };
    Some(made)
}
