//! Sleeves and fronts of outdoor jackets.

use crate::book::{Kind, Outcome, Work};

mod elbow;
mod thumb;
mod zip_neck;

const CHAPTER: &str = "Outdoor Jackets and Pullovers";

pub(super) fn kinds() -> Vec<Kind> {
    vec![elbow::kind(), thumb::kind(), zip_neck::kind()]
}

/// What a function of this file makes; none for one that is not here.
pub(super) fn run(w: &Work<'_>) -> Option<Result<Outcome, String>> {
    match w.kind.key {
        elbow::KEY => Some(elbow::run(w)),
        thumb::KEY => Some(thumb::run(w)),
        zip_neck::KEY => Some(zip_neck::run(w)),
        _ => None,
    }
}
