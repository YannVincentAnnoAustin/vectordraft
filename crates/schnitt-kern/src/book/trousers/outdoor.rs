//! Legs for outdoors: legs that zip off, bent knees, a cuff with elastic, and a high turn-up that is open at
//! the side.

use crate::book::{Kind, Outcome, Work};

mod cuff;
mod knee;
mod turnup;
mod zip_off;

const CHAPTER: &str = "Outdoor Trousers";

pub(super) fn kinds() -> Vec<Kind> {
    vec![zip_off::kind(), knee::kind(), cuff::kind(), turnup::kind()]
}

/// What a function of this file makes; none for one that is not here.
pub(super) fn run(w: &Work<'_>) -> Option<Result<Outcome, String>> {
    Some(match w.kind.key {
        zip_off::KEY => zip_off::run(w),
        knee::KEY => knee::run(w),
        cuff::KEY => cuff::run(w),
        turnup::KEY => turnup::run(w),
        _ => return None,
    })
}
