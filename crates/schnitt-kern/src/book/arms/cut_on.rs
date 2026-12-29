//! Sleeves cut in one with the body in shapes that [`crate::lay_on`] does not have, and what the values of the
//! laid sleeves start with for one garment or another.

use crate::book::{Field, Kind, Outcome, Work};
use crate::lay_on::{self, Key};

pub(super) fn kinds() -> Vec<Kind> {
    vec![]
}

/// What a function of this file makes; none for one that is not here.
pub(super) fn run(_: &Work<'_>) -> Option<Result<Outcome, String>> {
    None
}

/// The field of the measure `key`, where a choice before it decides where it starts or whether it is asked for.
pub(super) fn suited(kind: lay_on::Kind, key: Key, field: Field) -> Field {
    match (kind, key) {
        (lay_on::Kind::LooseYokes, Key::Yoke) => field.starting("form", &[14.0, 14.0, 4.5]),
        (lay_on::Kind::LooseYokes, Key::YokeBack) => field.starting("form", &[19.0, 14.0, 4.5]),
        (lay_on::Kind::LooseYokes, Key::Inset) => field.with("form", 2),
        (lay_on::Kind::LooseYokes, Key::Folds) => field.starting("form", &[0.0, 0.0, 4.0]).with("form", 2),
        (lay_on::Kind::LooseYokes, Key::Slim) => field.starting("form", &[0.0, 0.0, 1.0]),
        (lay_on::Kind::LooseYokes, Key::Seam) => field.starting("form", &[1.0, 1.0, 0.0]),
        _ => field,
    }
}
