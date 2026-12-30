//! Trousers in one with a top.

use crate::book::{Kind, Outcome, Work};

mod buttoned;
mod half;
mod lengthwise;
mod v_front;

const CHAPTER: &str = "Dungarees and Overalls";

pub(super) fn kinds() -> Vec<Kind> {
    vec![v_front::kind(), buttoned::kind(), lengthwise::kind()]
}

/// What a function of this file makes; none for one that is not here.
pub(super) fn run(w: &Work<'_>) -> Option<Result<Outcome, String>> {
    match w.kind.key {
        v_front::KEY => Some(v_front::run(w)),
        buttoned::KEY => Some(buttoned::run(w)),
        lengthwise::KEY => Some(lengthwise::run(w)),
        _ => None,
    }
}
